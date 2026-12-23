//! Exercises the Android platform APIs (connectivity, biometrics, location, camera capture,
//! photo/folder pickers, file share, incoming share, auth session, system UI, audio routes,
//! and background jobs) on a real device or emulator.

use std::sync::{Arc, Mutex};

use hobel::auth_session::{AuthSessionRequest, AuthSessionResult};
use hobel::background::{self, BackgroundTask};
use hobel::biometrics::{self, BiometricPromptSpec};
use hobel::connectivity;
use hobel::system_ui::{ScreenOrientation, SystemBarsMode};
use hobel::{
    col, list_audio_output_devices, row, text, App, AppSpec, CameraFacing, CaptureOptions,
    CaptureResult, Cx, El, FileDialogOptions, LocationAccuracy, LocationRequest, LocationResult,
    ScrollSpec, ShareFile, ShareRequest, SharedContent, Tx, WindowSpec,
};
use hobel_kit::{root, Button, ButtonVariant, Kit};

static SHARED_LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static JOB_RUNS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub(crate) fn on_receive_share(content: &SharedContent) {
    let summary = format!(
        "text={:?} subject={:?} mime={:?} files={}",
        content.text(),
        content.subject(),
        content.mime(),
        content.files().len(),
    );
    eprintln!("platform_apis: on_receive_share {summary}");
    if let Ok(mut log) = SHARED_LOG.lock() {
        log.push(summary);
    }
}

#[cfg(target_os = "android")]
pub(crate) fn on_background_job(id: u32) {
    eprintln!("platform_apis: background job fired id={id}");
    if let Ok(mut runs) = JOB_RUNS.lock() {
        runs.push(id);
    }
    if id == 4242 {
        // A cold job has no account session. Publish only a public action.
        let card = hobel::home_widgets::Card::new(
            "Sync complete",
            "Open app",
            "hobel-gallery://home/list",
        );
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        hobel::home_widgets::publish("favorites", card, move |result| {
            let _ = send.send(result);
        });
        let result = receive.recv_timeout(std::time::Duration::from_secs(5));
        eprintln!("Gallery widget sync: {result:?}");
    }
}

struct PlatformScene {
    handle: Option<hobel::AppHandle<PlatformScene>>,
    log: Arc<Mutex<Vec<String>>>,
    _net_sub: Option<connectivity::Subscription>,
    status: connectivity::NetworkStatus,
    keep_awake: bool,
    immersive: bool,
    landscape: bool,
    audio_routes: String,
    biometrics_avail: String,
    revision: u64,
}

impl Default for PlatformScene {
    fn default() -> Self {
        Self {
            handle: None,
            log: Arc::new(Mutex::new(Vec::new())),
            _net_sub: None,
            status: connectivity::current(),
            keep_awake: false,
            immersive: false,
            landscape: false,
            audio_routes: String::new(),
            biometrics_avail: String::new(),
            revision: 0,
        }
    }
}

fn push_log(log: &Arc<Mutex<Vec<String>>>, msg: impl Into<String>) {
    let msg = msg.into();
    eprintln!("platform_apis: {msg}");
    if let Ok(mut entries) = log.lock() {
        entries.insert(0, msg);
        entries.truncate(12);
    }
}

fn push_log_and_wake(
    handle: &Option<hobel::AppHandle<PlatformScene>>,
    log: &Arc<Mutex<Vec<String>>>,
    msg: impl Into<String>,
) {
    push_log(log, msg);
    if let Some(h) = handle {
        h.update(|s, _| s.revision = s.revision.wrapping_add(1));
    }
}

