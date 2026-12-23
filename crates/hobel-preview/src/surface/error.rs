//! Why a surface could not show a bundle.

use std::fmt;

/// Why a [`super::PreviewSurface`] could not apply a bundle or watch its sources. The surface shows it in place of
/// (or, after a good load, above) its content.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SurfaceError {
    /// A malformed `tokens.json` file or invalid token.
    Tokens {
        /// One-based line number.
        line: usize,
        /// Dotted key, or `$` for a document syntax error.
        key: String,
        /// Diagnostic for this key.
        reason: String,
    },
    /// The bundle names a layout this `hobel-preview` doesn't read.
    Format {
        /// The bundle's `format`.
        found: u32,
        /// [`crate::BUNDLE_FORMAT`].
        expected: u32,
    },
    /// The bundle isn't valid bundle JSON.
    InvalidJson(String),
    /// A module's bytecode isn't valid base64.
    Bytecode {
        /// Module path.
        path: String,
        /// What is wrong with it.
        reason: &'static str,
    },
    /// The producer reported a compile error instead of scripts.
    Compile(String),
    /// The script failed to load or run.
    Script(String),
    /// The source folder can't be watched for changes.
    Watch(String),
}

impl fmt::Display for SurfaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tokens { line, key, reason } => write!(f, "tokens.json:{line}: {key}: {reason}"),
            Self::Format { found, expected } => write!(
                f,
                "bundle format {found} is not supported: this hobel-preview reads format {expected}; update the bundle producer or hobel"
            ),
            Self::InvalidJson(e) => write!(f, "invalid preview bundle JSON: {e}"),
            Self::Bytecode { path, reason } => write!(f, "invalid bytecode for {path}: {reason}"),
            Self::Compile(message) | Self::Script(message) => f.write_str(message),
            Self::Watch(e) => write!(f, "cannot watch the preview folder: {e}"),
        }
    }
}

impl std::error::Error for SurfaceError {}
