use std::collections::BTreeSet;

use super::View;
use super::report::Report;
use super::tree::{Access, Element, Rect, Tree, painted, parse_color};

#[derive(Default)]
pub(super) struct Summary {
    background: Option<f32>,
    column: Vec<String>,
    bottom_bar: bool,
}

fn glyph_icon(text: &str, button: bool) -> bool {
    let s = text.trim();
    if s == ">_"
        || button
            && matches!(
                s,
                "<" | ">" | "x" | "X" | "+" | "-" | "×" | "…" | "..." | "−"
            )
    {
        return true;
    }
    let mut glyphs = s
        .chars()
        .filter(|c| !matches!(c, '\u{fe0f}' | '\u{fe0e}' | '\u{200d}' | ' '));
    let count = glyphs.clone().take(4).count();
    (1..=3).contains(&count) && glyphs.all(|c| matches!(c, '\u{2190}'..='\u{21ff}' | '\u{2300}'..='\u{23ff}' | '\u{2500}'..='\u{27bf}' | '\u{2900}'..='\u{297f}' | '\u{2b00}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}'))
}

fn contrast(tree: &Tree, i: usize) -> Option<f32> {
    let el = &tree.elements[i];
    let fg = parse_color(&el.color)?;
    if fg.a < 0.7
        || tree
            .ancestors(i)
            .any(|(_, e)| e.opacity * e.layer_opacity < 0.95 || e.accessibility.disabled())
    {
        return None;
    }
    let under = tree.background(i)?;
    let (bg, ink) = (under.luminance(), painted(fg, under).luminance());
    let ratio = (bg.max(ink) + 0.05) / (bg.min(ink) + 0.05);
    let big =
        el.text_style.size >= 24.0 || el.text_style.size >= 18.5 && el.text_style.weight >= 700.0;
    (ratio < if big { 3.0 } else { 4.5 }).then_some(ratio)
}

fn bars(tree: &Tree, rect: Rect) -> bool {
    let [top, right, bottom, left] = tree.safe_area;
    let [width, height] = tree.viewport;
    (top > 0.0 && rect.1 < top - 1.0)
        || (bottom > 0.0 && rect.bottom() > height - bottom + 1.0)
        || (left > 0.0 && rect.0 < left - 1.0)
        || (right > 0.0 && rect.right() > width - right + 1.0)
}

fn access(view: View<'_>, tree: &Tree, report: &mut Report) {
    fn walk(
        view: View<'_>,
        tree: &Tree,
        report: &mut Report,
        ax: &Access,
        clip: Rect,
        path: &mut String,
        scroll: (bool, bool),
    ) {
        if ax.disabled() {
            return;
        }
        let rect = ax.bounds;
        let visible = rect.intersect(clip);
        if ax.clicks() && visible.area() > 0.0 {
            let id = if ax.key.is_empty() {
                path.as_str()
            } else {
                &ax.key
            };
            if ax.name.trim().is_empty() {
                report.add(
                    view,
                    "unlabelled",
                    id,
                    &ax.name,
                    "click action has no accessible name",
                );
            }
            if !scroll.1 && rect.overflows(tree.viewport[0]) {
                report.add(
                    view,
                    "off-screen",
                    id,
                    &ax.name,
                    "action extends beyond viewport",
                );
            }
            if view.device != "desktop" {
                if rect.2 < 43.95 || rect.3 < 43.95 {
                    report.add(
                        view,
                        "touch-target",
                        id,
                        &ax.name,
                        format!("{:.1}×{:.1} pt", rect.2, rect.3),
                    );
                }
                if !scroll.0 && bars(tree, visible) && visible.area() < tree.screen().area() * 0.9 {
                    report.add(
                        view,
                        "system-bar",
                        id,
                        &ax.name,
                        "action under a system bar",
                    );
                }
            }
        }
        let clip = if ax.scrolls() || ax.states.iter().any(|state| state == "clips") {
            visible
        } else {
            clip
        };
        if clip.area() <= 0.0 {
            return;
        }
        for (index, child) in ax.children.iter().enumerate() {
            use std::fmt::Write;
            let n = path.len();
            write!(path, "/{}[{index}]", child.role).ok();
            walk(
                view,
                tree,
                report,
                child,
                clip,
                path,
                (scroll.0 || ax.scrolls(), scroll.1 || ax.horizontal()),
            );
            path.truncate(n);
        }
    }
    walk(
        view,
        tree,
        report,
        &tree.accessibility,
        tree.screen(),
        &mut "accessibility".to_string(),
        (false, false),
    );
}

