//! Modal drawing surface, projected vector ink, and mark controls.

use std::rc::Rc;

use hobel::{Color, Drag, El, KeyEvent, LineCap, Path, Phase, Shape, Tx, canvas, col, row, text};

use crate::{Button, ButtonVariant, Kit, TextInput};

use super::geometry::{Geometry, Ink, Point};
use super::{AnnotationEvent, AnnotationState, AnnotationStatus, FrameTransform, HitTester, MarkState, MarkTool};

type Access<S> = Rc<dyn for<'a> Fn(&'a mut S) -> &'a mut AnnotationState>;
type Generation<S> = Rc<dyn Fn(&S) -> u64>;
type Notify<S> = Rc<dyn Fn(&mut S, AnnotationStatus, &mut Tx)>;

const TOOLS: [(MarkTool, &str); 5] = [
    (MarkTool::Pin, "Pin"),
    (MarkTool::Circle, "Circle"),
    (MarkTool::Box, "Box"),
    (MarkTool::Arrow, "Arrow"),
    (MarkTool::Freehand, "Freehand"),
];

/// A modal over a caller-frozen frame. The caller supplies the frame, its hit tester and a way to
/// read the live generation at event time. The widget never captures, stores, or submits images.
pub struct AnnotationOverlay<S> {
    key: String,
    access: Access<S>,
    generation: Generation<S>,
    hit_tester: Rc<dyn HitTester>,
    notify: Option<Notify<S>>,
}

