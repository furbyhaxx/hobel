`hobel review` runs debug/tooling binaries without a window. `capture.rs` discovers scenes and captures `--snap` and `--tree` together. Keep app concurrency at four or fewer; never recursively delete a user-supplied `-o` directory.

- `tree.rs` reads the element table (parent indices) and nested accessibility tree emitted by `crates/hobel/src/tooling/trace.rs`. Keep optional fields compatible with older app builds.
- `lints.rs` checks frames and compares scenes; `source.rs` checks Rust literals. A new rule needs a severity and one fix in `report.rs`, plus positive and negative fixtures in `tests.rs`.
- `sheet.rs` uses theme-major, device-minor order. Keep `--json` stdout free of app and Cargo diagnostics.
