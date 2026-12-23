use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use crate::CliError;

use super::{View, io_error};
use crate::args::ReviewArgs;

const REMINDER: &str =
    "Open every sheet image and look at it; the lints only catch mechanical problems.";

fn rule(id: &str) -> (&'static str, &'static str) {
    match id {
        "no-scenes" => (
            "error",
            "Register representative states in AppSpec::scenes.",
        ),
        "off-screen" => (
            "error",
            "Let the overflowing flex child shrink with El::min_w(0.0).",
        ),
        "text-overlap" => ("error", "Put the labels in a col() with El::gap(8.0)."),
        "glyph-icon" => (
            "error",
            "Replace the glyph with icon(&hobel_icons::NAME, 20.0) or IconButton.",
        ),
        "low-contrast" => (
            "error",
            "Set El::color to a contrasting token such as k.c.text_strong.",
        ),
        "unlabelled" => ("error", "Give the action a descriptive El::label."),
        "touch-target" => ("error", "Expand the hit area to 44×44 with El::hit_outset."),
        "system-bar" => ("error", "Inset the fixed content using Cx::safe_area()."),
        "theme-ignored" => (
            "error",
            "Use Kit::for_cx(cx.system_dark(), cx) for the page fill.",
        ),
        "heading-truncated" => ("error", "Give the heading room to wrap with El::wrap()."),
        "stretched-control" => ("warning", "Constrain the control with El::max_w(400.0)."),
        "long-lines" => ("warning", "Constrain the paragraph with El::max_w(680.0)."),
        "phone-layout-on-desktop" => (
            "warning",
            "Use a Sidebar beside the main pane on wide windows.",
        ),
        "empty-desktop" => (
            "warning",
            "Use a SplitView to show details beside the list.",
        ),
        "many-primary" => ("warning", "Use ButtonVariant::Ghost for secondary actions."),
        "tiny-text" => (
            "warning",
            "Use El::font(k.ty.ui_medium) for legible labels.",
        ),
        "type-soup" => (
            "warning",
            "Choose a smaller set of El::font styles from k.ty.",
        ),
        "truncated-text" => ("warning", "Give the label a second line with El::wrap()."),
        "hardcoded-colors" => ("warning", "Replace inline colors with Kit's k.c.* tokens."),
        _ => unreachable!("unknown review rule"),
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Issue {
    severity: &'static str,
    id: &'static str,
    scene: String,
    element: String,
    text: String,
    hint: &'static str,
}

#[derive(Default)]
struct Occurrences {
    devices: BTreeMap<&'static str, BTreeSet<&'static str>>,
    detail: String,
    sample: String,
}

#[derive(serde::Serialize)]
struct Finding<'a> {
    severity: &'static str,
    id: &'static str,
    scene: &'a str,
    element: &'a str,
    text: &'a str,
    hint: &'static str,
    devices: &'a BTreeMap<&'static str, BTreeSet<&'static str>>,
    detail: &'a str,
}

#[derive(serde::Serialize)]
struct Output<'a> {
    errors: usize,
    warnings: usize,
    findings: &'a [Finding<'a>],
    sheets: &'a [PathBuf],
    reminder: &'static str,
}

#[derive(Default)]
pub(super) struct Report {
    issues: BTreeMap<Issue, Occurrences>,
    pub sheets: Vec<PathBuf>,
}

