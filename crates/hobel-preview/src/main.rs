//! Native CLI runner for `hobel-preview` (used by `hobel preview --native` and headless proofs).

#![forbid(unsafe_code)]

use std::path::PathBuf;

use hobel_preview::{PreviewApp, PreviewConfig, PreviewTheme, Sources, ViewportMode};

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let mut cfg = PreviewConfig::default();
    let mut target: Option<PathBuf> = None;
    let mut print_catalog = false;

    let mut i = 0;
    while i < raw_args.len() {
        match raw_args[i].as_str() {
            "--catalog" => print_catalog = true,
            "--frameless" => cfg.frameless = true,
            "--dark" => cfg.dark = Some(true),
            "--light" => cfg.dark = Some(false),
            "--theme" if i + 1 < raw_args.len() => {
                i += 1;
                cfg.theme = PreviewTheme::parse(&raw_args[i]);
            }
            "--viewport" if i + 1 < raw_args.len() => {
                i += 1;
                cfg.viewport = ViewportMode::parse(&raw_args[i]);
            }
            "--title" if i + 1 < raw_args.len() => {
                i += 1;
                cfg.title = raw_args[i].clone();
            }
            "--answers" if i + 1 < raw_args.len() => {
                i += 1;
                cfg.answers_path = Some(PathBuf::from(&raw_args[i]));
            }
            "--path" if i + 1 < raw_args.len() => {
                i += 1;
                target = Some(PathBuf::from(&raw_args[i]));
            }
            other if !other.starts_with('-') && target.is_none() => {
                target = Some(PathBuf::from(other));
            }
            _ => {}
        }
        i += 1;
    }

    if print_catalog {
        println!("{}", PreviewApp::new().catalog_json());
        return;
    }

    let mut app = PreviewApp::new();
    if let Some(path) = target {
        if path.is_dir() {
            if let Ok(sources) = Sources::from_dir(&path) {
                cfg.watch_dir = Some(path);
                app = app.sources(sources);
            }
        } else if let Ok(content) = std::fs::read_to_string(&path) {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("init.tsx")
                .to_owned();
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                cfg.watch_dir = Some(parent.to_path_buf());
            }
            app = app.sources(Sources::new().with(name.clone(), content).entry(name));
        }
    }

    app.config(cfg).run();
}
