//! Theme-adaptive display, action, layout, and data widgets.

use hobel::{Color, Tx, col, el, row, text};
use hobel_fluent::{Button as FluentButton, ButtonAppearance, Card as FluentCard};
use hobel_kit::{
    Avatar, Badge, BadgeVariant, Button, ButtonVariant, Card, Divider, Keybind, Progress,
    Skeleton,
};
use hobel_script::{Data, HostNode, ScriptOptions};

use crate::theme::PreviewTheme;

use super::{WidgetEnv, parse_options, require_key, text_or_prop};

pub(crate) fn register<S: 'static>(
    opts: ScriptOptions,
    env: &WidgetEnv,
) -> ScriptOptions {
    opts.node(build_button::<S>(env.clone()))
        .node(build_card(env.clone()))
        .node(build_badge(env.clone()))
        .node(build_tag::<S>(env.clone()))
        .node(build_divider(env.clone()))
        .node(build_notice(env.clone()))
        .node(build_accordion::<S>(env.clone()))
        .node(build_tabs::<S>(env.clone()))
        .node(build_progress(env.clone()))
        .node(build_skeleton(env.clone()))
        .node(build_avatar(env.clone()))
        .node(build_list_row::<S>(env.clone()))
        .node(build_settings_row(env.clone()))
        .node(build_table::<S>(env.clone()))
        .node(build_dialog::<S>(env.clone()))
        .node(build_keybind(env.clone()))
}

fn build_button<S: 'static>(env: WidgetEnv) -> HostNode {
    HostNode::new("button", move |args| {
        let t = env.resolved(args);
        let label = text_or_prop(args, "label");
        let token_accent = env.tokens.borrow().mode(args.dark()).colors.get("color.accent").copied();
        let variant = args.string("variant").unwrap_or(if token_accent.is_some() { "primary" } else { "secondary" });
        let style = |button: hobel::El| match (variant, token_accent) {
            ("primary", Some(accent)) => button.fill(accent),
            _ => button,
        };
        let disabled = args.flag("disabled");
        let key = args.string("key").unwrap_or("btn").to_owned();
        let on_press = args.press_later("onPress");

        if matches!(t.kind, PreviewTheme::Fluent) {
            let appearance = match variant {
                "primary" => ButtonAppearance::Primary,
                "outline" => ButtonAppearance::Outline,
                "subtle" | "ghost" => ButtonAppearance::Subtle,
                _ => ButtonAppearance::Secondary,
            };
            let btn = FluentButton::new(key, label)
                .appearance(appearance)
                .disabled(disabled)
                .build(&t.fluent, move |s: &mut S, tx: &mut Tx| {
                    if let Some(cb) = &on_press {
                        cb.run(s, tx, Vec::new());
                    }
                });
            return Ok(style(btn));
        }

        if matches!(
            t.kind,
            PreviewTheme::Islands | PreviewTheme::IslandsNavy | PreviewTheme::IslandsSlate
        ) {
            let mut btn = if variant == "primary" {
                t.islands.filled_button(&t.kit, label)
            } else {
                t.islands.outlined_button(&t.kit, label)
            }
            .disabled(disabled);
            if let Some(cb) = on_press {
                btn = btn.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                    cb.run(s, tx, Vec::new());
                });
            }
            return Ok(style(btn.build(&t.kit).key(key)));
        }

        let kit_variant = match variant {
            "primary" => ButtonVariant::Contrast,
            "danger" => ButtonVariant::Danger,
            "outline" => ButtonVariant::Outline,
            "ghost" | "subtle" => ButtonVariant::Ghost,
            _ => ButtonVariant::Neutral,
        };
        let mut btn = Button::new(label).variant(kit_variant).disabled(disabled);
        if let Some(cb) = on_press {
            btn = btn.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                cb.run(s, tx, Vec::new());
            });
        }
        Ok(style(btn.build(&t.kit).key(key)))
    })
}

