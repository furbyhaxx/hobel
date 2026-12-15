#![forbid(unsafe_code)]

use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=icons.json");
    let aliases: BTreeMap<String, String> = serde_json::from_slice(&fs::read("icons.json")?)?;
    let mut entries = BTreeMap::new();
    for (name, glyph) in aliases {
        if !glyph
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            return Err(format!("invalid icon identifier {glyph}").into());
        }
        entries.insert(name, format!("hobel_icons::{glyph}"));
    }
    for name in ["git_branch", "layers", "command"] {
        if entries
            .insert(name.into(), name.to_ascii_uppercase())
            .is_some()
        {
            return Err(format!("duplicate workbench icon {name}").into());
        }
    }
    let mut source = String::from("static ICONS: &[(&str, &Icon)] = &[\n");
    for (name, glyph) in entries {
        writeln!(source, "({name:?}, &{glyph}),")?;
    }
    source.push_str("];\n");
    let dest =
        PathBuf::from(env::var_os("OUT_DIR").ok_or("cargo did not set OUT_DIR")?).join("icons.rs");
    fs::write(dest, source)?;
    Ok(())
}