impl<S: 'static> AnnotationOverlay<S> {
    /// Configures the overlay with a window-unique key and application state accessors.
    pub fn new(
        key: impl Into<String>,
        access: impl for<'a> Fn(&'a mut S) -> &'a mut AnnotationState + 'static,
        live_generation: impl Fn(&S) -> u64 + 'static,
        hit_tester: impl HitTester + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            access: Rc::new(access),
            generation: Rc::new(live_generation),
            hit_tester: Rc::new(hit_tester),
            notify: None,
        }
    }

    /// Receives submit and recapture requests. On [AnnotationStatus::ReadyToSubmit], the caller
    /// can read the frozen generation, digest, and marks from its annotation state.
    pub fn on_status(mut self, notify: impl Fn(&mut S, AnnotationStatus, &mut Tx) + 'static) -> Self {
        self.notify = Some(Rc::new(notify));
        self
    }

    /// Mounts the overlay into [crate::root]'s layer. The frozen element fills the content
    /// rectangle from the transform and must represent the frame committed to the annotation
    /// state. Pass no frame while capturing. No overlay is mounted in viewing mode.
    pub fn build(
        &self,
        s: &S,
        state: &AnnotationState,
        frame: Option<(FrameTransform, El)>,
        k: &Kit,
        layer: &mut Vec<El>,
    ) {
        if !state.blocks_input() {
            return;
        }
        let access = self.access.clone();
        let dragging = matches!(state.phase(), MarkState::Drawing { .. });
        let stale = match state.phase() {
            MarkState::Editing { frame_gen, .. } | MarkState::Drawing { frame_gen, .. } => {
                (self.generation)(s) != *frame_gen
            }
            _ => false,
        };
        let mut overlay = col()
            .key(&self.key)
            .role("dialog")
            .label("Annotations")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(k.c.scrim)
            .modal_trap()
            .clip_soft(0.0)
            .key_layer(|_: &mut S, _: &KeyEvent, _| true)
            .on_escape(move |s: &mut S, _| {
                let state = access(s);
                if !state.cancel_stroke() {
                    state.leave();
                }
            });
        let transform = frame.as_ref().map(|(transform, _)| *transform);
        let ready =
            matches!(state.phase(), MarkState::Editing { .. } | MarkState::Drawing { .. }) && transform.is_some();
        if ready && let Some((transform, frozen)) = frame {
            overlay = overlay.child(self.surface(state, transform, frozen, k));
        }
        let controls = self.toolbar(state, k, transform.filter(|_| ready), stale);
        overlay = overlay.child(controls);
        if !ready || stale {
            let message =
                if stale { "Frame changed. Capture it again to continue." } else { "Waiting for the frozen frame…" };
            overlay = overlay.child(
                col().grow(1.0).center().child(
                    text(message)
                        .font(k.ty.ui_medium)
                        .color(k.c.text_base)
                        .fill(k.c.layer_01)
                        .padding(k.dialog_metrics().padding)
                        .radius(k.radius.md),
                ),
            );
        }
        if ready
            && !dragging
            && !stale
            && let Some(note) = self.note_editor(state, k)
        {
            overlay = overlay.child(
                col()
                    .grow(1.0)
                    .justify_end()
                    .items_end()
                    .window_inset_padding([k.dialog_metrics().padding; 4])
                    .child(note),
            );
        }
        layer.push(overlay);
    }

    fn toolbar(&self, state: &AnnotationState, k: &Kit, transform: Option<FrameTransform>, stale: bool) -> El {
        let padding = k.dialog_metrics().padding / 2.0;
        let access = self.access.clone();
        let mut actions = row().w_full().gap(padding).padding(padding).center_y().fill(k.c.layer_01).child(
            Button::new("Close")
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut S| access(s).leave())
                .build(k)
                .key(format!("{}-close", self.key)),
        );
        if stale {
            if let Some(notify) = self.notify.clone() {
                actions = actions.child(
                    Button::new("Recapture")
                        .on_press_tx(move |s: &mut S, tx| notify(s, AnnotationStatus::RecaptureRequired, tx))
                        .build(k),
                );
            }
        } else if let Some(transform) = transform {
            let mut tools = row().grow(1.0).min_w(0.0).gap(padding).center_y().scroll_x().clip_soft(0.0);
            for (tool, label) in TOOLS {
                let access = self.access.clone();
                let selected = state.tool() == tool;
                tools = tools.child(
                    Button::new(label)
                        .variant(if selected { ButtonVariant::Contrast } else { ButtonVariant::Ghost })
                        .disabled(!state.editing())
                        .on_press(move |s: &mut S| access(s).set_tool(tool))
                        .build(k)
                        .role("togglebutton")
                        .checked(selected)
                        .key(format!("{}-tool-{label}", self.key)),
                );
            }
            for (label, enabled, edit) in [
                ("Undo", state.can_undo(), AnnotationState::undo as fn(&mut AnnotationState) -> bool),
                ("Redo", state.can_redo(), AnnotationState::redo),
                ("Clear", state.editing() && !state.marks().is_empty(), AnnotationState::clear_marks),
            ] {
                let access = self.access.clone();
                tools = tools.child(
                    Button::new(label)
                        .disabled(!enabled)
                        .variant(ButtonVariant::Ghost)
                        .on_press(move |s: &mut S| {
                            edit(access(s));
                        })
                        .build(k)
                        .key(format!("{}-{label}", self.key)),
                );
            }
            actions = actions.child(tools);
            if self.notify.is_some() {
                let input = self.input();
                actions = actions.child(
                    Button::new("Submit")
                        .variant(ButtonVariant::Submit)
                        .disabled(!state.editing() || state.marks().is_empty())
                        .on_press_tx(move |s: &mut S, tx| input.dispatch(s, tx, transform, AnnotationEvent::Submit))
                        .build(k)
                        .key(format!("{}-submit", self.key)),
                );
            }
        }
        col().w_full().window_inset_padding([padding; 4]).child(actions)
    }

    fn surface(&self, state: &AnnotationState, transform: FrameTransform, frozen: El, k: &Kit) -> El {
        let [x, y, w, h] = transform.display_rect();
        let size = [w, h];
        let color = k.forced.unwrap_or(k.c.text_accent);
        let mut shape = Shape::new();
        for mark in state.marks() {
            if let Some(geometry) = mark.geometry() {
                shape = paint(shape, geometry, mark.ink, size, color);
            }
        }
        if let MarkState::Drawing { tool, origin, points, .. } = state.phase() {
            let ink = transform.ink();
            if let Some(geometry) = Geometry::new(*tool, *origin, points, ink) {
                shape = paint(shape, geometry, ink, size, color);
            }
        }
        let input = self.input();
        let mut board = col()
            .key(format!("{}-surface", self.key))
            .label("Mark the frozen frame")
            .absolute(x, y)
            .size(w, h)
            .clip_soft(0.0)
            .touch_drags_at_once()
            .on_drag(move |s: &mut S, drag, tx| input.drag(s, drag, tx, transform))
            .child(frozen.absolute(0.0, 0.0).w_full().h_full().inert().a11y_hidden())
            .child(canvas(shape).absolute(0.0, 0.0).w_full().h_full().a11y_hidden());
        let badge_size = k.popup_row_metrics().height.min(w.min(h));
        for (index, mark) in state.marks().iter().enumerate() {
            let id = mark.id();
            let [ax, ay] = project(mark.anchor(), size);
            let left = (ax + badge_size / 4.0).clamp(0.0, w - badge_size);
            let top = (ay - badge_size * 1.25).clamp(0.0, h - badge_size);
            let access = self.access.clone();
            let note_key = format!("{}-note-{id}", self.key);
            let badge = Button::new((index + 1).to_string())
                .variant(ButtonVariant::Contrast)
                .disabled(!state.editing())
                .on_press_tx(move |s: &mut S, tx| {
                    let state = access(s);
                    if state.selected_note == Some(id) {
                        state.selected_note = None;
                    } else {
                        state.selected_note = Some(id);
                        tx.focus_when_shown(&note_key, tx.focus_visible());
                    }
                })
                .build(k)
                .key(format!("{}-mark-{id}", self.key))
                .label(format!("Note for mark {}", index + 1))
                .absolute(left, top)
                .size(badge_size, badge_size);
            board = board.child(badge);
        }
        board
    }

    fn note_editor(&self, state: &AnnotationState, k: &Kit) -> Option<El> {
        let id = state.selected_note?;
        let (index, mark) = state.marks().iter().enumerate().find(|(_, mark)| mark.id() == id)?;
        let access = self.access.clone();
        let edit = self.access.clone();
        let dismiss = self.access.clone();
        let padding = k.dialog_metrics().padding / 2.0;
        let panel = col()
            .w_full()
            .max_w(340.0)
            .radius(k.radius.md)
            .padding(padding)
            .gap(padding)
            .fill(k.c.layer_01)
            .child(text(format!("Mark {}", index + 1)).font(k.ty.ui_medium).color(k.c.text_base))
            .child(
                TextInput::new(mark.note())
                    .width(None)
                    .label(format!("Note for mark {}", index + 1))
                    .placeholder("Add a note")
                    .on_edit(move |s: &mut S| edit(s).bound_note(id))
                    .build(k)
                    .key(format!("{}-note-{id}", self.key)),
            )
            .child(
                row()
                    .gap(padding)
                    .justify_between()
                    .child(
                        Button::new("Delete mark")
                            .variant(ButtonVariant::Danger)
                            .on_press(move |s: &mut S| {
                                access(s).delete_mark(id);
                            })
                            .build(k),
                    )
                    .child(Button::new("Done").on_press(move |s: &mut S| dismiss(s).selected_note = None).build(k)),
            );
        Some(k.elevate(panel, &k.elevation.overlay))
    }

    fn input(&self) -> Input<S> {
        Input {
            access: self.access.clone(),
            generation: self.generation.clone(),
            hit_tester: self.hit_tester.clone(),
            notify: self.notify.clone(),
        }
    }
}

