//! Local inspector protocol and probe.

mod capture;
mod input;
mod preview;
mod probe;
mod protocol;
mod server;
mod snapshot;

use crate::runtime::{AppDriver, FrameStats, RuntimeCore};
use crate::time::Instant;
use probe::Probe;
use protocol::{Request, Response};
use serde_json::json;
use server::Message;
#[cfg(not(target_os = "android"))]
use server::Server;
#[cfg(target_os = "android")]
pub(crate) use server::{Message as AndroidMessage, Server as AndroidServer};

#[cfg(any(test, target_os = "android", target_os = "ios"))]
pub(crate) struct TcpConfig {
    pub(crate) port: std::num::NonZeroU16,
    pub(crate) token: String,
}

#[cfg(any(test, target_os = "android", target_os = "ios"))]
impl TcpConfig {
    pub(crate) fn new(port: u16, token: Option<String>) -> Option<Self> {
        Some(Self {
            port: std::num::NonZeroU16::new(port)?,
            token: token.filter(|token| valid_token(token))?,
        })
    }
}

fn valid_token(token: &str) -> bool {
    !token.is_empty() && !token.contains(['\r', '\n'])
}

#[derive(Default)]
pub(super) struct Inspector {
    #[cfg(not(target_os = "android"))]
    server: Option<Server>,
    probe: Probe,
    pub(super) gestures: Option<(u64, probe::GestureLog)>,
    burst: capture::BurstRecorder,
    highlight: Option<(u64, String)>,
    hover: Option<(u64, String)>,
    preview: preview::Preview,
    scale: Option<Scale>,
    start: Option<FrameStart>,
}

struct Scale {
    owner: u64,
    app: f32,
    override_scale: f32,
}

struct FrameStart {
    cause: &'static str,
    stats: FrameStats,
    paint: u64,
    burst_seq: Option<u64>,
}

impl RuntimeCore {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(crate) fn start_inspector(
        &mut self,
        slot: usize,
        wake: impl Fn() -> bool + Send + Sync + 'static,
    ) {
        self.install_inspector(Server::start(slot, wake));
    }

    #[cfg(any(all(test, not(target_os = "android")), target_os = "ios"))]
    pub(crate) fn start_inspector_tcp(
        &mut self,
        port: u16,
        token: String,
        wake: impl Fn() -> bool + Send + Sync + 'static,
    ) {
        if self.host.inspector.is_some() {
            return;
        }
        self.install_inspector(Server::start_tcp(port, token, wake));
    }

    #[cfg(not(target_os = "android"))]
    fn install_inspector(&mut self, server: std::io::Result<Server>) {
        match server {
            Ok(server) => {
                self.host.inspector = Some(Box::new(Inspector {
                    server: Some(server),
                    ..Inspector::default()
                }));
            }
            Err(e) => eprintln!("hobel inspect: {e}"),
        }
    }

    #[cfg(not(target_os = "android"))]
    pub(crate) fn inspect_request(&mut self, app: &mut dyn AppDriver) -> bool {
        let message = self
            .host
            .inspector
            .as_ref()
            .and_then(|inspector| inspector.server.as_ref())
            .and_then(|server| server.inbox.try_recv().ok());
        message.is_some_and(|message| self.inspect_message(app, message))
    }