fn build_card(env: WidgetEnv) -> HostNode {
    HostNode::new("card", move |args| {
        let t = env.resolved(args);
        let title = args.string("title").map(str::to_owned);
        let subtitle = args.string("subtitle").map(str::to_owned);
        let tokens = env.tokens.borrow();
        let colors = &tokens.mode(args.dark()).colors;
        let accent = args.color("accent").or_else(|| colors.get("color.accent").copied());
        let style = |card: hobel::El| match colors.get("color.card") {
            Some(&color) => card.fill(color),
            None => card,
        };
        let key = args.string("key").unwrap_or("card").to_owned();
        let children = std::mem::take(&mut args.children);

        if matches!(t.kind, PreviewTheme::Fluent) {
            let mut body = col().w_full().gap(8.0);
            if let Some(sub) = subtitle {
                body = body.child(text(sub).font(hobel_fluent::FluentTheme::CAPTION).color(t.text_secondary).wrap());
            }
            body = body.children(children);
            let mut card = FluentCard::new(key, title.clone().unwrap_or_else(|| "Card".into())).body(body);
            if let Some(heading) = title {
                card = card.header(text(heading).font(hobel_fluent::FluentTheme::SUBTITLE).color(t.text));
            }
            let card = style(card.build(&t.fluent).w_full());
            return Ok(match accent {
                Some(c) => card.border_sides([0.0, 0.0, 0.0, 2.0], c),
                None => card,
            });
        }

        if matches!(
            t.kind,
            PreviewTheme::Islands | PreviewTheme::IslandsNavy | PreviewTheme::IslandsSlate
        ) {
            let mut inner = col().w_full().gap(8.0);
            if let Some(heading) = title {
                inner = inner.child(text(heading).font(t.kit.ty.ui_medium).color(t.text));
            }
            if let Some(sub) = subtitle {
                inner = inner.child(text(sub).font(t.kit.ty.small_medium).color(t.text_secondary).wrap());
            }
            inner = inner.children(children);
            return Ok(style(t
                .islands
                .accent_card(accent.unwrap_or(t.accent), inner)
                .key(key)
                .w_full()));
        }

        let mut card = Card::new();
        if let Some(c) = accent {
            card = card.accent(c);
        }
        if let Some(heading) = title {
            card = card.title(heading, None);
        }
        if let Some(sub) = subtitle {
            card = card.description(sub);
        }
        for child in children {
            card = card.child(child);
        }
        Ok(style(card.build(&t.kit).key(key).w_full()))
    })
}

fn build_badge(env: WidgetEnv) -> HostNode {
    HostNode::new("badge", move |args| {
        let t = env.resolved(args);
        let label = text_or_prop(args, "label");
        let variant = args.string("variant").unwrap_or("default");

        let built = match variant {
            "accent" => Badge::new(label).variant(BadgeVariant::Accent).build(&t.kit),
            "success" | "warning" | "danger" => {
                let ink = match variant {
                    "success" => t.success,
                    "warning" => t.warning,
                    _ => t.danger,
                };
                row()
                    .h(20.0)
                    .px(7.0)
                    .center()
                    .radius(4.0)
                    .fill(ink.alpha(0.16))
                    .border(0.5, ink.alpha(0.45))
                    .child(text(label).font(t.kit.ty.small_medium).color(ink))
            }
            _ => Badge::new(label).variant(BadgeVariant::Neutral).build(&t.kit),
        };
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}

fn build_tag<S: 'static>(env: WidgetEnv) -> HostNode {
    HostNode::new("tag", move |args| {
        let t = env.resolved(args);
        let label = text_or_prop(args, "label");
        let key = args.string("key").unwrap_or("tag").to_owned();
        let on_dismiss = args.press_later("onDismiss");

        let mut r = row()
            .key(key.clone())
            .h(24.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(999.0)
            .fill(t.card)
            .border(1.0, t.border)
            .child(text(label).font(t.kit.ty.small_medium).color(t.text));
        if let Some(cb) = on_dismiss {
            r = r.child(
                row()
                    .key(format!("{key}-dismiss"))
                    .size(16.0, 16.0)
                    .center()
                    .radius(8.0)
                    .hover_fill(t.kit.c.hover)
                    .role("button")
                    .label("Dismiss")
                    .focusable(true)
                    .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                        cb.run(s, tx, Vec::new());
                    })
                    .child(text("×").font(t.kit.ty.small_medium).color(t.text_secondary)),
            );
        }
        Ok(r)
    })
}

fn build_divider(env: WidgetEnv) -> HostNode {
    HostNode::new("divider", move |args| {
        let t = env.resolved(args);
        if args.flag("vertical") {
            return Ok(Divider::vertical().build(&t.kit));
        }
        let Some(label) = args.string("label") else {
            return Ok(Divider::horizontal().build(&t.kit));
        };
        Ok(row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(Divider::horizontal().build(&t.kit).grow(1.0))
            .child(text(label).font(t.kit.ty.small_medium).color(t.text_secondary))
            .child(Divider::horizontal().build(&t.kit).grow(1.0)))
    })
}

