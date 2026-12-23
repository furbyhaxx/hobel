//! Build once, capture the scene matrix and report mechanical UI problems.

mod capture;
mod lints;
mod report;
mod sheet;
mod source;
#[cfg(test)]
mod tests;
mod tree;

use std::path::{Path, PathBuf};
use std::{fs, thread};

use crate::CliError;
use crate::args::ReviewArgs;
use report::Report;

#[derive(Clone, Copy)]
struct View<'a> {
    scene: &'a str,
    device: &'static str,
    theme: &'static str,
}

impl View<'_> {
    fn path(self, dir: &Path, ext: &str) -> PathBuf {
        dir.join(format!(
            "{}-{}-{}.{ext}",
            self.scene, self.device, self.theme
        ))
    }
}

fn io_error(path: &Path, err: impl std::fmt::Display) -> CliError {
    CliError::new(format!("{}: {err}", path.display()))
}

fn prepare(dir: &Path) -> Result<(), CliError> {
    fs::create_dir_all(dir).map_err(|e| io_error(dir, e))?;
    // An explicit -o may point at a project directory. Only replace review artifacts.
    for entry in fs::read_dir(dir).map_err(|e| io_error(dir, e))? {
        let entry = entry.map_err(|e| io_error(dir, e))?;
        let file = entry.file_name();
        let Some(name) = file.to_str() else { continue };
        let capture = name.rsplit_once('.').is_some_and(|(stem, ext)| {
            matches!(ext, "png" | "json")
                && stem.rsplit_once('-').is_some_and(|(prefix, theme)| {
                    matches!(theme, "light" | "dark")
                        && prefix.rsplit_once('-').is_some_and(|(_, device)| {
                            matches!(device, "phone" | "tablet" | "desktop")
                        })
                })
        });
        if capture
            || (name.starts_with("sheet-") && name.ends_with(".png"))
            || matches!(name, "report.md" | "report.json")
        {
            fs::remove_file(entry.path()).map_err(|e| io_error(&entry.path(), e))?;
        }
    }
    Ok(())
}

pub(crate) fn run(opts: &ReviewArgs) -> Result<(), CliError> {
    let app = capture::App::resolve(opts)?;
    let named = app.scenes()?;
    let scenes = capture::select(&named, &opts.scenes)?;
    let dir = &app.out;
    prepare(dir)?;
    let mut report = Report::default();
    if named.is_empty() {
        report.project("no-scenes", "AppSpec", "No named scenes registered");
    }
    source::scan(&app.root, &mut report)?;
    for scene in scenes {
        let views: Vec<_> = opts
            .themes
            .iter()
            .flat_map(|&theme| {
                opts.devices.iter().map(move |&device| View {
                    scene,
                    device,
                    theme,
                })
            })
            .collect();
        let frames = parallel(&views, |view| app.capture(*view))?;
        let mut summaries = Vec::with_capacity(frames.len());
        for (&view, frame) in views.iter().zip(&frames) {
            summaries.push(lints::inspect(view, frame, &mut report));
        }
        lints::compare(&views, &summaries, &mut report);
        report
            .sheets
            .push(sheet::compose(dir, &views, opts.devices.len())?);
    }
    report.finish(opts, dir)
}

fn parallel<T: Sync, U: Send>(
    items: &[T],
    f: impl Fn(&T) -> Result<U, CliError> + Sync,
) -> Result<Vec<U>, CliError> {
    thread::scope(|scope| {
        let mut workers = Vec::new();
        let f = &f;
        for offset in 0..items.len().min(4) {
            workers.push(scope.spawn(move || {
                items
                    .iter()
                    .enumerate()
                    .skip(offset)
                    .step_by(4)
                    .map(|(i, item)| f(item).map(|value| (i, value)))
                    .collect::<Result<Vec<_>, _>>()
            }));
        }
        let mut results = Vec::with_capacity(items.len());
        for worker in workers {
            results.extend(
                worker
                    .join()
                    .map_err(|_| CliError::new("review worker panicked"))??,
            );
        }
        results.sort_unstable_by_key(|(i, _)| *i);
        Ok(results.into_iter().map(|(_, value)| value).collect())
    })
}
