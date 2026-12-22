//! Compare normalized syntax with only registered, typed literal values erased.
//! Unregistered syntax must remain identical, including the state expression and site IDs.
use std::collections::{BTreeMap, BTreeSet};

use quote::{ToTokens, quote};
use syn::parse::Parser;
use syn::visit_mut::VisitMut;

use crate::watch::{Snapshot, diff_snapshots};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Edit {
    Values(BTreeMap<String, String>),
    Syntax(String),
    Compile,
}

#[derive(Default)]
struct Sites {
    values: BTreeMap<String, String>,
    valid: bool,
}

fn value(lit: &syn::Lit) -> Option<(&'static str, String)> {
    match lit {
        syn::Lit::Str(s) if s.suffix().is_empty() => Some(("str", s.value())),
        syn::Lit::Int(n) => match n.suffix() {
            "i32" => Some(("i32", n.base10_parse::<i32>().ok()?.to_string())),
            "u32" => Some(("u32", n.base10_parse::<u32>().ok()?.to_string())),
            "usize" => Some(("usize", n.base10_parse::<usize>().ok()?.to_string())),
            _ => None,
        },
        syn::Lit::Float(n) => match n.suffix() {
            "f32" if n.base10_parse::<f32>().ok()?.is_finite() => {
                Some(("f32", n.base10_digits().to_owned()))
            }
            "f64" if n.base10_parse::<f64>().ok()?.is_finite() => {
                Some(("f64", n.base10_digits().to_owned()))
            }
            _ => None,
        },
        _ => None,
    }
}

impl VisitMut for Sites {
    fn visit_macro_mut(&mut self, mac: &mut syn::Macro) {
        if mac.path.to_token_stream().to_string() != "hobel :: dev_literal" {
            return;
        }
        if self.register(mac).is_none() {
            self.valid = false;
        }
    }
}

impl Sites {
    fn register(&mut self, mac: &mut syn::Macro) -> Option<()> {
        let args = syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated
            .parse2(mac.tokens.clone())
            .ok()?;
        if args.len() != 3 {
            return None;
        }
        let receiver = args.first()?;
        let (syn::Expr::Lit(id), syn::Expr::Lit(data)) = (&args[1], &args[2]) else {
            return None;
        };
        let syn::Lit::Str(name) = &id.lit else {
            return None;
        };
        if !id.attrs.is_empty()
            || !data.attrs.is_empty()
            || !name.suffix().is_empty()
            || name.value().is_empty()
            || name.value().len() > 128
        {
            return None;
        }
        let (kind, value) = value(&data.lit)?;
        if self.values.insert(name.value(), value).is_some() {
            return None;
        }
        mac.tokens = quote!(#receiver, #id, #kind);
        Some(())
    }

    fn parse(&mut self, bytes: &[u8]) -> Result<String, Edit> {
        let code = std::str::from_utf8(bytes).map_err(|_| Edit::Compile)?;
        let mut file =
            syn::parse_file(code).map_err(|err| Edit::Syntax(format!("Rust syntax: {err}")))?;
        self.visit_file_mut(&mut file);
        if !self.valid || self.values.len() > 1024 {
            return Err(Edit::Compile);
        }
        Ok(format!("{:?} {}", file.shebang, file.to_token_stream()))
    }
}

pub(crate) fn classify(keys: &BTreeSet<String>, baseline: &Snapshot, current: &Snapshot) -> Edit {
    let diff = diff_snapshots(baseline, current);
    if !diff.added.is_empty()
        || !diff.removed.is_empty()
        || diff.modified.iter().any(|key| !keys.contains(key))
    {
        return Edit::Compile;
    }
    if diff.is_empty() {
        return Edit::Values(BTreeMap::new());
    }
    let mut before = Sites {
        valid: true,
        ..Default::default()
    };
    let mut after = Sites {
        valid: true,
        ..Default::default()
    };
    for key in keys {
        let (Some(old), Some(new)) = (baseline.get(key), current.get(key)) else {
            return Edit::Compile;
        };
        let Ok(old_tree) = before.parse(old) else {
            return Edit::Compile;
        };
        match after.parse(new) {
            Ok(tree) if tree == old_tree => {}
            Ok(_) => return Edit::Compile,
            Err(reason) => return reason,
        }
    }
    after
        .values
        .retain(|id, value| before.values.get(id) != Some(value));
    if after.values.is_empty()
        || !serde_json::to_vec(&after.values).is_ok_and(|bytes| bytes.len() <= 65_536)
    {
        return Edit::Compile;
    }
    Edit::Values(after.values)
}

#[cfg(test)]
#[path = "literal_tests.rs"]
mod tests;