fn build_notice(env: WidgetEnv) -> HostNode {
    HostNode::new("notice", move |args| {
        let t = env.resolved(args);
        let title = args.string("title").map(str::to_owned);
        let body = args
            .string("message")
            .or_else(|| args.content())
            .map(str::to_owned);
        let severity = args.string("severity").unwrap_or("info");
        let accent = match severity {
            "success" => t.success,
            "warning" => t.warning,
            "error" | "danger" => t.danger,
            _ => t.accent,
        };
        let mut inner = col().w_full().gap(4.0);
        if let Some(heading) = title {
            inner = inner.child(text(heading).font(t.kit.ty.body_medium).color(t.text));
        }
        if let Some(msg) = body {
            inner = inner.child(text(msg).font(t.kit.ty.body).color(t.text_secondary).wrap());
        }
        let children = std::mem::take(&mut args.children);
        inner = inner.children(children);

        let card = row()
            .w_full()
            .padding(12.0)
            .gap(10.0)
            .radius(6.0)
            .fill(accent.alpha(0.10))
            .border(1.0, accent.alpha(0.35))
            .role("status")
            .child(el().w(3.0).radius(2.0).fill(accent).a11y_hidden())
            .child(inner.grow(1.0).min_w(0.0));
        Ok(match args.string("key") {
            Some(k) => card.key(k),
            None => card,
        })
    })
}

fn build_accordion<S: 'static>(env: WidgetEnv) -> HostNode {
    HostNode::new("accordion", move |args| {
        let key = require_key(args, "accordion")?;
        let t = env.resolved(args);
        let title = args.string("title").unwrap_or("Details").to_owned();
        let default_open = args.flag("defaultOpen");
        let open = env.store.is_open(&key, default_open);
        let on_toggle = args.press_later("onToggle");
        let children = std::mem::take(&mut args.children);

        let key_toggle = key.clone();
        let store = env.store.clone();
        let header = row()
            .key(format!("{key}-header"))
            .w_full()
            .px(12.0)
            .py(10.0)
            .gap(8.0)
            .center_y()
            .hover_fill(t.kit.c.hover)
            .role("button")
            .expanded(open)
            .focusable(true)
            .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                let next = store.toggle_open(&key_toggle, default_open);
                if let Some(cb) = &on_toggle {
                    cb.run(s, tx, vec![("open", Data::Bool(next))]);
                }
            })
            .child(
                text(if open { "▾" } else { "▸" })
                    .font(t.kit.ty.body_medium)
                    .color(t.text_secondary),
            )
            .child(text(title).font(t.kit.ty.body_medium).color(t.text).grow(1.0));

        let mut root = col()
            .key(key)
            .w_full()
            .radius(6.0)
            .fill(t.surface)
            .border(1.0, t.border)
            .clip_rounded(6.0)
            .child(header);
        if open {
            root = root.child(
                col()
                    .w_full()
                    .px(12.0)
                    .pb(12.0)
                    .pt(4.0)
                    .gap(8.0)
                    .children(children),
            );
        }
        Ok(root)
    })
}

fn build_tabs<S: 'static>(env: WidgetEnv) -> HostNode {
    HostNode::new("tabs", move |args| {
        let t = env.resolved(args);
        let items = parse_options(args.data("items"));
        let active = args.string("active").unwrap_or("").to_owned();
        let key = args.string("key").unwrap_or("tabs").to_owned();
        let on_change = args.press_later("onChange");

        let mut bar = row()
            .key(key.clone())
            .w_full()
            .gap(4.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            .role("tablist");

        for (i, item) in items.into_iter().enumerate() {
            let is_active = item.value == active || (active.is_empty() && i == 0);
            let id = item.value.clone();
            let cb = on_change.clone();
            let mut tab = row()
                .key(format!("{key}-tab-{i}"))
                .px(12.0)
                .py(8.0)
                .center_y()
                .radius(4.0)
                .hover_fill(t.kit.c.hover)
                .role("tab")
                .focusable(true)
                .focus_selected(is_active)
                .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                    if let Some(cb) = &cb {
                        cb.run(s, tx, vec![("id", Data::String(id.clone()))]);
                    }
                })
                .child(
                    text(item.label)
                        .font(t.kit.ty.body_medium)
                        .color(if is_active { t.accent } else { t.text_secondary }),
                );
            if is_active {
                tab = tab.border_sides([0.0, 0.0, 2.0, 0.0], t.accent);
            }
            bar = bar.child(tab);
        }
        Ok(bar)
    })
}

