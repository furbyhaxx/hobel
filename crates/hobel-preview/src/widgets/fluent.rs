//! Explicit Fluent 2 widgets (`fluentButton`, `fluentCard`, `fluentSwitch`, `fluentInfoBar`,
//! `fluentBadge`, `fluentSettingsRow`) available regardless of the active theme.

use hobel::{Tx, col, row, text};
use hobel_fluent::{
    Button, ButtonAppearance, Card, InfoBadge, NoticeIntent, SettingsRow, Switch,
};
use hobel_script::{Data, HostNode, ScriptOptions};

use crate::store::HasWidgetStore;

use super::{WidgetEnv, text_or_prop};

pub(crate) fn register<S: HasWidgetStore>(
    opts: ScriptOptions,
    env: &WidgetEnv,
) -> ScriptOptions {
    opts.node(build_button::<S>(env.clone()))
        .node(build_card(env.clone()))
        .node(build_switch::<S>(env.clone()))
        .node(build_info_bar(env.clone()))
        .node(build_badge(env.clone()))
        .node(build_settings_row(env.clone()))
}

fn build_button<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("fluentButton", move |args| {
        let t = env.resolved(args);
        let label = text_or_prop(args, "label");
        let key = args.string("key").unwrap_or("fluent-btn").to_owned();
        let disabled = args.flag("disabled");
        let appearance = match args.string("appearance").unwrap_or("secondary") {
            "primary" => ButtonAppearance::Primary,
            "outline" => ButtonAppearance::Outline,
            "subtle" => ButtonAppearance::Subtle,
            "transparent" => ButtonAppearance::Transparent,
            _ => ButtonAppearance::Secondary,
        };
        let on_press = args.press_later("onPress");
        Ok(Button::new(key, label)
            .appearance(appearance)
            .disabled(disabled)
            .build(&t.fluent, move |s: &mut S, tx: &mut Tx| {
                if let Some(cb) = &on_press {
                    cb.run(s, tx, Vec::new());
                }
            }))
    })
}

fn build_card(env: WidgetEnv) -> HostNode {
    HostNode::new("fluentCard", move |args| {
        let t = env.resolved(args);
        let key = args.string("key").unwrap_or("fluent-card").to_owned();
        let title = args.string("title").map(str::to_owned);
        let children = std::mem::take(&mut args.children);
        let mut card = Card::new(key, title.clone().unwrap_or_else(|| "Card".into()))
            .body(col().w_full().gap(8.0).children(children));
        if let Some(heading) = title {
            card = card.header(text(heading).font(hobel_fluent::FluentTheme::SUBTITLE).color(t.fluent.text()));
        }
        Ok(card.build(&t.fluent).w_full())
    })
}

fn build_switch<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("fluentSwitch", move |args| {
        let t = env.resolved(args);
        let key = args.string("key").unwrap_or("fluent-sw").to_owned();
        let label = text_or_prop(args, "label");
        let checked = args.flag("checked");
        let disabled = args.flag("disabled");
        let on_change = args.press_later("onChange");
        Ok(Switch::new(key, label, checked)
            .disabled(disabled)
            .build(&t.fluent, move |s: &mut S, next: bool, tx: &mut Tx| {
                if let Some(cb) = &on_change {
                    cb.run(s, tx, vec![("checked", Data::Bool(next))]);
                }
            }))
    })
}

fn build_info_bar(env: WidgetEnv) -> HostNode {
    HostNode::new("fluentInfoBar", move |args| {
        let t = env.resolved(args);
        let title = args.string("title").unwrap_or("Notice").to_owned();
        let body = args.string("body").or_else(|| args.content()).map(str::to_owned);
        let intent = match args.string("severity").unwrap_or("info") {
            "success" => NoticeIntent::Success,
            "warning" => NoticeIntent::Warning,
            "error" | "danger" => NoticeIntent::Error,
            _ => NoticeIntent::Info,
        };
        let accent = match intent {
            NoticeIntent::Success => t.success,
            NoticeIntent::Warning => t.warning,
            NoticeIntent::Error => t.danger,
            NoticeIntent::Info => t.fluent.accent(),
        };
        let mut content = col()
            .w_full()
            .gap(2.0)
            .child(text(title).font(t.fluent.body_style()).color(t.fluent.text()));
        if let Some(b) = body {
            content = content.child(
                text(b)
                    .font(hobel_fluent::FluentTheme::CAPTION)
                    .color(t.fluent.secondary_text())
                    .wrap(),
            );
        }
        let bar = row()
            .w_full()
            .padding(12.0)
            .gap(10.0)
            .radius(6.0)
            .fill(t.fluent.surface().mix(accent, 0.08))
            .border(1.0, t.fluent.surface().mix(accent, 0.30))
            .role("status")
            .child(content);
        Ok(match args.string("key") {
            Some(k) => bar.key(k),
            None => bar,
        })
    })
}

fn build_badge(env: WidgetEnv) -> HostNode {
    HostNode::new("fluentBadge", move |args| {
        let t = env.resolved(args);
        let label = text_or_prop(args, "label");
        let badge = if let Ok(count) = label.parse::<u64>() {
            InfoBadge::count(count, format!("{count} items")).build(&t.fluent)
        } else if label.is_empty() {
            InfoBadge::dot("Status").build(&t.fluent)
        } else {
            row()
                .h(20.0)
                .px(8.0)
                .center()
                .radius(999.0)
                .fill(t.fluent.accent())
                .child(text(label).font(hobel_fluent::FluentTheme::CAPTION).color(hobel::Color::WHITE))
        };
        Ok(match args.string("key") {
            Some(k) => badge.key(k),
            None => badge,
        })
    })
}

fn build_settings_row(env: WidgetEnv) -> HostNode {
    HostNode::new("fluentSettingsRow", move |args| {
        let t = env.resolved(args);
        let title = args.string("title").unwrap_or("").to_owned();
        let description = args.string("description").unwrap_or("").to_owned();
        let children = std::mem::take(&mut args.children);
        let trailing = row().gap(8.0).center_y().children(children);
        let built = SettingsRow::plain(&title, &description).content(&t.fluent, trailing);
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}
