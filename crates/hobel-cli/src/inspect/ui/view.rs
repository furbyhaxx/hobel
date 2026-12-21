use super::{Command, Flash, State, Timeline, Value};
use hobel::{Color, Cx, El, GrowthSpec, Phase, TextStyle, col, el, row, spacer, text};

fn ink(hex: &str) -> Color {
    hobel::color::hex(hex).unwrap()
}
const FG: &str = "#e1eaf5";
const DIM: &str = "#9eaec2";
const CYAN: &str = "#67dcd3";
const PANEL: &str = "#18212e";
const BASE: &str = "#101722";

fn label(s: impl Into<String>, color: &str) -> El {
    text(s).font(TextStyle::new(13., 500.)).color(ink(color))
}
fn button(title: &str, active: bool, press: impl Fn(&mut State) + 'static) -> El {
    row()
        .h(30.)
        .px(10.)
        .center()
        .radius(6.)
        .fill(ink(if active { "#255052" } else { "#263449" }))
        .hover_fill(ink("#354961"))
        .label(title)
        .focusable(true)
        .child(label(title, if active { CYAN } else { FG }))
        .on_press(press)
}
fn slider(s: &State) -> El {
    let x = 108. * (s.scale as f32 - 1.) / 9.;
    el().key("motion")
        .size(124., 30.)
        .role("slider")
        .label("Motion scale")
        .child(
            el().absolute(8., 13.)
                .size(108., 4.)
                .radius(2.)
                .fill(ink("#39475c")),
        )
        .child(
            el().absolute(8., 13.)
                .size(x, 4.)
                .radius(2.)
                .fill(ink(CYAN)),
        )
        .child(el().absolute(x, 7.).size(16., 16.).radius(8.).fill(ink(FG)))
        .on_drag(|s: &mut State, d, _| {
            if !d.cancelled() {
                s.scale = 1 + ((d.x - 8.) / 12.).round().clamp(0., 9.) as u8;
                if matches!(d.phase, Phase::Up) {
                    s.request(Command::Scale(s.scale))
                }
            }
        })
}
pub(super) fn workspace(s: &State, cx: &mut Cx<State>) -> El {
    let (w, h) = cx.window_size();
    let (w, h) = (w.max(1040.), h.max(610.));
    let body = h - 249.;
    let left = (w * 0.21).clamp(218., 360.);
    let right = 385.;
    let top = row()
        .h(58.)
        .px(16.)
        .items_center()
        .gap(10.)
        .fill(ink(PANEL))
        .child(
            text("Inspector")
                .font(TextStyle::new(18., 650.))
                .color(ink(FG)),
        )
        .child(button("Capture", true, |s| s.request(Command::Capture)))
        .child(label(&s.message, CYAN).truncate().grow(1.).min_w(0.))
        .child(label("Flash", DIM))
        .child(button("Layout", s.flash.layout, |s| {
            s.request(Command::Flash(Flash {
                layout: !s.flash.layout,
                ..s.flash
            }))
        }))
        .child(button("Repaint", s.flash.repaint, |s| {
            s.request(Command::Flash(Flash {
                repaint: !s.flash.repaint,
                ..s.flash
            }))
        }))
        .child(label(format!("Motion   {:.1}×", s.scale as f32 / 10.), FG))
        .child(slider(s));
    let panes = row()
        .h(body)
        .gap(1.)
        .child(tree(s).w(left))
        .child(preview(s, w - left - right - 2., body))
        .child(properties(s).w(right));
    col().w_full().h_full().scroll_xy().fill(ink(BASE)).child(
        col()
            .size(w, h)
            .gap(1.)
            .child(top)
            .child(panes)
            .child(timeline(s, w)),
    )
}
fn tree(s: &State) -> El {
    col()
        .fill(ink(PANEL))
        .child(label(format!("ELEMENTS    {}", s.rows().len()), DIM).padding(15.))
        .child(
            col()
                .key("tree")
                .scroll(Default::default())
                .grow(1.)
                .min_h(0.)
                .child(
                    col()
                        .key("nodes")
                        .growth(GrowthSpec::default())
                        .virtual_rows(
                            s.rows().len(),
                            30.,
                            |_: &State, i| format!("element-{i}").into(),
                            |s: &State, i| {
                                let v = &s.rows()[i];
                                let mut p = v;
                                let mut depth = 0;
                                while let Some(parent) = p["parent"]
                                    .as_u64()
                                    .and_then(|idx| s.rows().get(idx as usize))
                                {
                                    depth += 1;
                                    if depth == 10 {
                                        break;
                                    }
                                    p = parent;
                                }
                                let path = v["path"].as_str().unwrap_or_default().to_owned();
                                let name = ["key", "label", "text", "role"]
                                    .iter()
                                    .find_map(|k| v[*k].as_str())
                                    .unwrap_or("group");
                                let selected = i == s.selected;
                                row()
                                    .h(30.)
                                    .items_center()
                                    .pl(12. + depth as f32 * 10.)
                                    .pr(8.)
                                    .gap(6.)
                                    .fill(if selected {
                                        ink("#255052")
                                    } else {
                                        Color::TRANSPARENT
                                    })
                                    .hover_fill(ink("#304357"))
                                    .child(label(
                                        if v["children"][0].is_null() {
                                            "·"
                                        } else {
                                            "▾"
                                        },
                                        DIM,
                                    ))
                                    .child(
                                        label(name, if selected { CYAN } else { FG })
                                            .truncate()
                                            .shrink(),
                                    )
                                    .on_press(move |s: &mut State| {
                                        s.request(Command::Select(path.clone()))
                                    })
                            },
                        ),
                ),
        )
}
fn preview(s: &State, width: f32, height: f32) -> El {
    let pane = col().size(width, height).center().gap(14.);
    let Some(c) = &s.capture else {
        return pane.child(label("Waiting for capture", DIM));
    };
    let (pw, ph) = c.pixels.size();
    let (w, h) = (pw as f32 / c.scale, ph as f32 / c.scale);
    let ratio = ((width - 36.) / w).min((height - 72.) / h);
    let mut picture = el()
        .key("capture")
        .size(w * ratio, h * ratio)
        .pixels(&c.pixels)
        .clip_rounded(0.)
        .on_press_tx(move |s: &mut State, tx| {
            if let Some(p) = tx.press_point() {
                s.request(Command::Pick(w * p.x / p.w, h * p.y / p.h))
            }
        });
    if let Some(v) = s.rows().get(s.selected) {
        let [x, y, rw, rh] =
            [0, 1, 2, 3].map(|i| v["rect"][i].as_f64().unwrap_or_default() as f32 * ratio);
        picture = picture.child(
            el().absolute(x, y)
                .size(rw, rh)
                .border(2., ink(CYAN))
                .fill(ink("#67dcd31a")),
        );
    }
    pane.child(picture).child(label(
        format!("{pw} × {ph} px     /     Click to pick"),
        DIM,
    ))
}

