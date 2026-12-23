//! Native, display-free preview capture. A session reuses its GPU across viewport sizes.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use hobel::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer, write_png};
use hobel::{Cx, El, ElementInfo, Env, Runtime};
use hobel_script::{JsxSource, LogLevel};
use serde::Serialize;

use crate::{
    HostReply, PreviewHost, PreviewSurface, PreviewTheme, Sources, SurfaceOptions, Viewport,
    ViewportPlatform, builtin_widgets,
};

/// One authored element in layout order. Coordinates are logical points, not pixels.
#[derive(Serialize)]
pub struct Element {
    /// Stable path below the preview's host wrappers.
    pub key_path: Vec<String>,
    /// JSX tag name.
    pub tag: String,
    /// Left, top, width and height.
    pub rect: [f32; 4],
    /// Own text or accessible label, including generated widget text.
    pub text: Option<String>,
    /// Opening tag location.
    pub source: Position,
}

/// One-based location in the original script.
#[derive(Serialize)]
pub struct Position {
    /// Module path relative to the preview root.
    pub file: String,
    /// Source line.
    pub line: usize,
    /// UTF-16 column.
    pub column: usize,
}

/// An authoring issue, optionally scoped to one viewport and element.
#[derive(Serialize)]
pub struct Finding {
    /// Stable category, e.g. `overflow`, `unknown_prop` or `script_error`.
    pub kind: &'static str,
    /// Explanation with measurements or a suggested correction.
    pub message: String,
    /// Source module, if known.
    pub file: Option<Box<str>>,
    /// One-based source line, if known.
    pub line: Option<usize>,
    /// Path of the affected element, when mounted.
    pub key_path: Option<Vec<String>>,
    /// Logical size and DPR, if this finding depends on the viewport.
    pub size: Option<Box<str>>,
}

impl Finding {
    /// A failure not associated with a particular element.
    pub fn error(kind: &'static str, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            file: None,
            line: None,
            key_path: None,
            size: None,
        }
    }

    fn at(mut self, file: &str, line: usize) -> Self {
        self.file = Some(file.into());
        self.line = Some(line);
        self
    }
}

/// A successfully written PNG.
#[derive(Serialize)]
pub struct Picture {
    /// PNG path as requested by the caller.
    pub path: PathBuf,
    /// Logical dimensions and pixel ratio.
    pub size: String,
    /// Physical width in pixels.
    pub width: u32,
    /// Physical height in pixels.
    pub height: u32,
    /// Authored tree, omitted unless requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<Vec<Element>>,
}

/// Results from all requested sizes, including failures even when another size succeeded.
#[derive(Default, Serialize)]
pub struct Report {
    /// Successfully written images in request order.
    pub pictures: Vec<Picture>,
    /// Static and per-viewport issues.
    pub findings: Vec<Finding>,
}

struct Host(Option<String>);
impl PreviewHost for Host {
    fn state(&self) -> Option<String> {
        self.0.clone()
    }
    fn submit(&self, _: serde_json::Value, reply: HostReply) {
        reply.err("snapshots cannot submit answers");
    }
    fn draft(&self, _: serde_json::Value, reply: HostReply) {
        reply.err("snapshots cannot save drafts");
    }
    fn notify(&self, message: &str) {
        eprintln!("preview: {message}");
    }
}

struct Screen(PreviewSurface<Screen>);
fn view(screen: &Screen, cx: &mut Cx<Screen>) -> El {
    screen.0.view(cx)
}