pub(crate) fn open() {
    let app = App::new(AppSpec::new(
        "Platform APIs",
        (390.0, 844.0),
        PlatformScene::default,
        view,
    ));
    let handle = app.handle();
    let app = app.on_ready(move |_| {
        let h_sub = handle.clone();
        let sub = connectivity::subscribe(move || {
            let st = connectivity::current();
            h_sub.update(move |s, _| {
                s.status = st;
                push_log(
                    &s.log,
                    format!(
                        "net changed: online={} kind={:?} metered={}",
                        st.online, st.kind, st.metered
                    ),
                );
            });
        });
        let routes = list_audio_output_devices()
            .into_iter()
            .map(|d| {
                format!(
                    "{}({:?}{})",
                    d.name,
                    d.kind,
                    if d.is_active { "*" } else { "" }
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let bio_strict = biometrics::availability();
        let bio_cred = BiometricPromptSpec::new()
            .allow_device_credential(true)
            .availability();
        let st = connectivity::current();
        let h_store = handle.clone();
        handle.update(move |s, _| {
            s.handle = Some(h_store);
            s._net_sub = Some(sub);
            s.status = st;
            s.audio_routes = if routes.is_empty() {
                "none".into()
            } else {
                routes
            };
            s.biometrics_avail = format!("bio={bio_strict:?} cred={bio_cred:?}");
            push_log(
                &s.log,
                format!(
                    "init: online={} kind={:?} metered={} | {} | audio=[{}]",
                    st.online, st.kind, st.metered, s.biometrics_avail, s.audio_routes
                ),
            );
        });
    });
    hobel::open_window(WindowSpec::from_app("platform-apis", app));
}

fn view(s: &PlatformScene, cx: &mut Cx<PlatformScene>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    let [top, right, bottom, left] = cx.safe_area();
    let shared = SHARED_LOG
        .lock()
        .map(|v| v.last().cloned().unwrap_or_else(|| "none".into()))
        .unwrap_or_else(|_| "none".into());
    let job_runs = JOB_RUNS
        .lock()
        .map(|v| format!("{v:?}"))
        .unwrap_or_else(|_| "[]".into());
    let entries = s.log.lock().map(|v| v.clone()).unwrap_or_default();

    let info = col()
        .key("platform-info")
        .w_full()
        .gap(6.0)
        .padding(12.0)
        .radius(12.0)
        .fill(k.c.layer_01)
        .child(
            text(format!(
                "Network: online={} kind={:?} metered={}",
                s.status.online, s.status.kind, s.status.metered
            ))
            .font(k.ty.ui)
            .color(k.c.text_base)
            .wrap(),
        )
        .child(
            text(format!("Biometrics: {}", s.biometrics_avail))
                .font(k.ty.ui)
                .color(k.c.text_base)
                .wrap(),
        )
        .child(
            text(format!("Audio routes: {}", s.audio_routes))
                .font(k.ty.ui)
                .color(k.c.text_base)
                .wrap(),
        )
        .child(
            text(format!(
                "Keep awake: {} | Bars: {:?} | Orient: {:?}",
                s.keep_awake,
                hobel::system_ui::system_bars(),
                hobel::system_ui::screen_orientation()
            ))
            .font(k.ty.ui)
            .color(k.c.text_base)
            .wrap(),
        )
        .child(
            text(format!("Incoming share: {shared}"))
                .font(k.ty.ui)
                .color(k.c.text_base)
                .wrap(),
        )
        .child(
            text(format!("Job runs: {job_runs}"))
                .font(k.ty.ui)
                .color(k.c.text_base)
                .wrap(),
        );

    let log_box = col()
        .key("platform-log")
        .w_full()
        .gap(4.0)
        .padding(12.0)
        .radius(12.0)
        .fill(k.c.layer_01)
        .child(text("Event log").font(k.ty.ui_medium).color(k.c.text_muted))
        .children(
            entries
                .into_iter()
                .map(|line| text(line).font(k.ty.small).color(k.c.text_base).wrap()),
        );

    let btn = |label: &'static str, f: fn(&mut PlatformScene, &mut Tx)| {
        Button::new(label)
            .variant(ButtonVariant::Outline)
            .on_press_tx(f)
            .build(&k)
            .w_full()
    };

    let body = col()
        .w_full()
        .gap(10.0)
        .padding(16.0)
        .child(
            text("Platform APIs Probe")
                .font(k.ty.body_medium)
                .color(k.c.text_base),
        )
        .child(info)
        .child(btn("Location (Fine)", |s, tx| {
            let log = Arc::clone(&s.log);
            let h = s.handle.clone();
            push_log(&log, "location: requesting fine...");
            tx.request_location(
                LocationRequest::new().accuracy(LocationAccuracy::Fine),
                move |res| {
                    let msg = match res {
                        LocationResult::Fix(f) => format!(
                            "location fix: {:.4}, {:.4} acc={:?}",
                            f.latitude(),
                            f.longitude(),
                            f.accuracy_m()
                        ),
                        other => format!("location result: {other:?}"),
                    };
                    push_log_and_wake(&h, &log, msg);
                },
            );
        }))
        .child(btn("Biometric Prompt", |s, tx| {
            let log = Arc::clone(&s.log);
            let h = s.handle.clone();
            let spec = BiometricPromptSpec::new()
                .title("Verify Hobel")
                .subtitle("Biometric QA probe")
                .allow_device_credential(true);
            tx.authenticate_biometrics(spec, move |res| {
                push_log_and_wake(&h, &log, format!("biometrics: {res:?}"));
            });
        }))
        .child(btn("Toggle Keep Awake", |s, tx| {
            s.keep_awake = !s.keep_awake;
            tx.set_keep_awake(s.keep_awake);
            push_log(&s.log, format!("keep_awake={}", s.keep_awake));
        }))
        .child(btn("Toggle Immersive Bars", |s, tx| {
            s.immersive = !s.immersive;
            let mode = if s.immersive {
                SystemBarsMode::Immersive
            } else {
                SystemBarsMode::Normal
            };
            tx.set_system_bars(mode);
            push_log(&s.log, format!("system_bars={mode:?}"));
        }))
        .child(btn("Toggle Landscape Lock", |s, tx| {
            s.landscape = !s.landscape;
            let orient = if s.landscape {
                ScreenOrientation::Landscape
            } else {
                ScreenOrientation::Auto
            };
            tx.set_screen_orientation(orient);
            push_log(&s.log, format!("orientation={orient:?}"));
        }))
        .child(btn("Schedule Background Job", |s, _tx| {
            let task = BackgroundTask {
                id: 4242,
                interval_mins: 15,
                require_network: false,
                require_unmetered: false,
                require_charging: false,
                persisted: false,
            };
            let res = background::schedule(task);
            push_log(&s.log, format!("job schedule(4242): {res:?}"));
        }))
        .child(btn("Cancel Background Job", |s, _tx| {
            let res = background::cancel(4242);
            push_log(&s.log, format!("job cancel(4242): {res:?}"));
        }))
        .child(btn("Share File Attachment", |s, tx| {
            let log = Arc::clone(&s.log);
            let h = s.handle.clone();
            let req = ShareRequest::text("Hello from Hobel QA")
                .title("Hobel File Share")
                .file(ShareFile::from_bytes(
                    "qa-note.txt",
                    "text/plain",
                    b"Hobel file attachment test".to_vec(),
                ));
            tx.share_then(req, move |res| {
                push_log_and_wake(&h, &log, format!("share_file: {res:?}"));
            });
        }))
        .child(btn("Pick Photos", |s, tx| {
            let log = Arc::clone(&s.log);
            let h = s.handle.clone();
            push_log(&log, "pick_photos: launching...");
            tx.pick_photos(true, move |_s: &mut PlatformScene, res, _tx| {
                push_log_and_wake(
                    &h,
                    &log,
                    format!("pick_photos: {:?}", res.map(|v| v.map(|f| f.len()))),
                );
            });
        }))
        .child(btn("Capture Photo", |s, tx| {
            let log = Arc::clone(&s.log);
            let h = s.handle.clone();
            push_log(&log, "capture_photo: launching...");
            tx.capture_photo(
                CaptureOptions::new().facing(CameraFacing::Back),
                move |res| {
                    let msg = match res {
                        CaptureResult::Captured(f) => format!("capture_photo: ok {}", f.name()),
                        other => format!("capture_photo: {other:?}"),
                    };
                    push_log_and_wake(&h, &log, msg);
                },
            );
        }))
        .child(btn("Pick Folder", |s, tx| {
            let log = Arc::clone(&s.log);
            let h = s.handle.clone();
            push_log(&log, "pick_folder: launching...");
            tx.pick_folder(
                FileDialogOptions::new(),
                move |_s: &mut PlatformScene, folder, _tx| {
                    push_log_and_wake(
                        &h,
                        &log,
                        format!("pick_folder: {:?}", folder.map(|f| f.name().to_owned())),
                    );
                },
            );
        }))
        .child(btn("Auth Session", |s, _tx| {
            let log = Arc::clone(&s.log);
            let h = s.handle.clone();
            push_log(&log, "auth_session: launching...");
            AuthSessionRequest::new("https://example.com", "hobel-gallery").open_then(move |res| {
                let msg = match res {
                    AuthSessionResult::CallbackUrl(u) => format!("auth_session: callback {u}"),
                    other => format!("auth_session: {other:?}"),
                };
                push_log_and_wake(&h, &log, msg);
            });
        }))
        .child(btn("Open App Settings", |s, tx| {
            let ok = tx.open_app_settings();
            push_log(&s.log, format!("open_app_settings: {ok}"));
        }))
        .child(row().w_full().child(log_box));

    root(
        col()
            .key("platform-apis-root")
            .w_full()
            .h_full()
            .fill(k.c.page)
            .pt(top)
            .pr(right)
            .pb(bottom)
            .pl(left)
            .child(
                col()
                    .key("platform-apis-scroll")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(body),
            ),
        Vec::new(),
    )
}
