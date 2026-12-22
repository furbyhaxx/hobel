//! System bar icon page: fixed light and dark surfaces under both bars, with the icon contrast of
//! each bar chosen by the app instead of the system theme.

use hobel::color::oklch;
use hobel::system_ui::{system_bars, system_bars_appearance};
use hobel::{
    AppSpec, Color, Cx, El, SystemBarIcons, SystemBarsAppearance, SystemBarsMode, Tx, WindowSpec,
    col, el, text,
};

const ICONS: [SystemBarIcons; 3] = [
    SystemBarIcons::Auto,
    SystemBarIcons::Light,
    SystemBarIcons::Dark,
];
const SURFACES: [&str; 4] = ["Light", "Dark", "Light top, dark bottom", "Dark top, light bottom"];

struct Bars {
    status: usize,
    navigation: usize,
    surface: usize,
    immersive: bool,
}

impl Bars {
    /// Starts from what the app last asked for: the policy outlives this page and the activity.
    fn current() -> Self {
        let icons = system_bars_appearance();
        let index = |choice| ICONS.iter().position(|icons| *icons == choice).unwrap_or(0);
        Self {
            status: index(icons.status_bar),
            navigation: index(icons.navigation_bar),
            surface: 0,
            immersive: system_bars() == SystemBarsMode::Immersive,
        }
    }
}

pub(crate) fn open() {
    hobel::open_window(WindowSpec::new(
        "system-bars",
        AppSpec::new("System bar icons", (390.0, 844.0), Bars::current, view),
    ));
}

fn apply(bars: &Bars, tx: &mut Tx) {
    tx.set_system_bars_appearance(SystemBarsAppearance::new(
        ICONS[bars.status],
        ICONS[bars.navigation],
    ));
}

fn button(id: &'static str, label: String, press: impl Fn(&mut Bars, &mut Tx) + 'static) -> El {
    el().key(id)
        .role("button")
        .label(&label)
        .focusable(true)
        .radius(8.0)
        .fill(oklch(0.40, 0.11, 251.0))
        .padding(12.0)
        .on_press_tx(press)
        .child(text(label).color(Color::WHITE))
}

fn view(bars: &Bars, cx: &mut Cx<Bars>) -> El {
    let [top, right, bottom, left] = cx.safe_area();
    let (light, dark) = (oklch(0.97, 0.012, 251.0), oklch(0.18, 0.025, 251.0));
    let (upper, lower) = match bars.surface {
        0 => (light, light),
        1 => (dark, dark),
        2 => (light, dark),
        _ => (dark, light),
    };
    let ink = |surface: Color| if surface == light { Color::BLACK } else { Color::WHITE };
    // Both halves run under the bars; only their content keeps clear of them.
    col()
        .w_full()
        .h_full()
        .child(
            col()
                .w_full()
                .grow(1.0)
                .gap(10.0)
                .pt(top + 18.0)
                .pr(right + 18.0)
                .pl(left + 18.0)
                .fill(upper)
                .child(button("back", "Back to components".into(), |_, tx| {
                    tx.set_system_bars(SystemBarsMode::Normal);
                    tx.set_system_bars_appearance(SystemBarsAppearance::AUTO);
                    tx.close_window();
                }))
                .child(button(
                    "status-icons",
                    format!("Status bar icons: {:?}", ICONS[bars.status]),
                    |s, tx| {
                        s.status = (s.status + 1) % ICONS.len();
                        apply(s, tx);
                    },
                ))
                .child(button(
                    "navigation-icons",
                    format!("Navigation bar icons: {:?}", ICONS[bars.navigation]),
                    |s, tx| {
                        s.navigation = (s.navigation + 1) % ICONS.len();
                        apply(s, tx);
                    },
                ))
                .child(button(
                    "surface",
                    format!("Surface: {}", SURFACES[bars.surface]),
                    |s, _| s.surface = (s.surface + 1) % SURFACES.len(),
                ))
                .child(button(
                    "immersive",
                    format!("Bars: {}", if bars.immersive { "hidden until swipe" } else { "shown" }),
                    |s, tx| {
                        s.immersive = !s.immersive;
                        tx.set_system_bars(if s.immersive {
                            SystemBarsMode::Immersive
                        } else {
                            SystemBarsMode::Normal
                        });
                    },
                ))
                .child(text("Dark icons suit a light surface.").color(ink(upper))),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .justify_end()
                .pr(right + 18.0)
                .pb(bottom + 18.0)
                .pl(left + 18.0)
                .fill(lower)
                .child(text("Light icons suit a dark surface.").color(ink(lower))),
        )
}