fn overlaps(
    view: View<'_>,
    tree: &Tree,
    mut texts: Vec<(usize, Rect, Option<usize>)>,
    report: &mut Report,
) {
    texts.sort_unstable_by(|a, b| a.1.1.total_cmp(&b.1.1));
    for (n, &(i, a, layer)) in texts.iter().enumerate() {
        for &(j, b, other_layer) in &texts[n + 1..] {
            if b.1 >= a.bottom() - 2.0 {
                break;
            }
            if layer != other_layer {
                continue;
            }
            let intersection = a.intersect(b);
            if intersection.2 < 4.0
                || intersection.3 < 3.0
                || intersection.area() < 0.18 * a.area().min(b.area())
            {
                continue;
            }
            let first = &tree.elements[i];
            let second = &tree.elements[j];
            if first.text == second.text || tree.ancestors(i.max(j)).any(|(p, _)| p == i.min(j)) {
                continue;
            }
            report.add(
                view,
                "text-overlap",
                first.id(),
                &first.text,
                format!(
                    "overlaps {} {:?}",
                    second.id(),
                    second.text.chars().take(38).collect::<String>()
                ),
            );
        }
    }
}

fn layout_layer(tree: &Tree, i: usize) -> Option<usize> {
    tree.ancestors(i)
        .find(|(_, el)| {
            el.is_scroll()
                || el.layout.position == "Absolute"
                || matches!(
                    el.role.as_str(),
                    "dialog" | "alert-dialog" | "menu" | "tooltip"
                )
                || el.id().contains("scrim")
        })
        .map(|(n, _)| n)
}

fn tall_heading(el: &Element, screen: Rect) -> bool {
    let rect = el.rect;
    el.truncated.is_some()
        && el.text_style.size >= 17.0
        && rect.2 <= 0.0
        && rect.3 > 0.0
        && rect.bottom() > 0.0
        && rect.1 < screen.3
        && rect.0 >= 0.0
        && rect.0 <= screen.2
}

fn text_lints(view: View<'_>, tree: &Tree, i: usize, report: &mut Report) {
    let el = &tree.elements[i];
    let mut add = |id, detail| report.add(view, id, el.id(), &el.text, detail);
    let style = &el.text_style;
    let desktop = view.device == "desktop";
    let button = tree
        .ancestors(i)
        .any(|(_, e)| e.is_button() || e.accessibility.clicks());
    if glyph_icon(&el.text, button) {
        add("glyph-icon", "symbol used as an icon".to_owned());
    }
    if el.rect.overflows(tree.viewport[0]) && !tree.scroll_ancestor(i, true) {
        add(
            "off-screen",
            format!("x={:.0}..{:.0} pt", el.rect.0, el.rect.right()),
        );
    }
    if !desktop && bars(tree, el.painted()) && !tree.scroll_ancestor(i, false) {
        add("system-bar", "text under a system bar".into());
    }
    if let Some(ratio) = contrast(tree, i) {
        add("low-contrast", format!("{ratio:.2}:1"));
    }
    if style.size > 0.0 && style.size < if desktop { 11.0 } else { 12.0 } {
        add("tiny-text", format!("{} pt", style.size));
    }
    if el.truncated == Some(true) {
        if style.size >= 17.0 {
            add(
                "heading-truncated",
                format!("{} pt heading cut", style.size),
            );
        } else if view.device == "phone" {
            add("truncated-text", "label cut".into());
        }
    }
    if desktop
        && (11.0..=18.0).contains(&style.size)
        && style.line_height > 0.0
        && !el.text.contains('\n')
        && !el.is_input()
    {
        let lines = (el.rect.3 / style.line_height).round() as usize;
        if lines >= 2 && el.rect.2 > style.size * 42.0 && el.text.chars().count() > 95 * lines {
            add(
                "long-lines",
                format!(
                    "roughly {} characters/line",
                    el.text.chars().count() / lines
                ),
            );
        }
    }
}

