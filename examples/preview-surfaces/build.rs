//! Precompiles `screen.tsx` into a preview bundle (`$OUT_DIR/bundle.json`): `wasm32` builds run
//! bytecode only.

use std::fmt::Write as _;
use std::path::PathBuf;

const SCREEN: &str = "screen.tsx";
const ENTRY: &str = "init.tsx";
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(BASE64[(n >> (18 - 6 * i)) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo::rerun-if-changed={SCREEN}");
    let source = std::fs::read_to_string(SCREEN)?;
    let psbc = hobel_script::precompile_module(ENTRY, &source)?;
    let mut json = String::new();
    write!(
        json,
        r#"{{"format":1,"rev":1,"entry":"{ENTRY}","bytecode":{{"{ENTRY}":"{}"}}}}"#,
        base64(&psbc)
    )?;
    let out_dir = std::env::var_os("OUT_DIR").ok_or("cargo sets OUT_DIR for build scripts")?;
    std::fs::write(PathBuf::from(out_dir).join("bundle.json"), json)?;
    Ok(())
}