const TABS: [(&str, &[&str]); 5] = [
    ("Box model", &["rect", "visible", "clips", "box"]),
    (
        "Style",
        &[
            "fill",
            "color",
            "borderColor",
            "radius",
            "opacity",
            "scale",
            "blur",
            "textStyle",
            "shadows",
        ],
    ),
    (
        "Accessibility",
        &[
            "accessibility",
            "role",
            "label",
            "text",
            "description",
            "focusable",
            "focused",
            "inert",
            "expanded",
            "selected",
            "itemSelected",
            "level",
        ],
    ),
    (
        "Paint / reuse",
        &[
            "paint",
            "layerOpacity",
            "materialFallback",
            "moving",
            "exiting",
        ],
    ),
    ("Active springs", &["activeSprings", "loopPhase", "target"]),
];

fn properties(s: &State) -> El {
    let mut panel = col().fill(ink(PANEL)).padding(14.).gap(12.);
    let Some(v) = s.rows().get(s.selected) else {
        return panel;
    };
    let path = v["path"].as_str().unwrap_or_default();
    panel = panel.child(label(path, FG).wrap_anywhere().max_lines(2));
    if let Some(source) = v["source"].as_str() {
        panel = panel.child(label(source, CYAN).wrap_anywhere().max_lines(3));
    }
    let mut tabs = row().gap(5.).flex_wrap();
    for (i, (name, _)) in TABS.iter().enumerate() {
        tabs = tabs.child(button(name, s.tab == i, move |s| s.tab = i));
    }
    let mut content = col()
        .gap(10.)
        .scroll(Default::default())
        .grow(1.)
        .min_h(0.)
        .key(format!("properties-{}", s.tab));
    for key in TABS[s.tab].1 {
        if *key == "role" && !v["accessibility"].is_null() {
            break;
        }
        let value = &v[*key];
        if value.is_null() && *key != "activeSprings" {
            continue;
        }
        if let Some(map) = value.as_object() {
            for (field, val) in map {
                content = content.child(field_row(field, val))
            }
        } else {
            content = content.child(field_row(key, value))
        }
    }
    if s.tab == 1 {
        let mut colors = row().gap(8.);
        for color in [
            hobel::tok::accent(0, true),
            ink("#ffb451"),
            ink("#40cba5"),
            ink("#a995ff"),
            ink("#ff6682"),
            ink(FG),
            ink(BASE),
        ] {
            let target = path.to_owned();
            colors = colors.child(
                el().size(30., 30.)
                    .radius(6.)
                    .fill(color)
                    .border(1., ink("#64758d"))
                    .label(color.hex())
                    .on_press(move |s: &mut State| {
                        s.request(Command::Fill(Some((target.clone(), color.hex()))))
                    }),
            );
        }
        content = content
            .child(label("Preview fill in target", DIM))
            .child(colors);
        let target = path.to_owned();
        let input = hobel::text_input(&s.custom_fill, TextStyle::new(14., 400.))
            .key("fill-hex")
            .role("textbox")
            .label("Hex fill")
            .single_line()
            .size(140., 32.)
            .px(8.)
            .center_y()
            .fill(ink(BASE))
            .color(ink(FG))
            .radius(5.)
            .on_edit(|s: &mut State| &mut s.custom_fill);
        content = content.child(row().items_center().gap(8.).child(input).child(button(
            "Apply hex",
            false,
            move |s| {
                let raw = s.custom_fill.text.trim();
                if raw.is_ascii()
                    && let Some(color) = hobel::color::hex(raw)
                {
                    s.request(Command::Fill(Some((target.clone(), color.hex()))));
                } else {
                    s.message = "Use #rgb, #rrggbb or #rrggbbaa".into();
                }
            },
        )));
    }
    if let Some((target, fill)) = &s.edit {
        let diff = format!("// {target:?}\n+ .fill(hobel::color::hex(\"{fill}\").unwrap())");
        content = content
            .child(label(format!("Preview   {target}   {fill}"), CYAN).wrap_anywhere())
            .child(
                row()
                    .gap(8.)
                    .child(button("Reset", false, |s| s.request(Command::Fill(None))))
                    .child(
                        row()
                            .h(30.)
                            .px(10.)
                            .center()
                            .radius(6.)
                            .fill(ink("#263449"))
                            .child(label("Copy diff", FG))
                            .on_press_tx(move |_: &mut State, tx| tx.copy(diff.clone())),
                    ),
            );
    }
    panel.child(tabs).child(content)
}
fn field_row(key: &str, v: &Value) -> El {
    let value = match v {
        Value::Null => "None".into(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    };
    row().gap(8.).child(label(key, DIM).w(120.)).child(
        label(value, FG)
            .wrap_anywhere()
            .grow(1.)
            .min_w(0.)
            .max_lines(5),
    )
}

fn timeline(s: &State, width: f32) -> El {
    let recording = matches!(s.timeline, Timeline::Recording);
    let mut pane = col().h(189.).fill(ink(PANEL)).padding(14.).gap(10.).child(
        row()
            .items_center()
            .gap(10.)
            .child(button(
                if recording { "Stop" } else { "Record" },
                recording,
                move |s| s.request(Command::Record(!recording)),
            ))
            .child(label("FRAME TIMELINE", DIM))
            .child(spacer())
            .child(label("Update", CYAN))
            .child(label("Render + submit", "#8daeff"))
            .child(button("−", false, |s| s.zoom = (s.zoom / 2).max(1)))
            .child(label(format!("{}×", s.zoom), FG))
            .child(button("+", false, |s| s.zoom = (s.zoom * 2).min(16))),
    );
    let Timeline::Stopped { frames, index } = &s.timeline else {
        return pane.child(label(
            "Recording up to 240 frames. Interact with the target, then stop to inspect.",
            CYAN,
        ));
    };
    let Some(frame) = frames.get(*index) else {
        return pane.child(label("Record a target interaction to compare frame costs and inspect the cause of each frame.",DIM));
    };
    let bar = ((width - 28.) / frames.len() as f32).clamp(4., 32.) * s.zoom as f32;
    let mut chart = row().h(84.).items_end();
    let peak = frames
        .iter()
        .filter_map(|f| f["quality"]["cpu_ms"].as_f64())
        .fold(16.67, f64::max);
    for (i, f) in frames.iter().enumerate() {
        let height =
            |key: &str| (76. * f["stages_ms"][key].as_f64().unwrap_or_default() / peak) as f32;
        chart = chart.child(
            col()
                .key(format!("frame-{i}"))
                .size(bar, 84.)
                .justify_end()
                .px(1.)
                .fill(if i == *index {
                    ink("#4a5a72")
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(ink("#33455e"))
                .child(el().h(height("render_submit").max(1.)).fill(ink("#8daeff")))
                .child(el().h(height("update").max(1.)).fill(ink(CYAN)))
                .on_press(move |s: &mut State| {
                    if let Timeline::Stopped { index, .. } = &mut s.timeline {
                        *index = i
                    }
                }),
        );
    }
    let perf = &frame["perf"];
    let span = if perf.is_null() {
        String::new()
    } else {
        format!(
            "    hobel-perf #{}   {:.2} + {:.2} ms",
            perf["seq"],
            perf["update_ms"].as_f64().unwrap_or_default(),
            perf["render_ms"].as_f64().unwrap_or_default()
        )
    };
    pane = pane.child(row().scroll_x().h(88.).child(chart));
    pane.child(label(format!("#{}    {}    {:.2} ms    Update {:.2}    Render {:.2}    Rebuilds {}    Layout {}    Repaint {}{}",
        index+1,frame["cause"].as_str().unwrap_or("?"),frame["quality"]["cpu_ms"].as_f64().unwrap_or_default(),
        frame["stages_ms"]["update"].as_f64().unwrap_or_default(),frame["stages_ms"]["render_submit"].as_f64().unwrap_or_default(),
        frame["rebuilds"],frame["layout_nodes"],frame["repainted"],span),FG))
}
