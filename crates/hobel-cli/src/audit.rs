//! Static performance audit for Hobel applications (`hobel audit`).
//!
//! Pure-Rust equivalent of `scripts/app-audit`: walks `.rs` source files (skipping `target/`,
//! `.git/`, `vendor/`, test files, and `benches/`) and reports heuristic findings for common
//! performance anti-patterns.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::CliError;
use crate::args::AuditArgs;

/// One heuristic finding reported by `hobel audit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Short rule label matching `scripts/app-audit`.
    pub check: &'static str,
    /// Relative path to the file containing the finding.
    pub file: String,
    /// 1-based line number.
    pub line: usize,
    /// Trimmed source line preview (capped at 70 chars + `...`).
    pub source: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let loc = format!("{}:{}", self.file, self.line);
        write!(f, "{:<42} {:<48} {}", self.check, loc, self.source)
    }
}

/// Runs `hobel audit` from CLI arguments.
pub fn run(args: &AuditArgs) -> Result<(), CliError> {
    let root = match &args.path {
        Some(p) => p.clone(),
        None => std::env::current_dir()
            .map_err(|e| CliError::new(format!("cannot read current directory: {e}")))?,
    };
    if !root.is_dir() {
        return Err(CliError::usage(format!(
            "audit path is not a directory: {}",
            root.display()
        )));
    }

    let findings = audit_dir(&root)?;
    if findings.is_empty() {
        println!("hobel audit: no findings");
        return Ok(());
    }

    for finding in &findings {
        println!("{finding}");
    }
    println!("hobel audit: {} finding(s)", findings.len());
    if args.strict {
        return Err(CliError::with_code("", 1));
    }
    Ok(())
}

/// Audits all eligible `.rs` files under `root` in deterministic sorted order.
pub fn audit_dir(root: &Path) -> Result<Vec<Finding>, CliError> {
    let mut files = Vec::new();
    collect_rs_files(root, root, &mut files)?;
    files.sort();

    let mut findings = Vec::new();
    for rel in files {
        let full = root.join(&rel);
        let Ok(content) = fs::read_to_string(&full) else {
            continue;
        };
        let display = rel.to_string_lossy().replace('\\', "/");
        audit_source(&display, &content, &mut findings);
    }
    Ok(findings)
}

fn collect_rs_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), CliError> {
    let entries = fs::read_dir(dir).map_err(|e| {
        CliError::new(format!("failed to read directory {}: {e}", dir.display()))
    })?;
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            if matches!(
                name_str.as_ref(),
                "target" | ".git" | "vendor" | "tests" | "benches" | "node_modules"
            ) || name_str.starts_with('.')
            {
                continue;
            }
            collect_rs_files(root, &path, out)?;
        } else if ft.is_file() && name_str.ends_with(".rs") {
            if name_str == "tests.rs" || name_str.ends_with("_tests.rs") {
                continue;
            }
            if let Ok(rel) = path.strip_prefix(root) {
                out.push(rel.to_path_buf());
            }
        }
    }
    Ok(())
}