fn build_progress(env: WidgetEnv) -> HostNode {
    HostNode::new("progress", move |args| {
        let t = env.resolved(args);
        let label = args.string("label").map(str::to_owned);
        let bar = match args.number("value") {
            Some(v) => Progress::new(Some(v.clamp(0.0, 1.0) as f32)).build(&t.kit),
            None => Progress::new(None).build(&t.kit),
        };
        let Some(l) = label else {
            return Ok(bar.w_full());
        };
        Ok(col()
            .w_full()
            .gap(4.0)
            .child(text(l).font(t.kit.ty.small_medium).color(t.text_secondary))
            .child(bar.w_full()))
    })
}

fn build_skeleton(env: WidgetEnv) -> HostNode {
    HostNode::new("skeleton", move |args| {
        let t = env.resolved(args);
        let w = args.number("w").map(|n| n as f32);
        let h = args.number("h").unwrap_or(16.0) as f32;
        let r = args.number("radius").unwrap_or(6.0) as f32;
        let mut built = Skeleton::rectangle(h, r).build(&t.kit);
        if let Some(width) = w {
            built = built.w(width);
        }
        Ok(built)
    })
}

fn build_avatar(env: WidgetEnv) -> HostNode {
    HostNode::new("avatar", move |args| {
        let t = env.resolved(args);
        let name = text_or_prop(args, "name");
        let size = args.number("size").unwrap_or(32.0) as f32;
        Ok(Avatar::new(name).size(size).build(&t.kit))
    })
}

fn build_list_row<S: 'static>(env: WidgetEnv) -> HostNode {
    HostNode::new("listRow", move |args| {
        let t = env.resolved(args);
        let label = text_or_prop(args, "label");
        let subtitle = args.string("subtitle").map(str::to_owned);
        let selected = args.flag("selected");
        let on_press = args.press_later("onPress");
        let children = std::mem::take(&mut args.children);

        if matches!(
            t.kind,
            PreviewTheme::Islands | PreviewTheme::IslandsNavy | PreviewTheme::IslandsSlate
        ) && subtitle.is_none()
            && children.is_empty()
        {
            let mut r = t.islands.list_row(label, None, selected);
            if let Some(cb) = on_press {
                r = r.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                    cb.run(s, tx, Vec::new());
                });
            }
            return Ok(match args.string("key") {
                Some(k) => r.key(k),
                None => r,
            });
        }

        let mut text_col = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(text(label).font(t.kit.ty.body_medium).color(t.text).truncate());
        if let Some(sub) = subtitle {
            text_col = text_col.child(
                text(sub)
                    .font(t.kit.ty.small_medium)
                    .color(t.text_secondary)
                    .truncate(),
            );
        }

        let mut r = row()
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(10.0)
            .center_y()
            .radius(6.0)
            .fill(if selected { t.accent.alpha(0.16) } else { Color::TRANSPARENT })
            .hover_fill(t.kit.c.hover)
            .role("option")
            .focus_selected(selected)
            .child(text_col)
            .children(children);
        if let Some(cb) = on_press {
            r = r.focusable(true).on_press_tx(move |s: &mut S, tx: &mut Tx| {
                cb.run(s, tx, Vec::new());
            });
        }
        Ok(match args.string("key") {
            Some(k) => r.key(k),
            None => r,
        })
    })
}

fn build_settings_row(env: WidgetEnv) -> HostNode {
    HostNode::new("settingsRow", move |args| {
        let t = env.resolved(args);
        let title = args.string("title").unwrap_or("").to_owned();
        let description = args.string("description").unwrap_or("").to_owned();
        let children = std::mem::take(&mut args.children);
        let trailing = row().gap(8.0).center_y().children(children);

        if matches!(t.kind, PreviewTheme::Fluent) {
            let built = hobel_fluent::SettingsRow::plain(&title, &description)
                .content(&t.fluent, trailing);
            return Ok(match args.string("key") {
                Some(k) => built.key(k),
                None => built,
            });
        }

        let mut left = col()
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .child(text(title).font(t.kit.ty.body_medium).color(t.text));
        if !description.is_empty() {
            left = left.child(
                text(description)
                    .font(t.kit.ty.small_medium)
                    .color(t.text_secondary)
                    .wrap(),
            );
        }
        let r = row()
            .w_full()
            .px(12.0)
            .py(10.0)
            .gap(16.0)
            .center_y()
            .radius(6.0)
            .fill(t.surface)
            .border(1.0, t.border)
            .child(left)
            .child(trailing);
        Ok(match args.string("key") {
            Some(k) => r.key(k),
            None => r,
        })
    })
}

