//! Host-owned stateful inputs and theme-adaptive form controls.

use hobel::{El, Tx, col, row, text};
use hobel_fluent::{Switch as FluentSwitch, TextArea as FluentTextArea, TextBox as FluentTextBox};
use hobel_kit::{Checkbox, RadioItem, SegmentedControl, Slider, Switch, TextArea, TextInput};
use hobel_script::{Data, HostNode, ScriptOptions};

use crate::store::HasWidgetStore;
use crate::theme::PreviewTheme;

use super::{WidgetEnv, parse_options, require_key};

pub(crate) fn register<S: HasWidgetStore>(
    opts: ScriptOptions,
    env: &WidgetEnv,
) -> ScriptOptions {
    opts.node(build_text_input::<S>(env.clone()))
        .node(build_text_area::<S>(env.clone()))
        .node(build_search_box::<S>(env.clone()))
        .node(build_checkbox::<S>(env.clone()))
        .node(build_switch::<S>(env.clone()))
        .node(build_radio_group::<S>(env.clone()))
        .node(build_select::<S>(env.clone()))
        .node(build_segmented::<S>(env.clone()))
        .node(build_slider::<S>(env.clone()))
        .node(build_rating::<S>(env.clone()))
}

fn build_text_input<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("textInput", move |args| {
        let key = require_key(args, "textInput")?;
        let t = env.resolved(args);
        let initial = args
            .string("defaultValue")
            .or_else(|| args.string("value"));
        let edit = env.store.text_edit_for_view(&key, initial);
        let placeholder = args.string("placeholder").unwrap_or("").to_owned();
        let label = args.string("label").map(str::to_owned);
        let hint = args.string("hint").map(str::to_owned);
        let error = args.string("error").map(str::to_owned);
        let disabled = args.flag("disabled");
        let secure = args.flag("secure");
        let on_change = args.press_later("onChange");
        let on_submit = args.press_later("onSubmit");

        let key_edit = key.clone();
        let key_change = key.clone();
        let key_submit = key.clone();

        let mut input = TextInput::new(&edit)
            .placeholder(placeholder)
            .disabled(disabled)
            .invalid(error.is_some())
            .on_edit(move |s: &mut S| s.widget_store_mut().edit_mut(&key_edit))
            .on_change(move |s: &mut S, tx: &mut Tx| {
                let value = s.widget_store_mut().publish_edit(&key_change);
                if let Some(cb) = &on_change {
                    cb.run(s, tx, vec![("value", Data::String(value))]);
                }
            });

        if let Some(on_submit) = on_submit {
            input = input.on_submit(move |s: &mut S, tx: &mut Tx| {
                let value = s.widget_store_mut().publish_edit(&key_submit);
                on_submit.run(s, tx, vec![("value", Data::String(value))]);
            });
        }
        if secure {
            input = input.secure();
        }
        let a11y_name = label
            .clone()
            .unwrap_or_else(|| key.clone());
        input = input.label(a11y_name);

        let control = if matches!(t.kind, PreviewTheme::Fluent) {
            FluentTextBox::build(input, &t.fluent, &t.kit, None)
        } else {
            input.build(&t.kit)
        };

        Ok(wrap_field(&key, label.as_deref(), hint.as_deref(), error.as_deref(), control.w_full(), &t))
    })
}

fn build_text_area<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("textArea", move |args| {
        let key = require_key(args, "textArea")?;
        let t = env.resolved(args);
        let initial = args
            .string("defaultValue")
            .or_else(|| args.string("value"));
        let edit = env.store.text_edit_for_view(&key, initial);
        let placeholder = args.string("placeholder").unwrap_or("").to_owned();
        let label = args.string("label").map(str::to_owned);
        let hint = args.string("hint").map(str::to_owned);
        let error = args.string("error").map(str::to_owned);
        let disabled = args.flag("disabled");
        let rows = args
            .number("rows")
            .map(|n| (n.round() as usize).clamp(2, 24))
            .unwrap_or(4);
        let on_change = args.press_later("onChange");

        let key_edit = key.clone();
        let key_change = key.clone();

        let mut area = TextArea::new(&edit)
            .placeholder(placeholder)
            .rows(rows)
            .enter_inserts_newline()
            .disabled(disabled)
            .invalid(error.is_some())
            .on_edit(move |s: &mut S| s.widget_store_mut().edit_mut(&key_edit))
            .on_change(move |s: &mut S, tx: &mut Tx| {
                let value = s.widget_store_mut().publish_edit(&key_change);
                if let Some(cb) = &on_change {
                    cb.run(s, tx, vec![("value", Data::String(value))]);
                }
            });

        let a11y_name = label
            .clone()
            .unwrap_or_else(|| key.clone());
        area = area.label(a11y_name);

        let control = if matches!(t.kind, PreviewTheme::Fluent) {
            FluentTextArea::build(area, &t.fluent, &t.kit, None)
        } else {
            area.build(&t.kit)
        };

        Ok(wrap_field(&key, label.as_deref(), hint.as_deref(), error.as_deref(), control.w_full(), &t))
    })
}

