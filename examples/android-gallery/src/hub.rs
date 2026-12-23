//! The gallery's first page: what the platform reports (app directories, languages, text and
//! motion settings, insets, links, lifecycle) and a button for every demo page.

use hobel::{
    col, row, text, App, AppSpec, Cx, El, LiveRegion, ScrollSpec, SystemBarsAppearance, Tx,
    WindowSpec,
};
use hobel_kit::{root, Button, ButtonVariant, Kit};

/// Lifecycle events kept on screen, newest first.
const EVENTS: usize = 6;

#[derive(Default)]
pub(crate) struct Hub {
    pub(crate) home: crate::home::Home,
    #[cfg(target_os = "android")]
    pub(crate) alarms: crate::alarm_scene::Panel,
    data_dir: Option<String>,
    last_url: Option<String>,
    events: Vec<&'static str>,
}

impl Hub {
    fn log(&mut self, event: &'static str) {
        self.events.insert(0, event);
        self.events.truncate(EVENTS);
    }
}

pub(crate) fn app() -> App<Hub> {
    let app = App::new(AppSpec::new("Hobel on Android", (390.0, 844.0), init, view));
    let handle = app.handle();
    app.on_ready(move |_| {
        let h = handle.clone();
        handle.update(move |s, tx| {
            // Android keeps the icon choice of a page that a recreated activity no longer shows.
            tx.set_system_bars_appearance(SystemBarsAppearance::AUTO);
            #[cfg(target_os = "android")]
            s.alarms.ready(h.clone());
            crate::home::set_handle(s, h);
            crate::home::ready(s, tx);
        });
    })
    .on_open_url(|s, url, tx| {
        if crate::home::route(s, url, tx) {
            #[cfg(target_os = "android")]
            s.alarms.hide_details();
            tx.scroll_to_instant("hub-scroll", 0.0, 0.0);
            return;
        }
        #[cfg(target_os = "android")]
        if let Some(key) = url.strip_prefix("hobel-alarm://show/") {
            s.alarms.show(key);
            tx.scroll_to_instant("hub-scroll", 0.0, 0.0);
            return;
        }
        s.last_url = Some(url.to_owned());
        s.log("link");
    })
    .on_receive_share(|s, content, _| {
        crate::platform_apis::on_receive_share(&content);
        s.log("share");
    })
    .on_visibility(|s, visible, _| {
        s.log(if visible { "visible" } else { "hidden" });
        #[cfg(target_os = "android")]
        if visible {
            s.alarms.refresh();
        }
    })
    .on_focus(|s, focused, _| {
        s.log(if focused {
            "focus gained"
        } else {
            "focus lost"
        })
    })
    .on_rest(|_, _| {
        eprintln!("Android gallery rested");
        false
    })
    .on_memory_warning(|s, _| {
        s.log("memory warning");
        true
    })
}

fn init() -> Hub {
    let data_dir =
        hobel::dirs::AppDirs::new("dev.hobel.gallery").map(|d| d.data().display().to_string());
    Hub {
        data_dir,
        ..Hub::default()
    }
}

const DEMOS: &[(&str, fn())] = &[
    ("Platform APIs", crate::platform_apis::open),
    ("Component gallery", open_components),
    ("Mobile shell", crate::mobile_shell::open),
    ("Keyboard dialog", crate::keyboard_dialog::open),
    ("Native message dialog", crate::dialog_scene::open),
    ("Media session", crate::media_session::open),
    ("System bar icons", crate::system_bars::open),
    #[cfg(target_os = "android")]
    ("Notifications", crate::notify_scene::open),
    #[cfg(target_os = "android")]
    ("Media", crate::media::open),
];

pub(crate) fn view(s: &Hub, cx: &mut Cx<Hub>) -> El {
    let k = Kit::for_cx(cx.system_dark(), cx);
    if cx.is_round_screen() {
        let (w, h) = cx.window_size();
        return hobel_kit::WearScaffold::new()
            .title("Hobel Wear")
            .child(
                text(format!("Round · {}×{} dp", w as i32, h as i32))
                    .w_full()
                    .align(hobel::Align::Center)
                    .font(k.ty.small)
                    .color(k.c.text_muted),
            )
            .children(DEMOS.iter().map(|&(label, open)| {
                Button::new(label)
                    .on_press(move |_: &mut Hub| open())
                    .build(&k)
                    .w_full()
            }))
            .build(&k, cx);
    }
    let [top, right, bottom, left] = cx.safe_area();
    let fact = |name: &'static str, value: String| {
        row()
            .w_full()
            .gap(12.0)
            .child(text(name).font(k.ty.ui).color(k.c.text_muted).w(120.0))
            .child(
                text(value)
                    .font(k.ty.ui)
                    .color(k.c.text_base)
                    .wrap()
                    .grow(1.0)
                    .min_w(0.0),
            )
    };
    let or_none = |v: String| if v.is_empty() { "none".to_owned() } else { v };
    let facts = col()
        .key("facts")
        .w_full()
        .gap(8.0)
        .padding(16.0)
        .radius(12.0)
        .fill(k.c.layer_01)
        .child(fact(
            "Data dir",
            s.data_dir.clone().unwrap_or_else(|| "unavailable".into()),
        ))
        .child(fact("Languages", or_none(cx.system_languages().join(", "))))
        .child(fact("Text scale", format!("{:.2}", cx.system_text_scale())))
        .child(fact("Reduced motion", yes_no(cx.system_reduced_motion())))
        .child(fact(
            "More contrast",
            yes_no(cx.system_increased_contrast()),
        ))
        .child(fact("Accent", format!("{:?}", cx.accent())))
        .child(fact(
            "Safe area",
            format!("{top:.0} {right:.0} {bottom:.0} {left:.0}"),
        ))
        .child(fact("Round screen", yes_no(cx.is_round_screen())))
        .child(fact("Keyboard", format!("{:.0}", cx.keyboard_inset())))
        .child(fact(
            "Last link",
            s.last_url.clone().unwrap_or_else(|| "none".into()),
        ))
        .child(fact("Events", or_none(s.events.join(", "))));
    let announce = |label: &'static str, message: &'static str, how: LiveRegion| {
        Button::new(label)
            .variant(ButtonVariant::Outline)
            .on_press_tx(move |_: &mut Hub, tx: &mut Tx| tx.announce(message, how))
            .build(&k)
            .grow(1.0)
    };
    let body = col().w_full().gap(12.0).padding(16.0).child(
        text("Hobel on Android")
            .font(k.ty.body_medium)
            .color(k.c.text_base),
    );
    #[cfg(target_os = "android")]
    let body = body.child(s.alarms.view(&k));
    let body = body
        .child(crate::home::view(s, cx))
        .child(facts)
        .children(DEMOS.iter().map(|&(label, open)| {
            Button::new(label)
                .on_press(move |_: &mut Hub| open())
                .build(&k)
                .w_full()
        }))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(announce(
                    "Announce politely",
                    "Hobel saved your changes",
                    LiveRegion::Polite,
                ))
                .child(announce(
                    "Announce now",
                    "Hobel connection lost",
                    LiveRegion::Assertive,
                )),
        );
    root(
        col()
            .key("hub")
            .w_full()
            .h_full()
            .fill(k.c.page)
            .pt(top)
            .pr(right)
            .pb(bottom)
            .pl(left)
            .child(
                col()
                    .key("hub-scroll")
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

fn yes_no(on: bool) -> String {
    (if on { "yes" } else { "no" }).to_owned()
}

fn open_components() {
    hobel::open_window(WindowSpec::from_app("components", kit_gallery::build_app()));
}
