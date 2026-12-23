//! The app `hobel create` writes: `examples/starter`, embedded and renamed.

use std::path::Path;

use super::{HobelSource, write_file};
use crate::CliError;
use crate::args::CreateArgs;

const FILES: &[(&str, &str)] = &[
    ("examples/icon.rs", include_str!("../../../../examples/starter/examples/icon.rs")),
    ("src/app.rs", include_str!("../../../../examples/starter/src/app.rs")),
    ("src/lib.rs", include_str!("../../../../examples/starter/src/lib.rs")),
    ("src/main.rs", include_str!("../../../../examples/starter/src/main.rs")),
    ("src/model.rs", include_str!("../../../../examples/starter/src/model.rs")),
    ("src/store.rs", include_str!("../../../../examples/starter/src/store.rs")),
    ("src/tests.rs", include_str!("../../../../examples/starter/src/tests.rs")),
    ("src/theme.rs", include_str!("../../../../examples/starter/src/theme.rs")),
    ("src/ui/mod.rs", include_str!("../../../../examples/starter/src/ui/mod.rs")),
    ("src/ui/plans.rs", include_str!("../../../../examples/starter/src/ui/plans.rs")),
    ("src/ui/settings.rs", include_str!("../../../../examples/starter/src/ui/settings.rs")),
    ("src/ui/sheets.rs", include_str!("../../../../examples/starter/src/ui/sheets.rs")),
    ("src/ui/today.rs", include_str!("../../../../examples/starter/src/ui/today.rs")),
];
const ICON: &[u8] = include_bytes!("../../../../examples/starter/assets/icon.png");

pub(super) struct App<'a> {
    pub package: &'a str,
    pub title: &'a str,
    pub id: &'a str,
    pub source: &'a HobelSource,
    pub opts: &'a CreateArgs,
}

impl App<'_> {
    pub(super) fn write(&self, dir: &Path) -> Result<(), CliError> {
        let lib = self.package.replace('-', "_");
        for (path, text) in FILES {
            let text = text
                .replace("starter::", &format!("{lib}::"))
                .replace("\"Starter\"", &format!("{:?}", self.title))
                .replace("\"dev.hobel.starter\"", &format!("{:?}", self.id));
            write_file(&dir.join(path), &text)?;
        }
        write_file(&dir.join("assets/icon.png"), ICON)?;
        write_file(&dir.join("AGENTS.md"), self.agents_md())?;
        write_file(&dir.join("README.md"), self.readme())
    }

    fn agents_md(&self) -> String {
        format!(
            "# {title}

A Hobel app for desktop, phone, tablet and web from one codebase. Load the `hobel` skill before changing the UI.

## Layout

- `src/model.rs`: plain data and the questions screens ask of it. No UI.
- `src/app.rs`: `State` and everything a user can do, one method per action.
- `src/store.rs`: loads and saves off the UI thread.
- `src/theme.rs`: name, brand, mark and category colours. Change the look here, never in a screen.
- `src/ui/`: one file per screen. `mod.rs` holds the shell and `SCENES`; every state worth looking at gets a scene.

## Check

- `hobel review` renders every scene on phone, tablet and desktop, light and dark, into `target/hobel-review/`. UI work is done when it reports no errors and the sheets look right.
- `hobel test` runs the tests.
- After a change to the brand or mark: `hobel screenshot --example icon -o assets/icon.png`.
",
            title = self.title
        )
    }

    fn readme(&self) -> String {
        let mut run = String::from("hobel run                    # desktop, with live reload\n");
        let mut build = String::new();
        if self.opts.has_android() {
            run.push_str("hobel run --mobile           # phone preview on the desktop\nhobel run -d android         # connected phone or emulator\n");
            build.push_str("hobel build apk --release\n");
        }
        if self.opts.has_web() {
            run.push_str("hobel run -d web --open      # browser\n");
            build.push_str("hobel build web              # needs wasm-opt from Binaryen\n");
        }
        if self.opts.has_ios() {
            run.push_str("hobel run -d ios             # iOS simulator, on a Mac\n");
            build.push_str("hobel build ipa\n");
        }
        if !build.is_empty() {
            build = format!("\n## Build\n\n```sh\n{build}```\n");
        }
        let pin = match self.source {
            HobelSource::Git { rev: Some(rev), .. } => format!(
                "Pinned to Hobel `{}`. `hobel` and every `[patch.crates-io]` line in `Cargo.toml` share one revision; `hobel check --pins-only` verifies it.",
                &rev[..rev.len().min(12)]
            ),
            HobelSource::Git { rev: None, .. } => {
                "Follows Hobel's `dev` branch. Pin one `rev` on `hobel` and every `[patch.crates-io]` line before shipping.".into()
            }
            HobelSource::LocalPath(_) => "Uses a local Hobel checkout.".into(),
        };
        format!(
            "# {title}

## Run

```sh
{run}```
{build}
## Check

```sh
hobel review                 # pictures of every screen, plus layout and contrast problems
hobel test
```

## Hobel version

{pin}
",
            title = self.title
        )
    }
}