fn build_search_box<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("searchBox", move |args| {
        let key = require_key(args, "searchBox")?;
        let t = env.resolved(args);
        let initial = args
            .string("defaultValue")
            .or_else(|| args.string("value"));
        let edit = env.store.text_edit_for_view(&key, initial);
        let placeholder = args.string("placeholder").unwrap_or("Search...").to_owned();
        let disabled = args.flag("disabled");
        let on_change = args.press_later("onChange");
        let on_submit = args.press_later("onSubmit");

        let key_edit = key.clone();
        let key_change = key.clone();
        let key_submit = key.clone();

        let mut raw = TextInput::new(&edit)
            .placeholder(placeholder)
            .disabled(disabled)
            .on_edit(move |s: &mut S| s.widget_store_mut().edit_mut(&key_edit))
            .on_change(move |s: &mut S, tx: &mut Tx| {
                let value = s.widget_store_mut().publish_edit(&key_change);
                if let Some(cb) = &on_change {
                    cb.run(s, tx, vec![("value", Data::String(value))]);
                }
            });
        if let Some(on_submit) = on_submit {
            raw = raw.on_submit(move |s: &mut S, tx: &mut Tx| {
                let value = s.widget_store_mut().publish_edit(&key_submit);
                on_submit.run(s, tx, vec![("value", Data::String(value))]);
            });
        }
        if matches!(t.kind, PreviewTheme::Fluent) {
            Ok(FluentTextBox::search(raw.build(&t.kit), &t.fluent).key(key))
        } else {
            Ok(row()
                .key(key)
                .w_full()
                .gap(6.0)
                .center_y()
                .child(hobel::icon(&hobel_icons::SEARCH, 14.0).color(t.text_secondary).a11y_hidden())
                .child(raw.build(&t.kit).grow(1.0).min_w(0.0)))
        }
    })
}

fn build_checkbox<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("checkbox", move |args| {
        let t = env.resolved(args);
        let checked = args.flag("checked");
        let disabled = args.flag("disabled");
        let mut cb = Checkbox::new(checked).disabled(disabled);
        if let Some(label) = args.string("label").or_else(|| args.content()) {
            cb = cb.label(label);
        }
        if let Some(desc) = args.string("description") {
            cb = cb.description(desc);
        }
        if let Some(on_change) = args.press_later("onChange").or_else(|| args.press_later("onToggle")) {
            let next = !checked;
            cb = cb.on_toggle_tx(move |s: &mut S, tx: &mut Tx| {
                on_change.run(s, tx, vec![("checked", Data::Bool(next))]);
            });
        }
        let built = cb.build(&t.kit);
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}

fn build_switch<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("switch", move |args| {
        let t = env.resolved(args);
        let checked = args.flag("checked");
        let disabled = args.flag("disabled");
        let label = args.string("label").or_else(|| args.content()).map(str::to_owned);
        let desc = args.string("description").map(str::to_owned);
        let key = args.string("key").unwrap_or("switch").to_owned();
        let on_change = args.press_later("onChange").or_else(|| args.press_later("onToggle"));

        if matches!(t.kind, PreviewTheme::Fluent) {
            let sw = FluentSwitch::new(key.clone(), label.clone().unwrap_or_else(|| "Toggle".into()), checked)
                .disabled(disabled)
                .build(&t.fluent, move |s: &mut S, next: bool, tx: &mut Tx| {
                    if let Some(cb) = &on_change {
                        cb.run(s, tx, vec![("checked", Data::Bool(next))]);
                    }
                });
            let mut r = row().key(format!("{key}-wrap")).gap(10.0).center_y().child(sw);
            if let Some(l) = label {
                let mut col_l = col().gap(2.0).child(text(l).font(t.fluent.body_style()).color(t.text));
                if let Some(d) = desc {
                    col_l = col_l.child(text(d).font(hobel_fluent::FluentTheme::CAPTION).color(t.text_secondary));
                }
                r = r.child(col_l);
            }
            return Ok(r);
        }

        let mut sw = Switch::new(checked).disabled(disabled);
        if let Some(l) = label {
            sw = sw.label(l);
        }
        if let Some(d) = desc {
            sw = sw.description(d);
        }
        if let Some(cb) = on_change {
            let next = !checked;
            sw = sw.on_toggle_tx(move |s: &mut S, tx: &mut Tx| {
                cb.run(s, tx, vec![("checked", Data::Bool(next))]);
            });
        }
        Ok(sw.build(&t.kit).key(key))
    })
}

