//! Compile the pinned upstream codepoint maps into sorted lookup tables.
use std::{
    collections::BTreeMap,
    env, fs,
    io::{BufWriter, Write},
    path::PathBuf,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dest = PathBuf::from(env::var_os("OUT_DIR").ok_or("cargo did not set OUT_DIR")?)
        .join("icon_names.rs");
    let mut out = BufWriter::new(fs::File::create(dest)?);
    for face in ["Regular", "Filled"] {
        let path = format!("assets/icons/FluentSystemIcons-{face}.json");
        println!("cargo:rerun-if-changed={path}");
        let map: BTreeMap<String, u32> = serde_json::from_slice(&fs::read(path)?)?;
        let suffix = format!("_{}", face.to_lowercase());
        let mut entries = BTreeMap::new();
        for (key, code) in map {
            let (base, locale) = key
                .strip_prefix("ic_fluent_")
                .and_then(|s| s.rsplit_once(&suffix))
                .ok_or_else(|| format!("invalid icon name {key}"))?;
            let name = format!("{base}{locale}");
            entries.insert(name, char::from_u32(code).ok_or("invalid glyph")?);
        }
        writeln!(out, "static {}: &[(&str,char)] = &[", face.to_uppercase())?;
        for (name, glyph) in entries {
            writeln!(out, "({name:?}, {glyph:?}),")?;
        }
        writeln!(out, "];")?;
    }
    out.flush()?;
    Ok(())
}