/// Render a fresh screen for each viewport, sharing only the renderer and immutable sources.
pub fn capture(
    sources: &Sources,
    theme: PreviewTheme,
    state: Option<String>,
    sizes: &[Viewport],
    out: &Path,
    tree: bool,
) -> Report {
    let mut report = Report::default();
    let mut renderer = None;
    let mut options = SurfaceOptions::new()
        .theme(theme)
        .host(Rc::new(Host(state)));
    options.report_unknown_props = true;
    let mut modules = BTreeSet::from([sources.entry_path().to_owned()]);
    for (index, &vp) in sizes.iter().enumerate() {
        let size = format!("{}x{}@{}", vp.w, vp.h, vp.scale);
        let path = out.join(format!("{}-{size}.png", index + 1));
        let mut rt = match prepare(sources, options.clone(), vp) {
            Ok(rt) => rt,
            Err(mut finding) => {
                if let Some(file) = &finding.file {
                    modules.insert(file.to_string());
                }
                finding.size = Some(size.into_boxed_str());
                report.findings.push(finding);
                continue;
            }
        };
        let engine = match &mut renderer {
            Some(engine) => engine,
            None => match Engine::new() {
                Ok(engine) => renderer.insert(engine),
                Err(finding) => {
                    report.findings.push(finding);
                    break;
                }
            },
        };
        match engine.write(&mut rt, vp, &path) {
            Ok((width, height)) => {
                let elements = analyse(&rt, vp, &size, &mut report.findings);
                for element in &elements {
                    if !modules.contains(&element.source.file) {
                        modules.insert(element.source.file.clone());
                    }
                }
                report.pictures.push(Picture {
                    path,
                    size,
                    width,
                    height,
                    tree: tree.then_some(elements),
                });
            }
            Err(mut finding) => {
                finding.size = Some(size.into_boxed_str());
                report.findings.push(finding);
            }
        }
    }
    inspect(sources, &modules, &mut report.findings);
    report
}

fn prepare(
    sources: &Sources,
    options: SurfaceOptions,
    vp: Viewport,
) -> Result<Runtime<Screen>, Finding> {
    let screen = Screen(PreviewSurface::from_sources(sources.clone(), vp, options));
    let mut rt = Runtime::new(screen, view, (vp.w, vp.h), Env::new(vp.dark, vp.scale));
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(0.0);
    let surface = &rt.state.0;
    let script = surface.script();
    let error = surface.error().map(|err| err.to_string()).or_else(|| {
        rt.find("js-error")?;
        script
            .log()
            .into_iter()
            .rev()
            .find(|line| line.level == LogLevel::Error)
            .map(|line| line.message)
    });
    if let Some(message) = error {
        let location = script.error_location(&message);
        let mut finding = Finding::error("script_error", message);
        if let Some((file, line)) = location {
            finding = finding.at(&file, line);
        }
        return Err(finding);
    }
    Ok(rt)
}

struct Engine {
    gpu: Gpu,
    renderer: Renderer,
}
impl Engine {
    fn new() -> Result<Self, Finding> {
        let (gpu, renderer) =
            Renderer::for_offscreen(hobel::wgpu::Features::empty(), OFFSCREEN_FORMAT).map_err(
                |err| {
                    let hint = if cfg!(target_os = "linux") {
                        "Install mesa-vulkan-drivers (lavapipe) and libvulkan1 on Ubuntu."
                    } else if cfg!(windows) {
                        "Enable D3D12 WARP (Windows Graphics Tools)."
                    } else {
                        "Install a supported graphics driver."
                    };
                    Finding::error("adapter", format!("No headless adapter: {err}. {hint}"))
                },
            )?;
        Ok(Self { gpu, renderer })
    }

    fn write(
        &mut self,
        rt: &mut Runtime<Screen>,
        vp: Viewport,
        path: &Path,
    ) -> Result<(u32, u32), Finding> {
        let (w, h) = (
            (vp.w * vp.scale).round() as u32,
            (vp.h * vp.scale).round() as u32,
        );
        let device = &self.gpu.device;
        let limits = device.limits();
        let bytes = (u64::from(w) * 4)
            .next_multiple_of(256)
            .saturating_mul(u64::from(h));
        if w == 0
            || h == 0
            || w.max(h) > limits.max_texture_dimension_2d
            || bytes > limits.max_buffer_size.min(256 << 20)
        {
            return Err(Finding::error(
                "size",
                format!("invalid or oversized snapshot: {w}x{h} pixels"),
            ));
        }
        let target = Offscreen::new(device, w, h);
        self.renderer
            .render_runtime_to_offscreen(device, &self.gpu.queue, &target, rt);
        write_png(path, w, h, &target.read(device))
            .map_err(|e| Finding::error("capture", format!("{}: {e}", path.display())))?;
        Ok((w, h))
    }
}