fn build_radio_group<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("radioGroup", move |args| {
        let t = env.resolved(args);
        let options = parse_options(args.data("options"));
        let selected = args.string("value").unwrap_or("").to_owned();
        let disabled = args.flag("disabled");
        let label = args.string("label").map(str::to_owned);
        let key_prefix = args.string("key").unwrap_or("radio").to_owned();
        let on_change = args.press_later("onChange");

        let mut list = col().key(key_prefix.clone()).w_full().gap(8.0).role("radiogroup");
        if let Some(l) = label {
            list = list
                .label(l.clone())
                .child(text(l).font(t.kit.ty.body_medium).color(t.text));
        }

        for (i, opt) in options.into_iter().enumerate() {
            let is_checked = opt.value == selected;
            let val = opt.value.clone();
            let mut item = RadioItem::new(opt.label, is_checked).disabled(disabled);
            if let Some(desc) = opt.description {
                item = item.description(desc);
            }
            if let Some(cb) = on_change.clone() {
                item = item.on_select_tx(move |s: &mut S, tx: &mut Tx| {
                    cb.run(s, tx, vec![("value", Data::String(val.clone()))]);
                });
            }
            list = list.child(item.build(&t.kit).key(format!("{key_prefix}-{i}")));
        }
        Ok(list)
    })
}

fn build_select<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("select", move |args| {
        let key = require_key(args, "select")?;
        let t = env.resolved(args);
        let options = parse_options(args.data("options"));
        let selected = args.string("value").unwrap_or("").to_owned();
        let placeholder = args.string("placeholder").unwrap_or("Select...").to_owned();
        let label = args.string("label").map(str::to_owned);
        let disabled = args.flag("disabled");
        let on_change = args.press_later("onChange");
        let open = !disabled && env.store.is_open(&key, false);

        let display = options
            .iter()
            .find(|o| o.value == selected)
            .map(|o| o.label.clone())
            .unwrap_or(placeholder);
        let has_value = options.iter().any(|o| o.value == selected);

        let key_toggle = key.clone();
        let trigger = row()
            .key(format!("{key}-trigger"))
            .w_full()
            .h(34.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(t.surface)
            .border(1.0, if open { t.accent } else { t.border })
            .role("combobox")
            .focusable(!disabled)
            .disabled(disabled)
            .expanded(open)
            .on_press_tx(move |s: &mut S, _tx: &mut Tx| {
                s.widget_store_mut().toggle_open(&key_toggle, false);
            })
            .child(
                text(display)
                    .font(t.kit.ty.body)
                    .color(if has_value { t.text } else { t.text_secondary })
                    .truncate()
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                text(if open { "▲" } else { "▼" })
                    .font(t.kit.ty.small_medium)
                    .color(t.text_secondary),
            );

        let mut root = col().key(key.clone()).w_full().gap(4.0);
        if let Some(l) = label {
            root = root.child(text(l).font(t.kit.ty.small_medium).color(t.text_secondary));
        }
        root = root.child(trigger);

        if open {
            let mut menu = col()
                .key(format!("{key}-menu"))
                .w_full()
                .padding(4.0)
                .gap(2.0)
                .radius(6.0)
                .fill(t.card)
                .border(1.0, t.border)
                .role("listbox");
            for (i, opt) in options.into_iter().enumerate() {
                let is_sel = opt.value == selected;
                let val = opt.value.clone();
                let key_close = key.clone();
                let cb = on_change.clone();
                let item = row()
                    .key(format!("{key}-opt-{i}"))
                    .w_full()
                    .h(30.0)
                    .px(8.0)
                    .center_y()
                    .radius(4.0)
                    .fill(if is_sel { t.accent.alpha(0.18) } else { hobel::Color::TRANSPARENT })
                    .hover_fill(t.kit.c.hover)
                    .role("option")
                    .focusable(true)
                    .focus_selected(is_sel)
                    .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                        s.widget_store_mut().set_open(&key_close, false);
                        if let Some(cb) = &cb {
                            cb.run(s, tx, vec![("value", Data::String(val.clone()))]);
                        }
                    })
                    .child(
                        text(opt.label)
                            .font(t.kit.ty.body)
                            .color(if is_sel { t.accent } else { t.text })
                            .truncate(),
                    );
                menu = menu.child(item);
            }
            root = root.child(menu);
        }
        Ok(root)
    })
}

