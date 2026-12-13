//! Compile-time anti-drift guard for Rust code snippets tagged `rust,hobel-skill-check`
//! inside `.agents/skills/hobel*/`.
//!
//! `build.rs` or this test mirrors the exact tagged blocks so any public API change in
//! `hobel`, `hobel-kit`, or `hobel-fluent` fails `cargo test -p hobel-fluent --test skill_snippets`.

use std::fs;
use std::path::{Path, PathBuf};

fn extract_checked_snippets(skills_root: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    collect_md(skills_root, &mut files);
    files.sort();
    let mut snippets = Vec::new();
    for path in files {
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let mut in_block = false;
        let mut buf = String::new();
        let mut idx = 0usize;
        for line in text.lines() {
            let trimmed = line.trim();
            if !in_block {
                if trimmed == "```rust,hobel-skill-check" {
                    in_block = true;
                    buf.clear();
                    idx += 1;
                }
            } else if trimmed == "```" {
                in_block = false;
                let rel = path.strip_prefix(skills_root).unwrap_or(&path).display();
                snippets.push((format!("{rel}#{idx}"), buf.clone()));
            } else {
                buf.push_str(line);
                buf.push('\n');
            }
        }
    }
    snippets
}

fn collect_md(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_md(&p, out);
        } else if p.extension().and_then(|s| s.to_str()) == Some("md") {
            out.push(p);
        }
    }
}

mod hub_starter {
    use hobel::tok::motion;
    use hobel::{col, text, App, AppSpec, Cx, El};
    use hobel_kit::{root, Button, ButtonVariant, Kit, Switch};

    #[derive(Default)]
    pub struct State {
        enabled: bool,
        count: u32,
    }

    fn view(s: &State, cx: &mut Cx<State>) -> El {
        let k = Kit::for_cx(cx.system_dark(), cx);
        let overlays = Vec::new();
        let body = col()
            .w_full()
            .h_full()
            .center()
            .gap(16.0)
            .padding(24.0)
            .fill(k.c.bg_base)
            .child(
                text(format!("Clicks: {}", s.count))
                    .key("counter")
                    .font(k.ty.ui_medium)
                    .color(k.c.text_strong),
            )
            .child(
                Switch::new(s.enabled)
                    .label("Sync")
                    .on_toggle(|s: &mut State| s.enabled = !s.enabled)
                    .build(&k),
            )
            .child(
                Button::new("Increment")
                    .variant(ButtonVariant::Contrast)
                    .on_press(|s: &mut State| s.count += 1)
                    .build(&k)
                    .motion(motion::SNAPPY),
            );
        root(body, overlays)
    }

    pub fn build_app() -> App<State> {
        App::new(AppSpec::new(
            "Counter",
            (360.0, 260.0),
            State::default,
            view,
        ))
        .on_ready(|_| {})
    }
}

mod verification_counter {
    use hobel::test::{By, TestApp};
    use hobel::{col, text, Cx, El};
    use hobel_kit::{Button, Kit};

    #[derive(Default)]
    struct Counter {
        clicks: u32,
    }

    fn view(s: &Counter, cx: &mut Cx<Counter>) -> El {
        let k = Kit::for_cx(cx.system_dark(), cx);
        col()
            .w_full()
            .h_full()
            .padding(16.0)
            .gap(12.0)
            .child(
                text(format!("Count: {}", s.clicks))
                    .key("count")
                    .color(k.c.text_strong),
            )
            .child(
                Button::new("Add")
                    .on_press(|s: &mut Counter| s.clicks += 1)
                    .build(&k),
            )
    }

    pub fn verify_counter() {
        let mut app = TestApp::phone(Counter::default(), view);
        app.click(By::role_and_name("button", "Add"));
        app.pump_and_settle(std::time::Duration::from_secs(1))
            .unwrap();
        assert_eq!(app.state().clicks, 1);
        let _ = app.query(By::text("Count: 1")).one();
        assert!(app.a11y_issues().is_empty());
    }
}

