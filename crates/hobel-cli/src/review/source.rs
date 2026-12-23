use std::fs;
use std::path::Path;

use syn::visit::{self, Visit};
use syn::{Expr, ExprCall, ExprMethodCall, Lit};

use super::io_error;
use super::report::Report;
use crate::CliError;

#[derive(Default)]
struct Colors(usize);

fn hex_literal(expr: &Expr) -> bool {
    let Expr::Lit(literal) = expr else {
        return false;
    };
    let Lit::Int(value) = &literal.lit else {
        return false;
    };
    let raw = value.to_string();
    let digits = raw.trim_end_matches(value.suffix()).replace('_', "");
    digits
        .strip_prefix("0x")
        .is_some_and(|s| matches!(s.len(), 6 | 8))
}

fn color_call(name: &str, arg: &Expr) -> bool {
    matches!(
        name,
        "color" | "fill" | "hex" | "hexa" | "rgb" | "rgba" | "from_hex" | "from_rgb" | "from_rgba"
    ) && hex_literal(arg)
}

impl<'ast> Visit<'ast> for Colors {
    fn visit_expr_call(&mut self, node: &'ast ExprCall) {
        if let Expr::Path(path) = &*node.func
            && let Some(last) = path.path.segments.last()
            && let Some(first) = node.args.first()
        {
            let name = last.ident.to_string();
            let color = path
                .path
                .segments
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|s| s.ident == "Color");
            if color_call(&name, first)
                || (matches!(name.as_str(), "oklch" | "oklcha")
                    || color && (name == "hex" || name.starts_with("rgb")))
                    && matches!(first, Expr::Lit(_))
            {
                self.0 += 1;
            }
        }
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        if node
            .args
            .first()
            .is_some_and(|arg| color_call(&node.method.to_string(), arg))
        {
            self.0 += 1;
        }
        visit::visit_expr_method_call(self, node);
    }
}

pub(super) fn literal_count(src: &str) -> usize {
    let mut colors = Colors::default();
    if let Ok(file) = syn::parse_file(src) {
        colors.visit_file(&file);
    }
    colors.0
}

fn collect(root: &Path, dir: &Path, files: &mut Vec<(String, usize)>) -> Result<(), CliError> {
    for entry in fs::read_dir(dir).map_err(|e| io_error(dir, e))? {
        let entry = entry.map_err(|e| io_error(dir, e))?;
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| io_error(&path, e))?;
        if kind.is_dir() {
            collect(root, &path, files)?;
        }
        if !kind.is_file()
            || path.extension().is_none_or(|ext| ext != "rs")
            || matches!(
                path.file_name().and_then(|s| s.to_str()),
                Some("theme.rs" | "brand.rs" | "art.rs")
            )
        {
            continue;
        }
        let src = fs::read_to_string(&path).map_err(|e| io_error(&path, e))?;
        if !["Color", "0x", "oklch"]
            .iter()
            .any(|needle| src.contains(needle))
        {
            continue;
        }
        let count = literal_count(&src);
        if count > 0 {
            files.push((
                path.strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
                count,
            ));
        }
    }
    Ok(())
}

pub(super) fn scan(root: &Path, report: &mut Report) -> Result<(), CliError> {
    let src = root.join("src");
    if !src.is_dir() {
        return Ok(());
    }
    let mut files = Vec::new();
    collect(root, &src, &mut files)?;
    if files.iter().map(|(_, count)| count).sum::<usize>() > 5 {
        for (path, count) in files {
            report.project(
                "hardcoded-colors",
                &path,
                &format!("{count} color literals"),
            );
        }
    }
    Ok(())
}