    pub(crate) fn inspect_message(&mut self, app: &mut dyn AppDriver, message: Message) -> bool {
        match message {
            Message::Closed(id) => self.inspect_disconnect(id),
            Message::Query(id, request, reply) => {
                let inspector = self.host.inspector.get_or_insert_with(Box::default);
                let mut redraw = false;
                let response = match request {
                    Request::PreviewFill(edit) => {
                        match self.preview_fill(id, edit) {
                            Ok(changed) => { redraw = changed; Response::Ack }
                            Err(e) => Response::Error(e.into()),
                        }
                    }
                    Request::Flash { layout, repaint } => {
                        match inspector.preview.flash(id, layout, repaint) {
                            Ok(changed) => { redraw = changed; Response::Ack }
                            Err(e) => Response::Error(e.into()),
                        }
                    }
                    Request::Snapshot => {
                        Response::TreeSnapshot(crate::tooling::tree_json_core(self, self.clock))
                    }
                    Request::PickAt { x, y }
                        if (x as f32).is_finite() && (y as f32).is_finite() =>
                    {
                        Response::PickedNode(probe::pick(self, x as f32, y as f32))
                    }
                    Request::PickAt { .. } => Response::Error("point out of range".into()),
                    Request::Screenshot { crop } => {
                        self.enqueue_direct_capture(crop, capture::screenshot(reply));
                        self.invalidate();
                        return true;
                    }
                    Request::RecordBurst { enabled: true, max_frames, crop } => inspector.burst.start(id, max_frames, crop),
                    Request::RecordBurst { enabled: false, .. } => {
                        inspector.burst.stop(id, reply);
                        return false;
                    }
                    Request::GetBurstFrame { index } => {
                        inspector.burst.frame(id, index, reply);
                        return false;
                    }
                    Request::GetBurstStrip { cols, gap } => {
                        inspector.burst.strip(id, cols, gap, reply);
                        return false;
                    }
                    Request::Query { selector } => input::query(self, &selector),
                    Request::Input(action) => match input::input(self, app, action) {
                        Ok(result) => {
                            redraw = true;
                            Response::InputResult(result)
                        }
                        Err(err) => Response::Error(err),
                    },
                    Request::InvokeAction { selector, action, value } => match input::invoke(self, &selector, action, value) {
                        Ok(result) => {
                            redraw = result.accepted == Some(true);
                            Response::InputResult(result)
                        }
                        Err(err) => Response::Error(err),
                    },
                    Request::Status => input::status(self),
                    Request::RecordFrames {
                        enabled,
                        max_frames,
                    } => inspector
                        .probe
                        .record_frames(id, enabled, max_frames)
                        .map_or_else(Response::Error, |()| Response::Ack),
                    Request::RecordGestures { enabled } => {
                        if inspector.gestures.as_ref().is_some_and(|(owner, _)| *owner != id) {
                            Response::Error("another client is recording gestures".into())
                        } else if enabled {
                            inspector.gestures = Some((id, probe::GestureLog::default()));
                            Response::Ack
                        } else if let Some((_, log)) = inspector.gestures.take() {
                            Response::GestureLog(log)
                        } else {
                            Response::Error("no gesture recording in progress".into())
                        }
                    }
                    Request::GetFrame { index } => inspector.probe.frame(index).map_or_else(
                        || Response::Error("frame index out of range".into()),
                        Response::FrameRecord,
                    ),
                    Request::SetMotionScale { scale } => {
                        if inspector.scale.as_ref().is_some_and(|s| s.owner != id) {
                            Response::Error("another client controls motion".into())
                        } else {
                            let app = inspector.scale.as_ref().map_or(self.time_scale, |s| s.app);
                            self.time_scale = scale as f32;
                            inspector.scale = Some(Scale {
                                owner: id,
                                app,
                                override_scale: self.time_scale,
                            });
                            Response::Ack
                        }
                    }
                    req @ (Request::Highlight { .. } | Request::Hover { .. }) => {
                        let (hover, key) = match req {
                            Request::Highlight { key } => (false, key),
                            Request::Hover { key } => (true, key),
                            _ => unreachable!(),
                        };
                        if key.as_ref().is_some_and(|k| self.inspector_rect(k).is_none()) {
                            Response::Error("no presented element for key or path".into())
                        } else {
                            let inspector = self.host.inspector.as_mut().unwrap();
                            let target = if hover {
                                &mut inspector.hover
                            } else {
                                &mut inspector.highlight
                            };
                            if target.as_ref().is_some_and(|(owner, _)| *owner != id) {
                                Response::Error("another client controls this overlay".into())
                            } else {
                                let next = key.map(|k| (id, k));
                                redraw = *target != next;
                                *target = next;
                                Response::Ack
                            }
                        }
                    }
                };
                reply.send(response).ok();
                redraw
            }
        }
    }

    pub(crate) fn inspect_disconnect(&mut self, id: u64) -> bool {
        let Some(inspector) = self.host.inspector.as_mut() else {
            return false;
        };
        inspector.probe.disconnect(id);
        if inspector.gestures.as_ref().is_some_and(|(owner, _)| *owner == id) {
            inspector.gestures = None;
        }
        inspector.burst.disconnect(id);
        let mut redraw = inspector.preview.disconnect(id);
        for target in [&mut inspector.highlight, &mut inspector.hover] {
            redraw |= target.take_if(|(owner, _)| *owner == id).is_some();
        }
        if let Some(scale) = inspector.scale.take_if(|s| s.owner == id) {
            self.time_scale = scale.app;
        }
        redraw
    }

    pub(super) fn inspector_app_scale(&self) -> Option<f32> {
        Some(self.host.inspector.as_ref()?.scale.as_ref()?.app)
    }

    pub(super) fn apply_inspector_scale(&mut self) {
        if let Some(scale) = self.host.inspector.as_mut().and_then(|i| i.scale.as_mut()) {
            scale.app = self.time_scale;
            self.time_scale = scale.override_scale;
        }
    }