fn build_segmented<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("segmented", move |args| {
        let t = env.resolved(args);
        let options = parse_options(args.data("options"));
        let selected = args.string("value").unwrap_or("").to_owned();
        let disabled = args.flag("disabled");
        let on_change = args.press_later("onChange");
        let key = args.string("key").unwrap_or("segmented").to_owned();

        let active_idx = options
            .iter()
            .position(|o| o.value == selected)
            .unwrap_or(0);
        let labels: Vec<String> = options.iter().map(|o| o.label.clone()).collect();
        let values: Vec<String> = options.into_iter().map(|o| o.value).collect();

        let mut seg = SegmentedControl::new(&labels, Some(active_idx));
        if disabled {
            for i in 0..labels.len() {
                seg = seg.segment_state(i, hobel_kit::State::Disabled);
            }
        }
        if let Some(cb) = on_change {
            seg = seg.on_pick(move |s: &mut S, idx: usize, tx: &mut Tx| {
                if let Some(val) = values.get(idx) {
                    cb.run(s, tx, vec![("value", Data::String(val.clone()))]);
                }
            });
        }
        Ok(seg.build(&t.kit).key(key))
    })
}

fn build_slider<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("slider", move |args| {
        let key = require_key(args, "slider")?;
        let t = env.resolved(args);
        let min = args.number("min").unwrap_or(0.0) as f32;
        let max = args.number("max").unwrap_or(100.0) as f32;
        let step = args.number("step").unwrap_or(1.0) as f32;
        let prop_val = args.number("value").map(|v| v as f32);
        let val = prop_val.unwrap_or_else(|| env.store.slider_value(&key, min));
        let disabled = args.flag("disabled");
        let label = args.string("label").map(str::to_owned);
        let on_change = args.press_later("onChange");

        let key_store = key.clone();
        let mut slider = Slider::new(key.clone(), val)
            .range(min..=max)
            .step(step)
            .disabled(disabled)
            .on_change_tx(move |s: &mut S, next: f32, _done: bool, tx: &mut Tx| {
                s.widget_store_mut().set_slider(&key_store, next);
                if let Some(cb) = &on_change {
                    cb.run(s, tx, vec![("value", Data::Number(f64::from(next)))]);
                }
            });
        if let Some(l) = &label {
            slider = slider.label(l.clone()).hide_label();
        }

        let built = slider.build(&t.kit);
        let Some(l) = label else {
            return Ok(built);
        };
        Ok(col()
            .key(format!("{key}-wrap"))
            .w_full()
            .gap(4.0)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .child(text(l).font(t.kit.ty.small_medium).color(t.text_secondary))
                    .child(hobel::spacer())
                    .child(
                        text(format!("{val:.0}"))
                            .font(t.kit.ty.small_medium)
                            .color(t.text),
                    ),
            )
            .child(built))
    })
}

fn build_rating<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("rating", move |args| {
        let key = require_key(args, "rating")?;
        let t = env.resolved(args);
        let max = args
            .number("max")
            .map(|n| (n.round() as u32).clamp(1, 10))
            .unwrap_or(5);
        let value = args
            .number("value")
            .map(|v| v as f32)
            .unwrap_or_else(|| env.store.rating_value(&key, 0.0));
        let on_change = args.press_later("onChange");

        let mut r = row().key(key.clone()).gap(4.0).center_y().role("radiogroup");
        for star in 1..=max {
            let filled = (star as f32) <= value;
            let key_store = key.clone();
            let cb = on_change.clone();
            let star_btn = row()
                .key(format!("{key}-star-{star}"))
                .size(28.0, 28.0)
                .center()
                .radius(6.0)
                .hover_fill(t.kit.c.hover)
                .role("radio")
                .label(format!("{star} of {max}"))
                .focusable(true)
                .on_press_tx(move |s: &mut S, tx: &mut Tx| {
                    let score = star as f32;
                    s.widget_store_mut().set_rating(&key_store, score);
                    if let Some(cb) = &cb {
                        cb.run(s, tx, vec![("value", Data::Number(f64::from(score)))]);
                    }
                })
                .child(
                    text(if filled { "★" } else { "☆" })
                        .font(hobel::TextStyle::new(18.0, 600.0))
                        .color(if filled { t.warning } else { t.text_secondary }),
                );
            r = r.child(star_btn);
        }
        Ok(r)
    })
}

fn wrap_field(
    key: &str,
    label: Option<&str>,
    hint: Option<&str>,
    error: Option<&str>,
    control: El,
    t: &crate::theme::ResolvedTheme,
) -> El {
    let mut wrap = col().key(format!("{key}-field")).w_full().gap(4.0);
    if let Some(l) = label {
        wrap = wrap.child(text(l).font(t.kit.ty.small_medium).color(t.text));
    }
    wrap = wrap.child(control.w_full());
    if let Some(err) = error {
        wrap = wrap.child(text(err).font(t.kit.ty.small_medium).color(t.danger));
    } else if let Some(h) = hint {
        wrap = wrap.child(text(h).font(t.kit.ty.small_medium).color(t.text_secondary));
    }
    wrap
}

#[allow(dead_code)]
fn _keep_el_import(_: El) {}