fn excerpt(s: &str) -> String {
    s.chars()
        .take(64)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

// Scene setup can mint new UUIDs for the same records in each fresh process.
fn stable_path(path: &str) -> String {
    let mut result = String::with_capacity(path.len());
    let mut start = 0;
    for (i, _) in path.match_indices('-') {
        if i < start + 8 {
            continue;
        }
        let Some(id) = path.as_bytes().get(i - 8..i + 28) else {
            continue;
        };
        if id.iter().enumerate().all(|(n, b)| {
            if matches!(n, 8 | 13 | 18 | 23) {
                *b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        }) {
            result.push_str(&path[start..i - 8]);
            result.push_str("{id}");
            start = i + 28;
        }
    }
    result.push_str(&path[start..]);
    result
}

impl Report {
    pub fn add(
        &mut self,
        view: View<'_>,
        id: &'static str,
        element: &str,
        text: &str,
        detail: impl Into<String>,
    ) {
        let (severity, hint) = rule(id);
        let issue = Issue {
            severity,
            id,
            scene: view.scene.into(),
            element: stable_path(element),
            text: excerpt(text),
            hint,
        };
        let entry = self.issues.entry(issue).or_insert_with(|| Occurrences {
            detail: detail.into(),
            sample: element.to_owned(),
            ..Default::default()
        });
        if !view.device.is_empty() {
            entry
                .devices
                .entry(view.device)
                .or_default()
                .insert(view.theme);
        }
    }

    pub fn project(&mut self, id: &'static str, path: &str, detail: &str) {
        self.add(
            View {
                scene: "project",
                device: "",
                theme: "",
            },
            id,
            path,
            "",
            detail,
        );
    }

    #[cfg(test)]
    pub fn count(&self, id: &str) -> usize {
        self.issues.keys().filter(|issue| issue.id == id).count()
    }

    pub fn finish(self, opts: &ReviewArgs, dir: &Path) -> Result<(), CliError> {
        let errors = self
            .issues
            .keys()
            .take_while(|issue| issue.severity == "error")
            .count();
        let warnings = self.issues.len() - errors;
        let summary = format!("Hobel review: {errors} errors, {warnings} warnings");
        let mut markdown = format!("# {summary}\n\n");
        let mut terminal = format!("{summary}\n");
        let findings: Vec<_> = self
            .issues
            .iter()
            .map(|(issue, occurrences)| Finding {
                severity: issue.severity,
                id: issue.id,
                scene: &issue.scene,
                element: &occurrences.sample,
                text: &issue.text,
                hint: issue.hint,
                devices: &occurrences.devices,
                detail: &occurrences.detail,
            })
            .collect();
        for group in findings.chunk_by(|a, b| a.id == b.id) {
            let Finding {
                id, severity, hint, ..
            } = group[0];
            writeln!(
                markdown,
                "## {severity}: {id} ({})\n\n{hint}\n",
                group.len()
            )
            .ok();
            for (index, item) in group.iter().enumerate() {
                let devices = item
                    .devices
                    .iter()
                    .map(|(device, themes)| {
                        format!(
                            "{device}/{}",
                            themes.iter().copied().collect::<Vec<_>>().join("+")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                writeln!(
                    markdown,
                    "- {} {devices} `{}` {:?} {}",
                    item.scene, item.element, item.text, item.detail
                )
                .ok();
                if index == 0 {
                    let key = excerpt(&stable_path(item.element));
                    writeln!(
                        terminal,
                        "{severity} {id} ×{}: {} {devices} `{key}` {:?} {} — {hint}",
                        group.len(),
                        item.scene,
                        item.text,
                        item.detail
                    )
                    .ok();
                }
            }
            markdown.push('\n');
        }
        markdown.push_str("## Contact sheets\n\n");
        for sheet in &self.sheets {
            writeln!(markdown, "- `{}`", sheet.display()).ok();
        }
        writeln!(markdown, "\n{REMINDER}").ok();
        let md = dir.join("report.md");
        let json = dir.join("report.json");
        fs::write(&md, markdown).map_err(|e| io_error(&md, e))?;
        let data = Output {
            errors,
            warnings,
            findings: &findings,
            sheets: &self.sheets,
            reminder: REMINDER,
        };
        let output = serde_json::to_string_pretty(&data).map_err(|e| io_error(&json, e))?;
        fs::write(&json, &output).map_err(|e| io_error(&json, e))?;
        if opts.json {
            println!("{output}");
        } else {
            println!("{terminal}Report: {}", md.display());
            if terminal.lines().count() + self.sheets.len() <= 38 {
                for sheet in &self.sheets {
                    println!("{}", sheet.display());
                }
            } else {
                println!(
                    "{} ({} sheets; paths in report)",
                    dir.join("sheet-*.png").display(),
                    self.sheets.len()
                );
            }
            println!("{REMINDER}");
        }
        if errors > 0 || opts.strict && warnings > 0 {
            Err(CliError::with_code("", 1))
        } else {
            Ok(())
        }
    }
}