fn analyse(
    rt: &Runtime<Screen>,
    vp: Viewport,
    size: &str,
    findings: &mut Vec<Finding>,
) -> Vec<Element> {
    let origins: HashMap<_, _> = rt.element_data::<JsxSource>().collect();
    let nodes = rt.elements();
    let mut tree = Vec::<Element>::with_capacity(origins.len());
    let mut owners = Vec::<Option<usize>>::with_capacity(nodes.len());
    let mut backgrounds = Vec::with_capacity(nodes.len());
    let mut interactive = Vec::with_capacity(origins.len());
    let mut overflow = Vec::with_capacity(origins.len());
    for node in &nodes {
        let parent = node.parent.and_then(|p| owners.get(p).copied().flatten());
        let background = if node.fill.a == 1.0 {
            Some(node.fill)
        } else if node.fill.a == 0.0 {
            node.parent
                .and_then(|p| backgrounds.get(p).copied().flatten())
        } else {
            None
        };
        backgrounds.push(background);
        let owner = if let Some(origin) = origins.get(node.path.as_str()) {
            let key_path = crate::Picked::path_in(&node.path, rt.state.0.key());
            tree.push(Element {
                key_path,
                tag: origin.tag.clone(),
                rect: node.rect,
                text: None,
                source: Position {
                    file: origin.file.clone(),
                    line: origin.line,
                    column: origin.column,
                },
            });
            interactive.push(false);
            overflow.push([0_f32; 2]);
            Some(tree.len() - 1)
        } else {
            parent
        };
        owners.push(owner);
        let Some(i) = owner else { continue };
        let el = &mut tree[i];
        if el.text.is_none() {
            el.text = node
                .label
                .as_ref()
                .filter(|s| !s.trim().is_empty())
                .or(node.text.as_ref().filter(|s| !s.trim().is_empty()))
                .cloned();
        }
        interactive[i] |= node.focusable
            || matches!(
                node.role,
                "button" | "checkbox" | "textbox" | "switch" | "slider" | "radio"
            );
        if let Some(p) = node.parent.and_then(|j| nodes.get(j)) {
            let target = parent.unwrap_or(i);
            for (axis, excess) in overflow[target].iter_mut().enumerate() {
                if !p.scroll_axes[axis] {
                    let delta = node.rect[axis] - p.rect[axis];
                    *excess = excess
                        .max(-delta)
                        .max(delta + node.rect[axis + 2] - p.rect[axis + 2]);
                }
            }
        }
        if let Some([w, h]) = node.text_size
            && !node.truncate
        {
            overflow[i][0] = overflow[i][0].max(w - node.rect[2]);
            overflow[i][1] = overflow[i][1].max(h - node.rect[3]);
        }
        if let Some(ratio) = contrast(node, background)
            && ratio < 4.5
        {
            findings.push(el.issue(
                size,
                "contrast",
                format!("text contrast {ratio:.2}:1 is below 4.5:1"),
            ));
        }
    }
    check_boxes(&tree, interactive, overflow, vp, size, findings);
    tree
}

fn check_boxes(
    tree: &[Element],
    interactive: Vec<bool>,
    overflow: Vec<[f32; 2]>,
    vp: Viewport,
    size: &str,
    findings: &mut Vec<Finding>,
) {
    for ((el, active), [w, h]) in tree.iter().zip(interactive).zip(overflow) {
        if w > 0.5 || h > 0.5 {
            findings.push(el.issue(
                size,
                "overflow",
                format!("content exceeds box by {w:.1} pt horizontally and {h:.1} pt vertically"),
            ));
        }
        if active {
            if el.text.is_none() {
                findings.push(el.issue(size, "missing_label", "control has no label".into()));
            }
            let [_, _, w, h] = el.rect;
            if vp.platform == ViewportPlatform::Phone && w.min(h) < 44.0 {
                findings.push(el.issue(
                    size,
                    "touch_target",
                    format!("{w:.1}x{h:.1} pt target is smaller than 44x44 pt"),
                ));
            }
        }
    }
}