struct Input<S> {
    access: Access<S>,
    generation: Generation<S>,
    hit_tester: Rc<dyn HitTester>,
    notify: Option<Notify<S>>,
}

impl<S: 'static> Input<S> {
    fn drag(&self, s: &mut S, drag: &Drag, tx: &mut Tx, transform: FrameTransform) {
        // Hobel has already captured and serialized the primary contact reaching this surface.
        // Hosts with a raw pointer stream can instead feed their actual IDs to AnnotationState.
        let pointer_id = 0;
        let at = transform.pixels(drag.window_point());
        let event = match drag.phase {
            Phase::Down => AnnotationEvent::PointerDown { pointer_id, at },
            Phase::Move => AnnotationEvent::PointerMove { pointer_id, at },
            Phase::Up if drag.cancelled() => AnnotationEvent::PointerCancel { pointer_id },
            Phase::Up => AnnotationEvent::PointerUp { pointer_id, at },
        };
        self.dispatch(s, tx, transform, event);
    }

    fn dispatch(&self, s: &mut S, tx: &mut Tx, transform: FrameTransform, event: AnnotationEvent) {
        let generation = (self.generation)(s);
        let status = (self.access)(s).step(event, generation, transform, &*self.hit_tester);
        match status {
            AnnotationStatus::Ignored => tx.live_only(),
            AnnotationStatus::RecaptureRequired | AnnotationStatus::ReadyToSubmit => {
                if let Some(notify) = &self.notify {
                    notify(s, status, tx);
                }
            }
            AnnotationStatus::Updated => {}
        }
    }
}

fn project(at: Point, [w, h]: Point) -> Point {
    [at[0] * w, at[1] * h]
}

fn paint(shape: Shape, geometry: Geometry<'_>, ink: Ink, size: Point, color: Color) -> Shape {
    let project = |p| project(p, size);
    let width = ink.stroke_width(size);
    match geometry {
        Geometry::Pin(at) => {
            let [x, y] = project(at);
            let [rx, ry] = project(ink.pin_radius());
            shape.fill_path(&ellipse([x - rx, y - ry], [x + rx, y + ry]), color)
        }
        Geometry::Circle(lo, hi) => shape.stroke_path(&ellipse(project(lo), project(hi)), width, LineCap::Round, color),
        Geometry::Box(lo, hi) => {
            let [x, y] = project(lo);
            let [r, b] = project(hi);
            shape.stroke_with(vec![[x, y], [r, y], [r, b], [x, b]], true, width, LineCap::Round, color)
        }
        Geometry::Arrow { from, tip, wings } => shape
            .line(project(from), project(tip), width, LineCap::Round, color)
            .stroke(vec![project(wings[0]), project(tip), project(wings[1])], width, color),
        Geometry::Freehand(points) => {
            shape.stroke(points.iter().copied().map(project).collect::<Vec<_>>(), width, color)
        }
    }
}

fn ellipse([x, y]: Point, [r, b]: Point) -> Path {
    const CIRCLE_CONTROL: f32 = 0.552_284_8;
    let (cx, cy) = ((x + r) * 0.5, (y + b) * 0.5);
    let (dx, dy) = ((r - cx) * CIRCLE_CONTROL, (b - cy) * CIRCLE_CONTROL);
    Path::new()
        .move_to([cx, y])
        .cubic_to([cx + dx, y], [r, cy - dy], [r, cy])
        .cubic_to([r, cy + dy], [cx + dx, b], [cx, b])
        .cubic_to([cx - dx, b], [x, cy + dy], [x, cy])
        .cubic_to([x, cy - dy], [cx - dx, y], [cx, y])
        .close()
}
