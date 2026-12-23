//! Validated data delivered to the application's UI thread by the debug reload worker.
use std::collections::BTreeMap;
use std::sync::Arc;

type Values = BTreeMap<String, String>;

/// Last complete development snapshot. Keep a clone in app state to access it in views.
/// The default instance has no overrides and draws no status badge.
#[derive(Clone, Default)]
pub struct DevReload {
    tokens: Values,
    literals: Values,
    assets: BTreeMap<String, Arc<[u8]>>,
    status: Option<Result<(), String>>,
}

impl DevReload {
    #[doc(hidden)]
    pub fn __literal<'a, T: DevLiteral<'a>>(&'a self, id: &str, fallback: T) -> T {
        self.literals
            .get(id)
            .and_then(|raw| T::read(raw))
            .unwrap_or(fallback)
    }

    /// Complete theme, keyed by the original JSON or TOML names.
    pub fn tokens(&self) -> &BTreeMap<String, String> {
        &self.tokens
    }

    /// Encoded asset bytes by the relative path from `run.reload_assets`.
    /// Image callers should decode away from the UI thread and bound decoded pixel memory.
    pub fn asset(&self, id: &str) -> Option<&[u8]> {
        self.assets.get(id).map(AsRef::as_ref)
    }

    /// Latest reload error, if any. The snapshot retains the last good values.
    pub fn error(&self) -> Option<&str> {
        self.status.as_ref()?.as_ref().err().map(String::as_str)
    }

    /// An optional inline development badge. Append with `root.children(dev.overlay())`.
    pub fn overlay(&self) -> Option<crate::El> {
        use crate::{TextStyle, oklch, row, text};
        let (label, hue) = match self.status.as_ref()? {
            Ok(()) => ("Live reload", 166.0),
            Err(message) => (message.as_str(), 24.0),
        };
        Some(
            row()
                .absolute(12.0, 12.0)
                .max_w(340.0)
                .px(12.0)
                .py(7.0)
                .radius(6.0)
                .fill(oklch(0.34, 0.08, hue))
                .child(
                    text(label)
                        .font(TextStyle::new(13.0, 600.0))
                        .color(oklch(1.0, 0.0, 0.0)),
                ),
        )
    }

    #[cfg(all(debug_assertions, not(target_arch = "wasm32")))]
    pub(crate) fn parse(line: &[u8]) -> Option<Self> {
        let mut result = Self {
            status: Some(Ok(())),
            ..Self::default()
        };
        let Some(frame) = line.strip_prefix(b"@") else {
            result.tokens = serde_json::from_slice(line).ok()?;
            return Some(result);
        };
        let mut envelope: serde_json::Value = serde_json::from_slice(frame).ok()?;
        result.tokens = serde_json::from_value(envelope.get_mut("tokens")?.take()).ok()?;
        if let Some(error) = envelope.get("error")?.as_str() {
            result.status = Some(Err(error.chars().take(240).collect()));
        }
        if let Some(literals) = envelope.get_mut("literals") {
            result.literals = serde_json::from_value(literals.take()).ok()?;
            if result.literals.len() > 1024 {
                return None;
            }
        }
        let assets = envelope.get("assets")?.as_object()?;
        if assets.len() > 32 {
            return None;
        }
        let mut remaining: usize = 768 * 1024;
        for (name, value) in assets {
            let encoded = value.as_str()?;
            let hash = encoded.get(..64)?;
            let bytes = encoded.get(64..)?.as_bytes();
            if name.len() > 256 || !bytes.len().is_multiple_of(2) {
                return None;
            }
            remaining = remaining.checked_sub(bytes.len() / 2)?;
            let mut data = Vec::with_capacity(bytes.len() / 2);
            for pair in bytes.as_chunks::<2>().0 {
                let digit = |c: u8| (c as char).to_digit(16).map(|n| n as u8);
                data.push(digit(pair[0])? << 4 | digit(pair[1])?);
            }
            if blake3::hash(&data).to_hex().as_str() != hash {
                return None;
            }
            result.assets.insert(name.clone(), data.into());
        }
        Some(result)
    }
}

#[doc(hidden)]
pub trait DevLiteral<'a>: Sized {
    fn read(raw: &'a str) -> Option<Self>;
}

impl<'a> DevLiteral<'a> for &'a str {
    fn read(raw: &'a str) -> Option<Self> {
        Some(raw)
    }
}

macro_rules! numeric_literals {
    ($($ty:ty),*) => {
        $(impl<'a> DevLiteral<'a> for $ty {
            fn read(raw: &'a str) -> Option<Self> { raw.parse().ok() }
        })*
    }
}
numeric_literals!(i32, u32, usize, f32, f64);

/// Register an opt-in value with a stable ID in a file listed in `[run] literals`.
/// Use `hobel::dev_literal!(state.dev, "gap", 12.0f32)` or a string such as
/// `hobel::dev_literal!(state.dev, "title", "Inbox")`. IDs must be unique.
/// Non-debug builds expand to the original value without looking up the ID.
#[macro_export]
macro_rules! dev_literal {
    ($snapshot:expr, $id:literal, $fallback:literal $(,)?) => {{
        #[cfg(debug_assertions)]
        {
            ($snapshot).__literal($id, $fallback)
        }
        #[cfg(not(debug_assertions))]
        {
            $fallback
        }
    }};
}