/// Audits one Rust source file's contents (stopping at `#[cfg(test)]`).
pub fn audit_source(file: &str, content: &str, out: &mut Vec<Finding>) {
    let mut lines: Vec<&str> = Vec::new();
    for line in content.lines() {
        if line.contains("#[cfg(test)]") {
            break;
        }
        lines.push(line);
    }

    let has_entry = lines.iter().any(|l| is_ui_entry_line(l));
    let has_eviction = lines.iter().any(|l| is_eviction_line(l));

    for (idx, &line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }

        // 1. `.virtualize(` over pre-built rows instead of `virtual_rows`.
        if line.contains(".virtualize(") && !line.contains("virtual_rows") {
            let start = idx.saturating_sub(15);
            let end = (idx + 40).min(lines.len().saturating_sub(1));
            let builds_rows = (start..=end).any(|j| {
                let l = lines[j];
                l.contains(".child(")
                    || l.contains(".children(")
                    || l.contains(".extend(")
                    || l.contains(".push(")
            });
            if builds_rows {
                push_finding(out, "virtualize over built rows", file, idx + 1, line);
            }
        }

        // 2. Blocking I/O or subprocess calls in files that contain view/poll/init/handlers.
        if has_entry && !trimmed.starts_with("use ") && is_blocking_call(line) {
            push_finding(out, "blocking call near view/poll/init", file, idx + 1, line);
        }

        // 3. Unconditional short `wake_after(Duration::from_millis(<= 33))`.
        if line.contains("wake_after(")
            && let Some(ms) = extract_from_millis(line)
            && ms <= 33
        {
            let start = idx.saturating_sub(4);
            let conditional = (start..=idx).any(|j| has_control_keyword(lines[j]));
            if !conditional {
                push_finding(out, "wake_after <= 33 ms, unconditional", file, idx + 1, line);
            }
        }

        // 4. Whole-rect `.layout(...)` read when only width/height ([2] or [3]) is used.
        if is_layout_rect_for_size(&lines, idx) {
            push_finding(out, "layout rect read for one size", file, idx + 1, line);
        }

        // 5. Unbounded static map cache with no eviction in the same file.
        if !has_eviction
            && line.contains("static ")
            && (line.contains("HashMap") || line.contains("BTreeMap"))
        {
            push_finding(
                out,
                "static map cache with no eviction in file",
                file,
                idx + 1,
                line,
            );
        }

        // 6. `.window_layout(` re-runs on every scroll frame.
        if line.contains(".window_layout(") {
            push_finding(
                out,
                "window_layout read (re-runs each scroll frame)",
                file,
                idx + 1,
                line,
            );
        }

        // 7. `.on_layout*(` / `.on_drawn_layout*(` without `live_only`.
        if has_layout_handler(line) && !near_contains(&lines, idx, 0, 8, "live_only") {
            push_finding(out, "layout handler without live_only", file, idx + 1, line);
        }

        // 8. `.on_hover*(` without `live_only`, unless a component reports what is hovered.
        if has_hover_handler(line) && !reports_hovered_item(&lines[idx..]) && !near_contains(&lines, idx, 0, 6, "live_only") {
            push_finding(out, "hover kept in state", file, idx + 1, line);
        }

        // 9. `scroll_to_instant(` near `wake_after(`.
        if line.contains("scroll_to_instant(") && near_contains(&lines, idx, 10, 10, "wake_after(") {
            push_finding(
                out,
                "instant scroll stepped by wake_after",
                file,
                idx + 1,
                line,
            );
        }
    }
}

fn push_finding(out: &mut Vec<Finding>, check: &'static str, file: &str, line: usize, raw: &str) {
    out.push(Finding {
        check,
        file: file.to_string(),
        line,
        source: trim_preview(raw),
    });
}

fn trim_preview(s: &str) -> String {
    let trimmed = s.trim_start();
    if trimmed.chars().count() > 70 {
        let prefix: String = trimmed.chars().take(70).collect();
        format!("{prefix}...")
    } else {
        trimmed.to_string()
    }
}

fn near_contains(lines: &[&str], idx: usize, before: usize, after: usize, needle: &str) -> bool {
    let start = idx.saturating_sub(before);
    let end = (idx + after).min(lines.len().saturating_sub(1));
    (start..=end).any(|j| lines[j].contains(needle))
}

fn is_ui_entry_line(line: &str) -> bool {
    for kw in ["fn view", "fn poll", "fn init"] {
        if let Some(pos) = line.find(kw) {
            let after = &line[pos + kw.len()..];
            if after.starts_with(' ') || after.starts_with('(') || after.starts_with('<') {
                return true;
            }
        }
    }
    if let Some(pos) = line.find(".on_") {
        let rest = &line[pos + 4..];
        let ident_len = rest
            .bytes()
            .take_while(|b| b.is_ascii_lowercase() || *b == b'_')
            .count();
        if ident_len > 0 && rest[ident_len..].starts_with('(') {
            return true;
        }
    }
    false
}

fn is_eviction_line(line: &str) -> bool {
    line.contains("retain")
        || line.contains(".remove(")
        || line.contains(".pop")
        || line.contains("evict")
        || line.contains(".clear()")
        || line.contains("LruCache")
        || line.contains("truncate")
}

