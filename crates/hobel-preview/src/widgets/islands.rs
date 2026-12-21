//! Explicit JetBrains Islands widgets (`islandsHeader`, `islandsCard`, `islandsListRow`,
//! `islandsPermissionDock`, `islandsStatusBar`) available regardless of active theme.

use hobel::{Tx, col, text};
use hobel_islands::{IslandHeader, PermissionDock, StatusBar};
use hobel_script::{Data, HostNode, ScriptOptions};

use crate::store::HasWidgetStore;

use super::{WidgetEnv, text_or_prop};

pub(crate) fn register<S: HasWidgetStore>(
    opts: ScriptOptions,
    env: &WidgetEnv,
) -> ScriptOptions {
    opts.node(build_header::<S>(env.clone()))
        .node(build_card(env.clone()))
        .node(build_list_row::<S>(env.clone()))
        .node(build_permission_dock::<S>(env.clone()))
        .node(build_status_bar(env.clone()))
}

fn build_header<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("islandsHeader", move |args| {
        let t = env.resolved(args);
        let title = text_or_prop(args, "title");
        let key = args.string("key").unwrap_or("island").to_owned();
        let maximised = args.flag("maximised");
        let on_toggle = args.press_later("onToggle");
        let on_hide = args.press_later("onHide");
        let header = IslandHeader {
            title,
            badge: None,
            maximised,
        };
        Ok(header.build(
            t.islands,
            &key,
            move |s: &mut S, tx: &mut Tx| {
                if let Some(cb) = &on_toggle {
                    cb.run(s, tx, Vec::new());
                }
            },
            move |s: &mut S, tx: &mut Tx| {
                if let Some(cb) = &on_hide {
                    cb.run(s, tx, Vec::new());
                }
            },
        ))
    })
}

fn build_card(env: WidgetEnv) -> HostNode {
    HostNode::new("islandsCard", move |args| {
        let t = env.resolved(args);
        let accent = args.color("accent").unwrap_or(t.islands.tokens().accent);
        let children = std::mem::take(&mut args.children);
        let built = t
            .islands
            .accent_card(accent, col().w_full().gap(6.0).children(children))
            .w_full();
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}

fn build_list_row<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("islandsListRow", move |args| {
        let t = env.resolved(args);
        let label = text_or_prop(args, "label");
        let selected = args.flag("selected");
        let on_press = args.press_later("onPress");
        let mut r = t.islands.list_row(label, None, selected);
        if let Some(cb) = on_press {
            r = r.on_press_tx(move |s: &mut S, tx: &mut Tx| {
                cb.run(s, tx, Vec::new());
            });
        }
        Ok(match args.string("key") {
            Some(k) => r.key(k),
            None => r,
        })
    })
}

fn build_permission_dock<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("islandsPermissionDock", move |args| {
        let t = env.resolved(args);
        let command = args.string("command").unwrap_or("").to_owned();
        let reason = args.string("reason").unwrap_or("").to_owned();
        let pane_h = args.number("paneHeight").unwrap_or(600.0) as f32;
        let on_action = args.press_later("onAction");
        let mut dock = PermissionDock::new(command, reason);
        if let Some(Data::List(actions)) = args.data("actions") {
            for item in actions {
                let label = item
                    .get("label")
                    .as_str()
                    .or_else(|| item.as_str())
                    .unwrap_or("Allow")
                    .to_owned();
                let shortcut = item.get("shortcut").as_str().unwrap_or("").to_owned();
                let lbl_cb = label.clone();
                let cb = on_action.clone();
                dock = dock.action(label, shortcut, move |s: &mut S, tx: &mut Tx| {
                    if let Some(cb) = &cb {
                        cb.run(s, tx, vec![("label", Data::String(lbl_cb.clone()))]);
                    }
                });
            }
        }
        let built = dock.build(t.islands, pane_h);
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}

fn build_status_bar(env: WidgetEnv) -> HostNode {
    HostNode::new("islandsStatusBar", move |args| {
        let t = env.resolved(args);
        let left = args.string("left").unwrap_or("").to_owned();
        let right = args.string("right").unwrap_or("").to_owned();
        let mut bar = StatusBar::default();
        if !left.is_empty() {
            bar.leading.push(
                text(left)
                    .font(t.kit.ty.small_medium)
                    .color(t.islands.tokens().text_secondary),
            );
        }
        if !right.is_empty() {
            bar.trailing.push(
                text(right)
                    .font(t.kit.ty.small_medium)
                    .color(t.islands.tokens().text_secondary),
            );
        }
        let built = bar.build(t.islands);
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}
