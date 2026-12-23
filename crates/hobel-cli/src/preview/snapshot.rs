//! One native render pass, without starting the watcher, server or browser player.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use hobel_preview::snapshot::{Finding, Report, capture};
use hobel_preview::{PreviewTheme, Sources, Viewport};

use super::{CliError, PreviewArgs, collect_files, detect_entry};

pub(super) fn run(
    args: &PreviewArgs,
    out: &Path,
    root: &Path,
    entry: Option<String>,
    widgets: &[PathBuf],
) -> Result<(), CliError> {
    let report = render(args, out, root, entry, widgets).unwrap_or_else(|error| Report {
        pictures: Vec::new(),
        findings: vec![Finding::error("input", error.message)],
    });
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    if args.json {
        serde_json::to_writer(&mut stdout, &report).map_err(|e| CliError::new(e.to_string()))?;
        writeln!(stdout).map_err(|e| CliError::new(e.to_string()))?;
    } else {
        write_text(&mut stdout, &report).map_err(|e| CliError::new(e.to_string()))?;
    }
    stdout.flush().map_err(|e| CliError::new(e.to_string()))?;
    if report.pictures.is_empty() {
        return Err(CliError::new("no preview could be rendered"));
    }
    Ok(())
}

fn write_text(out: &mut impl Write, report: &Report) -> io::Result<()> {
    for picture in &report.pictures {
        writeln!(
            out,
            "{} ({}x{} px)",
            picture.path.display(),
            picture.width,
            picture.height
        )?;
        for el in picture.tree.iter().flatten() {
            writeln!(
                out,
                "  <{}> {} {:?} {:?} {}:{}:{}",
                el.tag,
                el.key_path.join("/"),
                el.rect,
                el.text.as_deref().unwrap_or_default(),
                el.source.file,
                el.source.line,
                el.source.column
            )?;
        }
    }
    for finding in &report.findings {
        if let Some(size) = &finding.size {
            write!(out, "{size} ")?;
        }
        if let (Some(file), Some(line)) = (&finding.file, finding.line) {
            write!(out, "{file}:{line} ")?;
        }
        if let Some(path) = &finding.key_path {
            write!(out, "{} ", path.join("/"))?;
        }
        writeln!(out, "{}: {}", finding.kind, finding.message)?;
    }
    Ok(())
}

fn render(
    args: &PreviewArgs,
    out: &Path,
    root: &Path,
    entry: Option<String>,
    widgets: &[PathBuf],
) -> Result<Report, CliError> {
    let mut sizes = args
        .sizes
        .iter()
        .map(|s| parse_size(s))
        .collect::<Result<Vec<_>, _>>()?;
    if sizes.is_empty() {
        sizes.push(Viewport::desktop());
    }
    for size in &mut sizes {
        size.dark = args.dark.unwrap_or(false);
    }
    let files = collect_files(root, widgets)?;
    let entry = entry
        .or_else(|| detect_entry(&files))
        .ok_or_else(|| CliError::new("no preview entry; supply --entry <file>"))?;
    if !files.contains_key(&entry) {
        return Err(CliError::new(format!("preview entry not found: {entry}")));
    }
    let mut sources = Sources::new().entry(entry);
    for (path, source) in files {
        sources.insert(path, source);
    }
    Ok(capture(
        &sources,
        PreviewTheme::parse(&args.theme),
        args.state.clone(),
        &sizes,
        out,
        args.tree,
    ))
}

fn parse_size(value: &str) -> Result<Viewport, CliError> {
    let invalid = || {
        CliError::usage(format!(
            "invalid --size '{value}'; expected positive WxH[@dpr], e.g. 390x844@3"
        ))
    };
    let (wh, dpr) = value.split_once('@').unwrap_or((value, "1"));
    let (w, h) = wh.split_once(['x', 'X']).ok_or_else(invalid)?;
    let dimension = |s: &str| {
        s.parse::<u16>()
            .ok()
            .filter(|v| *v > 0)
            .map(f32::from)
            .ok_or_else(invalid)
    };
    let (w, h) = (dimension(w)?, dimension(h)?);
    let scale = dpr.parse::<f32>().map_err(|_| invalid())?;
    if !scale.is_finite() || w.min(h) * scale < 0.5 || w.max(h) * scale > 16384.0 {
        return Err(invalid());
    }
    let viewport = if w.min(h) < 600.0 {
        Viewport::phone().size(w, h)
    } else {
        Viewport::new(w, h)
    };
    Ok(viewport.scale(scale))
}
