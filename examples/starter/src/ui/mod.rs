//! The shell around the screens. It picks tabs or a sidebar from the window's width, so screens
//! never ask which platform they run on.

mod plans;
mod settings;
mod sheets;
mod today;

use hobel::{Cx, El};
use hobel_icons as icons;
use hobel_kit::{Adaptive, NavDestination, NavigationBar, Scaffold, ToastNotice, SIDEBAR_BREAKPOINT};

use crate::app::{State, Tab};
use crate::model::{Appearance, Data};
use crate::theme;

type Scene = (&'static str, fn(&mut State));

/// Every state worth looking at. `hobel review` renders each on all devices.
pub const SCENES: &[Scene] = &[
    ("today", |s| s.loaded(Data::sample(), None)),
    ("plans", |s| {
        s.loaded(Data::sample(), None);
        s.tab = Tab::Plans;
    }),
    ("plan", |s| {
        s.loaded(Data::sample(), None);
        s.show_plan(2);
    }),
    ("settings", |s| {
        s.loaded(Data::sample(), None);
        s.tab = Tab::Settings;
    }),
    ("new-plan", |s| {
        s.loaded(Data::sample(), None);
        s.start_plan();
    }),
    ("deleted", |s| {
        s.loaded(Data::sample(), None);
        s.tab = Tab::Plans;
        s.toasts.stage(ToastNotice::new("Deleted “Water the plants”").action("Undo", |_, _| {}).duration(Some(8.0)));
    }),
    ("empty", |s| {
        s.loaded(Data::default(), None);
        s.tab = Tab::Plans;
    }),
];

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = match s.data.appearance {
        Appearance::System => cx.system_dark(),
        Appearance::Light => false,
        Appearance::Dark => true,
    };
    let k = theme::BRAND.kit(dark, cx);
    let a = Adaptive::of(cx);

    let screen = match s.tab {
        Tab::Today => today::screen(s, &k, &a),
        Tab::Plans => plans::screen(s, &k, &a),
        Tab::Settings => settings::screen(s, &k, &a),
    };
    let open = s.data.open().count();
    let mut plans = NavDestination::new(Tab::Plans.id(), "Plans", &icons::LIST_TODO);
    if open > 0 {
        plans = plans.badge(open.to_string());
    }
    let mut shell = Scaffold::new(screen).toasts(s.toasts.build(&k, |s| &mut s.toasts)).navigation(
        NavigationBar::new("Main", s.tab.id())
            .docked()
            .brand(theme::APP_NAME, theme::APP_MARK)
            .destination(NavDestination::new(Tab::Today.id(), "Today", &icons::SUN))
            .destination(plans)
            .destination(NavDestination::new(Tab::Settings.id(), "Settings", &icons::SETTINGS))
            .on_select(|s: &mut State, id| s.go(id)),
    );
    let phone = cx.window_size().0 < SIDEBAR_BREAKPOINT;
    if !phone || (s.tab != Tab::Settings && s.open_plan.is_none()) {
        shell = shell.primary_action("New plan", &icons::PLUS, State::start_plan);
    }
    sheets::mount(s, &k, cx);
    shell.build(&k, cx)
}