mod mobile_shell {
    use hobel::{col, text, Cx, El};
    use hobel_kit::{
        glyphs, BottomSheet, BottomSheetState, Kit, ListTile, NavDestination, NavigationBar,
        Scaffold, SheetDetent, TopAppBar,
    };

    #[derive(Default)]
    pub struct MobileState {
        settings: bool,
        sheet: BottomSheetState,
    }

    pub fn mobile_view(s: &MobileState, cx: &mut Cx<MobileState>) -> El {
        let k = Kit::for_cx(cx.system_dark(), cx);
        BottomSheet::new("details", &s.sheet)
            .title("Item details")
            .bind(|s: &mut MobileState| &mut s.sheet)
            .max_width(640.0)
            .child(
                col()
                    .w_full()
                    .padding(16.0)
                    .child(text("Sheet body").color(k.c.text_base)),
            )
            .mount(&k, cx);

        let body = col().w_full().child(
            ListTile::new("Field Notes")
                .subtitle("Tap to open sheet")
                .on_press(|s: &mut MobileState| s.sheet.open(SheetDetent::Half))
                .build(&k),
        );

        Scaffold::new(body)
            .top_app_bar(TopAppBar::new("Notes"))
            .navigation(
                NavigationBar::new("Sections", if s.settings { "settings" } else { "home" })
                    .destination(NavDestination::new("home", "Home", &glyphs::SEARCH))
                    .destination(NavDestination::new("settings", "Settings", &glyphs::COPY))
                    .on_select(|s: &mut MobileState, key| s.settings = key == "settings"),
            )
            .build(&k, cx)
    }
}

mod fluent_starter {
    use hobel::{col, text, App, AppSpec, ColorScheme, Cx, El};
    use hobel_fluent::{Button, ButtonAppearance, FluentTheme, TitleBar};

    fn view(count: &u32, cx: &mut Cx<u32>) -> El {
        let theme = FluentTheme::for_window(cx);
        let add = Button::new("add", "Add")
            .appearance(ButtonAppearance::Primary)
            .build(&theme, |count: &mut u32, _| *count += 1);

        col()
            .w_full()
            .h_full()
            .fill(theme.canvas())
            .child(
                TitleBar::new("header", "Counter")
                    .trailing(add)
                    .build(cx, &theme),
            )
            .child(
                col().padding(20.0).child(
                    text(format!("Count: {count}"))
                        .font(FluentTheme::BODY)
                        .color(theme.text()),
                ),
            )
    }

    pub fn build_fluent_app() -> App<u32> {
        App::new(AppSpec::new("Counter", (480.0, 280.0), || 0_u32, view))
            .color_scheme(ColorScheme::System)
            .titlebar(TitleBar::chrome())
    }
}

#[test]
fn skill_snippets_compile_and_run() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let snippets = extract_checked_snippets(&repo_root.join(".agents/skills"));
    assert_eq!(
        snippets.len(),
        4,
        "expected 4 rust,hobel-skill-check snippets in .agents/skills/, found {}: {:?}",
        snippets.len(),
        snippets.iter().map(|(k, _)| k).collect::<Vec<_>>()
    );
    // Verify each snippet's key signature tokens stay aligned with this compiled mirror.
    let joined: String = snippets.iter().map(|(_, s)| s.as_str()).collect();
    for needle in [
        "Kit::for_cx(cx.system_dark(), cx)",
        ".font(k.ty.ui_medium)",
        "TestApp::phone(Counter::default(), view)",
        ".top_app_bar(TopAppBar::new(\"Notes\"))",
        "NavDestination::new(\"home\", \"Home\", &glyphs::SEARCH)",
        "FluentTheme::for_window(cx)",
    ] {
        assert!(
            joined.contains(needle),
            "skill snippet missing expected token `{needle}`"
        );
    }
    let _ = hub_starter::build_app();
    verification_counter::verify_counter();
    let _ = hobel::test::TestApp::phone(
        mobile_shell::MobileState::default(),
        mobile_shell::mobile_view,
    );
    let _ = fluent_starter::build_fluent_app();
}
