//! The preview bundle: compiled scripts and data files a dev server (`hobel preview`) or any
//! other producer hands to a [`crate::PreviewSurface`], versioned by [`BUNDLE_FORMAT`].

use std::collections::BTreeMap;

use hobel_script::Sources;
use serde::{Deserialize, Serialize};

use crate::surface::SurfaceError;

/// The bundle layout this `hobel-preview` reads. A bundle that names another format is refused
/// with [`SurfaceError::Format`] instead of being misread.
pub const BUNDLE_FORMAT: u32 = 1;

/// JSON payload returned by `GET /api/bundle`, pushed over the `reload` SSE event, and applied
/// with [`crate::PreviewSurface::apply_bundle`].
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct BundlePayload {
    /// Bundle layout version; absent in bundles written before the field existed, which are
    /// format `1`.
    #[serde(default = "first_format")]
    pub format: u32,
    /// Producer revision, increasing with every rebuild.
    #[serde(default)]
    pub rev: u64,
    /// Default entry module path; a surface may pick another with
    /// [`crate::PreviewSurface::set_entry`].
    #[serde(default)]
    pub entry: Option<String>,
    /// Source and data files keyed by path (`.json`, `.md`, and scripts without bytecode).
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    /// Host-precompiled `.psbc` bytecode keyed by module path (base64-encoded).
    #[serde(default)]
    pub bytecode: BTreeMap<String, String>,
    /// Compile error reported by the producer (shown while the last good view stays up).
    #[serde(default)]
    pub error: Option<String>,
    /// Optional preview settings; a surface applies `theme`, the player all of them.
    #[serde(default)]
    pub config: Option<BundleConfig>,
}

impl Default for BundlePayload {
    fn default() -> Self {
        Self {
            format: BUNDLE_FORMAT,
            rev: 0,
            entry: None,
            files: BTreeMap::new(),
            bytecode: BTreeMap::new(),
            error: None,
            config: None,
        }
    }
}

/// Optional preview chrome settings embedded in a [`BundlePayload`].
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct BundleConfig {
    /// Player window title.
    pub title: Option<String>,
    /// Design system id (`kit`, `fluent`, `islands`, ... or a custom theme name).
    pub theme: Option<String>,
    /// Forced dark (`true`) or light (`false`) appearance.
    pub dark: Option<bool>,
    /// Player viewport mode (`desktop`, `phone`, `split`).
    pub viewport: Option<String>,
    /// Hides the player toolbar.
    pub frameless: Option<bool>,
}

impl BundlePayload {
    /// Parses a bundle from its JSON text.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::InvalidJson`] when `raw` isn't a bundle.
    pub fn from_json(raw: &str) -> Result<Self, SurfaceError> {
        serde_json::from_str(raw).map_err(|e| SurfaceError::InvalidJson(e.to_string()))
    }

    /// Checks the format and turns the bundle into script [`Sources`] entered at `entry`
    /// (the bundle's own entry when `None`).
    pub(crate) fn sources(&self, entry: Option<&str>) -> Result<Sources, SurfaceError> {
        if self.format != BUNDLE_FORMAT {
            return Err(SurfaceError::Format {
                found: self.format,
                expected: BUNDLE_FORMAT,
            });
        }
        if let Some(message) = &self.error {
            return Err(SurfaceError::Compile(message.clone()));
        }
        let mut sources = Sources::new();
        for (path, b64) in &self.bytecode {
            let bytes = decode_base64(b64).map_err(|reason| SurfaceError::Bytecode {
                path: path.clone(),
                reason,
            })?;
            sources = sources.with_psbc(path, bytes);
        }
        for (path, content) in &self.files {
            sources = sources.with(path, content.as_str());
        }
        if let Some(entry) = entry.or(self.entry.as_deref()) {
            sources = sources.entry(entry);
        }
        Ok(sources)
    }
}

const fn first_format() -> u32 {
    1
}

fn decode_base64(input: &str) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return Err("invalid base64 byte"),
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Ok(out)
}