fn build_table<S: 'static>(env: WidgetEnv) -> HostNode {
    HostNode::new("table", move |args| {
        let t = env.resolved(args);
        let cols = parse_options(args.data("columns"));
        let rows_data = match args.data("rows") {
            Some(Data::List(r)) => r,
            _ => Vec::new(),
        };
        let key = args.string("key").unwrap_or("table").to_owned();
        let on_row = args.press_later("onRowPress");

        let mut table = col()
            .key(key.clone())
            .w_full()
            .radius(6.0)
            .fill(t.surface)
            .border(1.0, t.border)
            .clip_rounded(6.0)
            .role("table");

        let mut header = row()
            .key(format!("{key}-head"))
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .fill(t.card)
            .border_sides([0.0, 0.0, 1.0, 0.0], t.border)
            .role("row");
        for c in &cols {
            header = header.child(
                text(c.label.clone())
                    .font(t.kit.ty.small_medium)
                    .color(t.text_secondary)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            );
        }
        table = table.child(header);

        for (idx, row_item) in rows_data.into_iter().enumerate() {
            let mut r = row()
                .key(format!("{key}-r-{idx}"))
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .hover_fill(t.kit.c.hover)
                .role("row");
            if idx > 0 {
                r = r.border_sides([1.0, 0.0, 0.0, 0.0], t.border.alpha(0.5));
            }
            if let Some(cb) = on_row.clone() {
                r = r.focusable(true).on_press_tx(move |s: &mut S, tx: &mut Tx| {
                    cb.run(s, tx, vec![("index", Data::Integer(idx as i64))]);
                });
            }
            for (ci, col_spec) in cols.iter().enumerate() {
                let cell_str = match &row_item {
                    Data::List(cells) => cells.get(ci).map(data_cell_text).unwrap_or_default(),
                    Data::Map(_) => data_cell_text(row_item.get(&col_spec.value)),
                    _ => String::new(),
                };
                r = r.child(
                    text(cell_str)
                        .font(t.kit.ty.body)
                        .color(t.text)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                );
            }
            table = table.child(r);
        }
        Ok(table)
    })
}

fn data_cell_text(d: &Data) -> String {
    match d {
        Data::Nil => String::new(),
        Data::Bool(b) => b.to_string(),
        Data::Integer(i) => i.to_string(),
        Data::Number(n) => format!("{n}"),
        Data::String(s) => s.clone(),
        _ => String::new(),
    }
}

fn build_dialog<S: 'static>(env: WidgetEnv) -> HostNode {
    HostNode::new("dialog", move |args| {
        let t = env.resolved(args);
        if !args.flag("open") {
            return Ok(hobel::el());
        }
        let title = args.string("title").unwrap_or("Dialog").to_owned();
        let key = args.string("key").unwrap_or("dialog").to_owned();
        let on_close = args.press_later("onClose");
        let children = std::mem::take(&mut args.children);

        let mut header = row()
            .w_full()
            .center_y()
            .child(text(title).font(t.kit.ty.body_medium).color(t.text).grow(1.0));
        if let Some(cb) = on_close {
            header = header.child(
                Button::new("Close")
                    .variant(ButtonVariant::Ghost)
                    .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                        cb.run(s, tx, Vec::new());
                    })
                    .build(&t.kit),
            );
        }

        let card = col()
            .key(key)
            .w_full()
            .max_w(480.0)
            .padding(16.0)
            .gap(12.0)
            .radius(10.0)
            .fill(t.card)
            .border(1.0, t.border)
            .role("dialog")
            .child(header)
            .children(children);
        Ok(card)
    })
}

fn build_keybind(env: WidgetEnv) -> HostNode {
    HostNode::new("keybind", move |args| {
        let t = env.resolved(args);
        let keys = text_or_prop(args, "keys");
        let parts: Vec<&str> = keys
            .split('+')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        Ok(Keybind::new(&parts).build(&t.kit))
    })
}
