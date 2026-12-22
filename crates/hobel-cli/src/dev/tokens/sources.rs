//! Complete snapshots keep rapid token and binary edits coherent across frame coalescing.
use super::{BTreeMap, Path, PathBuf, io, read, snapshot, strip_windows_verbatim};

use crate::watch::{FileStamp, Snapshot};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct LiteralSnapshot {
    bytes: Snapshot,
    stamps: Vec<FileStamp>,
}

const ASSET_BYTES: usize = 768 * 1024;

#[derive(Clone)]
pub(super) struct Sources {
    root: PathBuf,
    theme: Option<PathBuf>,
    pub(super) mobile_baseline: Option<LiteralSnapshot>,
    pub(super) literals: Vec<PathBuf>,
    assets: BTreeMap<String, PathBuf>,
}

impl Sources {
    pub(super) fn new(base: &Path, theme: Option<&Path>, assets: &[String]) -> io::Result<Self> {
        let root = strip_windows_verbatim(base.canonicalize()?);
        let resolve = |relative: &Path| -> io::Result<PathBuf> {
            let path = root.join(relative);
            if !path.symlink_metadata()?.is_file() {
                return Err(io::Error::other("expected a regular reload file"));
            }
            let file = strip_windows_verbatim(path.canonicalize()?);
            if !file.starts_with(&root) {
                return Err(io::Error::other("reload file outside config directory"));
            }
            Ok(file)
        };
        let theme = theme.map(resolve).transpose()?;
        let mut files = BTreeMap::new();
        for name in assets {
            let path = resolve(Path::new(name))?;
            if theme.as_ref() == Some(&path) || files.insert(name.clone(), path).is_some() {
                return Err(io::Error::other("duplicate reload input"));
            }
        }
        Ok(Self {
            root,
            theme,
            mobile_baseline: None,
            literals: Vec::new(),
            assets: files,
        })
    }

    pub(super) fn files(&self) -> impl Iterator<Item = &PathBuf> {
        self.theme.iter().chain(self.assets.values())
    }

    pub(super) fn watched(&self) -> impl Iterator<Item = &PathBuf> {
        self.files().chain(
            self.literals
                .iter()
                .filter(|_| self.mobile_baseline.is_some()),
        )
    }

    fn contained(&self, path: &Path) -> io::Result<PathBuf> {
        let resolved = strip_windows_verbatim(path.canonicalize()?);
        if !resolved.starts_with(&self.root) || !path.symlink_metadata()?.is_file() {
            return Err(io::Error::other(
                "expected a regular reload file beneath Hobel.toml",
            ));
        }
        Ok(resolved)
    }

    pub(super) fn literal_snapshot(&self) -> io::Result<LiteralSnapshot> {
        let mut budget = 4 * 1024 * 1024;
        let mut stamps = Vec::with_capacity(self.literals.len());
        let mut bytes = Snapshot::new();
        for (i, path) in self.literals.iter().enumerate() {
            // Re-resolve on every read. A parent directory can become a symlink after launch.
            let file = self.contained(path)?;
            let stamp = FileStamp::from_path(&file)?;
            let data = read(&file, budget)?;
            if self.contained(path)? != file || FileStamp::from_path(&file)? != stamp {
                return Err(io::Error::other("literal source changed during read"));
            }
            budget -= data.len();
            stamps.push(stamp);
            bytes.insert(format!("site-{i}.rs"), data);
        }
        Ok(LiteralSnapshot { bytes, stamps })
    }

    // The CLI records sources before packaging. Only the authenticated app connects
    // after installation, when the Rust compiler has finished consuming those sources.
    pub(super) fn verify_mobile_build(&self) -> io::Result<()> {
        if let Some(base) = &self.mobile_baseline
            && self.literal_snapshot()? != *base
        {
            return Err(io::Error::other(
                "registered sources changed during packaging",
            ));
        }
        Ok(())
    }

    pub(super) fn update_mobile(&self, overrides: &super::Overrides) -> io::Result<()> {
        use crate::guard::literals::{Edit, classify};
        let Some(base) = &self.mobile_baseline else {
            return Ok(());
        };
        let mut patch = overrides
            .snapshot
            .lock()
            .map_err(|_| io::Error::other("reload channel closed"))?;
        let edit = self.literal_snapshot().map(|next| {
            classify(
                &base.bytes.keys().cloned().collect(),
                &base.bytes,
                &next.bytes,
            )
        });
        patch.error = match edit {
            Ok(Edit::Values(values)) => {
                patch.values = values;
                None
            }
            Ok(Edit::Syntax(message)) => Some(message.chars().take(240).collect()),
            Ok(Edit::Compile) => {
                Some("Structural edit. Restart hobel run to rebuild the mobile app.".into())
            }
            Err(_) => Some("Cannot read literal sites. Keeping previous values.".into()),
        };
        Ok(())
    }

    pub(super) fn content(&self) -> io::Result<Content> {
        let tokens = self
            .theme
            .as_deref()
            .map(snapshot)
            .transpose()?
            .unwrap_or_else(|| b"{}\n".to_vec());
        let mut assets = BTreeMap::new();
        let mut budget = ASSET_BYTES;
        for (id, file) in &self.assets {
            let bytes = read(file, budget)?;
            budget -= bytes.len();
            let mut hex = String::with_capacity(64 + 2 * bytes.len());
            hex.push_str(blake3::hash(&bytes).to_hex().as_str());
            const DIGITS: &[u8] = b"0123456789abcdef";
            for b in bytes {
                hex.push(DIGITS[(b >> 4) as usize] as char);
                hex.push(DIGITS[(b & 15) as usize] as char);
            }
            assets.insert(id.clone(), hex);
        }
        Ok(Content { tokens, assets })
    }
}

#[derive(Default)]
pub(super) struct Content {
    tokens: Vec<u8>,
    assets: BTreeMap<String, String>,
}

impl Content {
    pub(super) fn frame(
        &self,
        error: Option<&str>,
        literals: &BTreeMap<String, String>,
    ) -> io::Result<Vec<u8>> {
        if self.assets.is_empty() && error.is_none() && literals.is_empty() {
            return Ok(self.tokens.clone());
        }
        let tokens: BTreeMap<String, String> = if self.tokens.is_empty() {
            BTreeMap::new()
        } else {
            serde_json::from_slice(&self.tokens)?
        };
        let mut line = vec![b'@'];
        serde_json::to_writer(
            &mut line,
            &serde_json::json!({
                "tokens": tokens, "assets": self.assets, "error": error, "literals": literals
            }),
        )?;
        if line.len() > 2 * 1024 * 1024 {
            return Err(io::Error::other("oversized reload frame"));
        }
        line.push(b'\n');
        Ok(line)
    }
}