impl Element {
    fn issue(&self, size: &str, kind: &'static str, message: String) -> Finding {
        Finding {
            kind,
            message,
            file: Some(self.source.file.as_str().into()),
            line: Some(self.source.line),
            key_path: Some(self.key_path.clone()),
            size: Some(size.into()),
        }
    }
}

fn contrast(node: &ElementInfo, background: Option<hobel::Color>) -> Option<f32> {
    let fg = node.text_color?;
    if node.text.as_ref()?.trim().is_empty() || fg.a != 1.0 || node.opacity < 1.0 {
        return None;
    }
    let a = fg.luminance();
    let b = background?.luminance();
    Some((a.max(b) + 0.05) / (a.min(b) + 0.05))
}

const BUILTINS: &[&str] = &[
    "box",
    "col",
    "row",
    "text",
    "rich",
    "scroll",
    "divider",
    "spacer",
    "virtualList",
];

fn inspect(sources: &Sources, modules: &BTreeSet<String>, findings: &mut Vec<Finding>) {
    let widgets = builtin_widgets();
    let props: Vec<_> = hobel_script::prop_names()
        .chain(["key", "children", "style"])
        .collect();
    for file in modules
        .iter()
        .filter(|p| p.ends_with(".tsx") || p.ends_with(".jsx"))
    {
        let Some(source) = sources.get(file) else {
            continue;
        };
        hobel_script::inspect_jsx(source, |opening| {
            let tag = opening.tag;
            if opening.list_item
                && !opening.spread
                && !opening.props.iter().any(|(name, _)| *name == "key")
            {
                findings.push(
                    Finding::error(
                        "missing_key",
                        format!("<{tag}> in a list needs a stable key"),
                    )
                    .at(file, opening.line),
                );
            }
            if !tag.starts_with(char::is_lowercase) || tag.contains('.') {
                return;
            }
            let widget = widgets.iter().find(|w| w.name == tag);
            if widget.is_none() && !BUILTINS.contains(&tag) {
                let suggestion = closest(
                    tag,
                    widgets
                        .iter()
                        .map(|w| w.name.as_str())
                        .chain(BUILTINS.iter().copied()),
                );
                findings.push(
                    Finding::error(
                        "unknown_tag",
                        format!("unknown tag <{tag}>; did you mean <{suggestion}>?"),
                    )
                    .at(file, opening.line),
                );
                return;
            }
            let own = || {
                widget
                    .into_iter()
                    .flat_map(|w| w.props.iter().map(|p| p.name.as_str()))
            };
            for (name, line) in opening.props {
                if props.contains(&name) || own().any(|p| p == name) {
                    continue;
                }
                let suggestion = closest(name, own().chain(props.iter().copied()));
                findings.push(
                    Finding::error(
                        "unknown_prop",
                        format!("unknown prop {name} on <{tag}>; did you mean {suggestion}?"),
                    )
                    .at(file, line),
                );
            }
        });
    }
}

fn closest<'a>(name: &str, choices: impl Iterator<Item = &'a str>) -> &'a str {
    let mut row = Vec::new();
    choices
        .min_by_key(|choice| {
            row.clear();
            row.extend(0..=choice.len());
            for (i, a) in name.bytes().enumerate() {
                let mut diagonal = i;
                row[0] = i + 1;
                for (j, b) in choice.bytes().enumerate() {
                    let next = row[j + 1];
                    row[j + 1] = (diagonal + usize::from(a != b)).min(1 + next.min(row[j]));
                    diagonal = next;
                }
            }
            row[choice.len()]
        })
        .unwrap_or_default()
}