    // PickAt and Snapshot give full paths, including unkeyed segments.
    // Preserve shorthand keyed selectors for terminal clients.
    fn inspector_rect(&self, selector: &str) -> Option<[f32; 4]> {
        if let Some(i) = self.tree.find_path(selector, |i| {
            self.scene.presented(self.tree.nodes[i].id).is_some() && !self.subtree_unmounted(i)
        }) {
            return self.paint.drawn.get(i).copied();
        }
        self.presented(selector).map(|(rect, _)| rect)
    }

    pub(super) fn paint_inspector(&mut self) {
        self.paint_flashes();
        let Some(inspector) = &self.host.inspector else {
            return;
        };
        let s = self.env.scale;
        for (target, border) in [
            (&inspector.hover, [1., 0.42, 0.05, 1.]),
            (&inspector.highlight, [0.04, 0.62, 1., 1.]),
        ] {
            let Some((_, key)) = target else { continue };
            let Some(rect) = self.inspector_rect(key) else {
                continue;
            };
            self.instances.push(crate::render::Instance {
                rect: rect.map(|v| v * s),
                radii: [0.; 4],
                border,
                fill: [0.; 4],
                params: [2. * s, crate::render::KIND_RECT, 0., 1.],
                uv: [0.; 4],
                clip: [0., 0., self.viewport.0 * s, self.viewport.1 * s],
                fade: [0; 4],
            });
        }
    }

    #[cfg(target_os = "android")]
    pub(crate) fn inspector_burst_recording(&self) -> bool {
        self.host.inspector.as_ref().is_some_and(|i| i.burst.recording())
    }

    pub(crate) fn enqueue_direct_capture(&mut self, rect: protocol::Crop, reply: crate::frame::capture::DirectCaptureReply) {
        self.host.frame_captures.enqueue_direct(rect, reply);
    }

    pub(crate) fn capture_inspector_burst(&mut self) {
        if let Some(inspector) = self.host.inspector.as_mut()
            && let Some(start) = inspector.start.as_mut()
            && let Some((seq, crop, reply)) = inspector.burst.on_render()
        {
            start.burst_seq = Some(seq);
            self.enqueue_direct_capture(crop, reply);
        }
    }

    pub(crate) fn begin_inspector_frame(&mut self, timer: bool, loop_only: bool) {
        if !self
            .host
            .inspector
            .as_ref()
            .is_some_and(|i| i.probe.recording() || i.burst.recording())
        {
            return;
        }
        let cause = if self.has_pending_input() {
            "input"
        } else if self.live_pending() {
            "live"
        } else if loop_only {
            "loop"
        } else if timer {
            "timer"
        } else if self.scene.store().active().next().is_some() {
            "spring"
        } else if self.animating {
            "animation"
        } else if self.needs_commit() {
            "commit"
        } else {
            "poll"
        };
        self.host.inspector.as_mut().unwrap().start = Some(FrameStart {
            cause,
            stats: self.stats,
            paint: self.paint_count(),
            burst_seq: None,
        });
    }

    pub(crate) fn finish_inspector_frame(
        &mut self,
        now: Instant,
        submitted: Instant,
        update_ms: f64,
        report: Option<(u64, Option<Instant>)>,
    ) {
        let Some(start) = self.host.inspector.as_mut().and_then(|i| i.start.take()) else {
            return;
        };
        if start.burst_seq.is_none() && !self.host.inspector.as_ref().unwrap().probe.recording() {
            return;
        }
        let total = submitted.saturating_duration_since(now).as_secs_f64() * 1000.;
        let mut frame = self.trace_summary(self.clock * 1000., total);
        // Match the encoded-frame callback used by hobel-perf, excluding present wait.
        if let Some((seq, Some(encoded))) = report {
            let work = encoded.saturating_duration_since(now).as_secs_f64() * 1000.;
            frame["perf"] = json!({"seq":seq, "update_ms":update_ms, "render_ms":(work-update_ms).max(0.)});
        }
        frame["cause"] = start.cause.into();
        frame["stages_ms"] =
            json!({"update": update_ms, "render_submit": (total - update_ms).max(0.)});
        frame["rebuilds"] = (self.stats.rebuilds - start.stats.rebuilds).into();
        frame["layout_nodes"] = if self.stats.commits != start.stats.commits {
            self.stats.layout_nodes
        } else {
            0
        }
        .into();
        frame["repainted"] = if self.paint_count() == start.paint {
            0
        } else {
            (0..self.tree.nodes.len())
                .filter(|&i| self.paint_reuse(i) != "kept")
                .count()
        }
        .into();
        let inspector = self.host.inspector.as_mut().unwrap();
        inspector.probe.record(&frame).expect("frame JSON");
        if let Some(seq) = start.burst_seq {
            inspector.burst.attach(seq, frame);
        }
    }
}

#[cfg(test)]
mod tests;
