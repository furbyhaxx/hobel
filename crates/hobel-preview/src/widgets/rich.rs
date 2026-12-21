//! Rich widgets: Markdown (with syntax highlighting & inline Mermaid), standalone Mermaid,
//! syntax-highlighted code blocks, and native Hobel Kit charts.

use hobel::{col, text};
use hobel_kit::{BarChart, LineChart, Markdown, MarkdownStyle};
use hobel_script::{Data, HostNode, ScriptOptions};

use crate::store::HasWidgetStore;

use super::{WidgetEnv, text_or_prop};

pub(crate) fn register<S: HasWidgetStore>(
    opts: ScriptOptions,
    env: &WidgetEnv,
) -> ScriptOptions {
    opts.node(build_markdown::<S>(env.clone()))
        .node(build_mermaid(env.clone()))
        .node(build_code_block(env.clone()))
        .node(build_bar_chart(env.clone()))
        .node(build_line_chart(env.clone()))
}

fn build_markdown<S: HasWidgetStore>(env: WidgetEnv) -> HostNode {
    HostNode::new("markdown", move |args| {
        let t = env.resolved(args);
        let source = text_or_prop(args, "source");
        let on_link = args.press_later("onLink");
        let mut md = Markdown::new(source);
        if let Some(cb) = on_link {
            md = md.on_link_tx(move |s: &mut S, url: &str, tx: &mut hobel::Tx| {
                cb.run(s, tx, vec![("url", Data::String(url.to_owned()))]);
            });
        }
        let built = md.build(&t.kit);
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}

fn build_mermaid(env: WidgetEnv) -> HostNode {
    HostNode::new("mermaid", move |args| {
        let t = env.resolved(args);
        let source = text_or_prop(args, "source");
        let style = MarkdownStyle::from_kit(&t.kit);
        let built = match hobel_kit::mermaid::try_render(&source, &style) {
            Ok(el) => el,
            Err(err) => col()
                .w_full()
                .padding(10.0)
                .radius(6.0)
                .fill(t.danger.alpha(0.10))
                .border(1.0, t.danger.alpha(0.4))
                .child(text(format!("Mermaid error: {err}")).font(t.kit.ty.small_medium).color(t.danger)),
        };
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}

fn build_code_block(env: WidgetEnv) -> HostNode {
    HostNode::new("codeBlock", move |args| {
        let t = env.resolved(args);
        let code = text_or_prop(args, "code");
        let lang = args.string("language").unwrap_or("");
        let fenced = format!("```{lang}\n{code}\n```");
        let built = Markdown::new(fenced).build(&t.kit);
        Ok(match args.string("key") {
            Some(k) => built.key(k),
            None => built,
        })
    })
}

fn build_bar_chart(env: WidgetEnv) -> HostNode {
    HostNode::new("barChart", move |args| {
        let t = env.resolved(args);
        let key = args.string("key").unwrap_or("bar-chart").to_owned();
        let height = args.number("h").unwrap_or(160.0) as f32;
        let horizontal = args.flag("horizontal");
        let mut chart = BarChart::new(key).height(height);
        if let Some(label) = args.string("label") {
            chart = chart.label(label);
        }
        if horizontal {
            chart = chart.horizontal();
        }
        if let Some(Data::List(items)) = args.data("data") {
            for item in items {
                let name = item
                    .get("label")
                    .as_str()
                    .or_else(|| item.get("name").as_str())
                    .unwrap_or("")
                    .to_owned();
                let value = item.get("value").as_f64().unwrap_or(0.0) as f32;
                chart = chart.bar(name, value);
            }
        }
        Ok(chart.build(&t.kit))
    })
}

fn build_line_chart(env: WidgetEnv) -> HostNode {
    HostNode::new("lineChart", move |args| {
        let t = env.resolved(args);
        let key = args.string("key").unwrap_or("line-chart").to_owned();
        let height = args.number("h").unwrap_or(160.0) as f32;
        let mut chart = LineChart::new(key).height(height);
        if let Some(label) = args.string("label") {
            chart = chart.label(label);
        }
        let mut points: Vec<f32> = Vec::new();
        let mut x_labels: Vec<String> = Vec::new();
        if let Some(Data::List(items)) = args.data("data") {
            for item in items {
                match item {
                    Data::Number(n) => points.push(n as f32),
                    Data::Integer(i) => points.push(i as f32),
                    Data::Map(_) => {
                        let v = item.get("value").as_f64().unwrap_or(0.0) as f32;
                        points.push(v);
                        if let Some(l) = item.get("label").as_str() {
                            x_labels.push(l.to_owned());
                        }
                    }
                    _ => {}
                }
            }
        }
        if !x_labels.is_empty() {
            chart = chart.labels(x_labels);
        }
        chart = chart.series(args.string("series").unwrap_or("Series"), points);
        Ok(chart.build(&t.kit))
    })
}
