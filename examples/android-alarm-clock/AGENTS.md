# Android alarm clock

Standalone Hobel Kit clock; Android scheduling and persistence belong to `hobel::alarms`, not the UI. `src/model.rs` owns the editor and validation, `src/lib.rs` the async bridge and `src/view.rs` the screens. `Hobel.toml` opts into the clock and full-screen presentation; the manifest supplies the launcher and show-intent route. Changes to the alarm API must update the editor, tests and README together.
