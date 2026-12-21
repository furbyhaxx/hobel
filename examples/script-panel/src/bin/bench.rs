//! `cargo run -p script-panel --bin script-bench --profile perf`: the `hobel-script`
//! performance gates, measured headless on the example panel. Prints a table, then the numbers as
//! JSON.

#![forbid(unsafe_code)]

fn main() {
    let report = script_panel::bench::run(script_panel::bench::Scale::Native);
    println!("{report}");
    println!("{}", report.json());
}