pub(super) fn inspect(view: View<'_>, tree: &Tree, report: &mut Report) -> Summary {
    let mut result = Summary::default();
    let mut sizes = BTreeSet::new();
    let mut texts = Vec::new();
    let mut accents = Vec::new();
    let mut occupied = [false; 32 * 20];
    let mut empty_state = false;
    let screen = tree.screen();
    let desktop = view.device == "desktop";
    access(view, tree, report);
    for (i, el) in tree.elements.iter().enumerate() {
        // Inertness is per node: an active modal can have an inert overlay root.
        if el.inert
            || tree
                .ancestors(i)
                .any(|(_, e)| e.exiting || e.opacity * e.layer_opacity < 0.05)
        {
            continue;
        }
        let rect = el.painted().intersect(screen);
        let text = !el.text.trim().is_empty();
        if rect.area() <= 0.0 {
            if text
                && tall_heading(el, screen)
                && !tree
                    .ancestors(i)
                    .skip(1)
                    .any(|(_, p)| p.clips && p.painted().intersect(screen).area() == 0.0)
            {
                report.add(
                    view,
                    "heading-truncated",
                    el.id(),
                    &el.text,
                    "zero-width heading",
                );
            }
            continue;
        }
        let fill = el.solid();
        if result.background.is_none()
            && rect.area() > screen.area() * 0.8
            && fill.is_some_and(|c| c.a > 0.95)
        {
            result.background = fill.map(|c| c.luminance());
        }
        if text {
            if el.text_style.size > 0.0 {
                sizes.insert((el.text_style.size * 10.0).round() as u32);
            }
            text_lints(view, tree, i, report);
            texts.push((i, rect, layout_layer(tree, i)));
        }
        if el.is_button()
            && !el.accessibility.disabled()
            && fill.is_some_and(|c| {
                let lab = c.to_oklab();
                c.a >= 0.9 && lab[1].hypot(lab[2]) > 0.105
            })
        {
            accents.push(el);
        }
        // A clickable card or list row can legitimately span its pane.
        let button = desktop
            && el.is_button()
            && el.rect.2 > 420.0
            && el.rect.3 <= 56.0
            && !fill.is_some_and(|c| c.a == 0.0 && !el.excerpt().is_empty())
            && tree.elements[i + 1..]
                .iter()
                .take_while(|child| child.parent.is_some_and(|parent| parent >= i))
                .filter(|child| !child.text.trim().is_empty())
                .nth(1)
                .is_none();
        if button || desktop && el.is_input() && el.rect.2 > 760.0 {
            report.add(
                view,
                "stretched-control",
                el.id(),
                el.excerpt(),
                format!("{:.0} pt wide", el.rect.2),
            );
        }
        if el.rect.2 > screen.2 * 0.82
            && el.rect.3 >= 32.0
            && el.rect.3 < screen.3 * 0.35
            && (el.is_button() || el.is_input() || el.accessibility.clicks())
        {
            result.column.push(format!("{}:{}", el.role, el.excerpt()));
        }
        if !desktop {
            continue;
        }
        if el.role.contains("empty")
            || matches!(el.role.as_str(), "dialog" | "alert-dialog")
            || el.key.as_deref().is_some_and(|k| k.contains("empty"))
        {
            empty_state = true;
        }
        if el.rect.1 > screen.3 * 0.75
            && el.rect.2 > screen.2 * 0.5
            && (matches!(el.role.as_str(), "tablist" | "tab-list")
                || el.key.as_deref().is_some_and(|k| {
                    k.contains("bottom") && (k.contains("nav") || k.contains("tab"))
                }))
        {
            result.bottom_bar = true;
        }
        if text
            || el.is_button()
            || el.is_input()
            || el.image.is_some()
            || el.video.is_some()
            || matches!(el.role.as_str(), "terminal" | "canvas" | "image" | "video")
            || (rect.area() < screen.area() * 0.8 && fill.is_some_and(|c| c.a > 0.08))
        {
            mark(&mut occupied, rect, screen);
        }
    }
    if sizes.len() > 7 {
        report.add(
            view,
            "type-soup",
            "viewport",
            "",
            format!("{} font sizes", sizes.len()),
        );
    }
    if accents.len() > 2 {
        report.add(
            view,
            "many-primary",
            accents[0].id(),
            accents[0].excerpt(),
            format!("{} accent buttons", accents.len()),
        );
    }
    if desktop && !empty_state {
        let percent = occupied.iter().filter(|&&b| b).count() * 100 / occupied.len();
        if percent < 30 {
            report.add(
                view,
                "empty-desktop",
                "viewport",
                "",
                format!("about {percent}% occupied"),
            );
        }
    }
    overlaps(view, tree, texts, report);
    result
}

fn mark(cells: &mut [bool; 640], rect: Rect, screen: Rect) {
    let xs = 32.0 / screen.2;
    let ys = 20.0 / screen.3;
    for y in (rect.1 * ys) as usize..((rect.bottom() * ys).ceil() as usize).min(20) {
        for x in (rect.0 * xs) as usize..((rect.right() * xs).ceil() as usize).min(32) {
            cells[y * 32 + x] = true;
        }
    }
}

pub(super) fn compare(views: &[View<'_>], frames: &[Summary], report: &mut Report) {
    for (&view, frame) in views.iter().zip(frames) {
        let other = |device, theme| {
            views
                .iter()
                .zip(frames)
                .find(|(v, _)| v.theme == theme && v.device == device)
                .map(|(_, f)| f)
        };
        if view.theme == "light"
            && let Some(light) = frame.background
            && let Some(dark) = other(view.device, "dark").and_then(|f| f.background)
            && (light - dark).abs() < 0.01
        {
            for theme in ["light", "dark"] {
                report.add(
                    View { theme, ..view },
                    "theme-ignored",
                    "viewport",
                    "",
                    "same light and dark page brightness",
                );
            }
        }
        if view.device == "desktop"
            && (frame.bottom_bar
                || frame.column.len() >= 3
                    && other("phone", view.theme).is_some_and(|p| p.column == frame.column))
        {
            report.add(
                view,
                "phone-layout-on-desktop",
                "viewport",
                "",
                if frame.bottom_bar {
                    "bottom tab bar"
                } else {
                    "same full-width controls as phone"
                },
            );
        }
    }
}