fn is_blocking_call(line: &str) -> bool {
    line.contains("Command::new")
        || line.contains("UnixStream")
        || line.contains("TcpStream")
        || line.contains("reqwest::blocking")
        || line.contains("rusqlite")
        || line.contains("std::fs::read_to_string")
        || line.contains("fs::read_to_string")
        || line.contains("std::fs::read(")
        || line.contains("std::fs::write(")
        || line.contains("std::fs::File::open")
}

fn extract_from_millis(line: &str) -> Option<u64> {
    let pos = line.find("from_millis(")?;
    let rest = &line[pos + "from_millis(".len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() || !rest[digits.len()..].starts_with(')') {
        return None;
    }
    digits.parse().ok()
}

fn has_control_keyword(line: &str) -> bool {
    for kw in ["if", "match", "return"] {
        let mut search_from = 0;
        while let Some(rel) = line[search_from..].find(kw) {
            let start = search_from + rel;
            let end = start + kw.len();
            let left_ok = start == 0 || !is_ident_char(line.as_bytes()[start - 1]);
            let right_ok = end == line.len() || !is_ident_char(line.as_bytes()[end]);
            if left_ok && right_ok {
                return true;
            }
            search_from = end;
        }
    }
    false
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_lowercase() || b == b'_'
}

fn is_layout_rect_for_size(lines: &[&str], idx: usize) -> bool {
    let line = lines[idx];
    let Some(pos) = line.find(".layout(") else {
        return false;
    };
    let after = &line[pos + ".layout(".len()..];
    if !(after.starts_with('&') || after.starts_with('"') || after.starts_with("format")) {
        return false;
    }
    let stmt = after.split(';').next().unwrap_or(after);
    if (stmt.contains("[2]") || stmt.contains("[3]"))
        && !stmt.contains("[0]")
        && !stmt.contains("[1]")
    {
        return true;
    }

    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix("let ") {
        let rest = rest.strip_prefix("mut ").unwrap_or(rest);
        let var: String = rest
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        if !var.is_empty()
            && rest[var.len()..].trim_start().starts_with('=')
            && line.contains(".layout(")
        {
            let mut only_size = true;
            let mut uses = 0usize;
            let end = (idx + 12).min(lines.len().saturating_sub(1));
            for &next_line in &lines[(idx + 1)..=end] {
                let mut cursor = next_line;
                let needle = format!("{var}[");
                while let Some(found) = cursor.find(&needle) {
                    let after_bracket = &cursor[found + needle.len()..];
                    if let Some(digit) = after_bracket.bytes().next()
                        && digit.is_ascii_digit()
                        && after_bracket.as_bytes().get(1) == Some(&b']')
                    {
                        uses += 1;
                        if digit != b'2' && digit != b'3' {
                            only_size = false;
                        }
                    }
                    cursor = &cursor[found + needle.len()..];
                }
            }
            if uses > 0 && only_size {
                return true;
            }
        }
    }
    false
}

fn has_layout_handler(line: &str) -> bool {
    for prefix in [
        ".on_layout(",
        ".on_layout::<",
        ".on_layout_tx(",
        ".on_layout_tx::<",
        ".on_drawn_layout(",
        ".on_drawn_layout::<",
        ".on_drawn_layout_tx(",
        ".on_drawn_layout_tx::<",
    ] {
        if line.contains(prefix) {
            return true;
        }
    }
    false
}

/// `El::on_hover` hands its closure the state alone. A second argument is a component's report, such
/// as the bar of a chart under the pointer, and the readout it feeds lives in the state.
fn reports_hovered_item(lines: &[&str]) -> bool {
    let Some((_, call)) = lines[0].split_once(".on_hover(") else {
        return false;
    };
    let args = if call.trim().is_empty() {
        lines.get(1).copied().unwrap_or_default()
    } else {
        call
    };
    args.trim_start()
        .strip_prefix("move ")
        .unwrap_or(args.trim_start())
        .trim_start()
        .strip_prefix('|')
        .and_then(|args| args.split_once('|'))
        .is_some_and(|(args, _)| args.trim_end_matches([',', ' ']).contains(','))
}

fn has_hover_handler(line: &str) -> bool {
    for prefix in [
        ".on_hover(",
        ".on_hover::<",
        ".on_hover_change(",
        ".on_hover_change::<",
    ] {
        if line.contains(prefix) {
            return true;
        }
    }
    false
}
