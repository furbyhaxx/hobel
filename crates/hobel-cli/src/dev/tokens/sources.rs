//! Complete snapshots keep rapid token and binary edits coherent across frame coalescing.
use super::{BTreeMap, Path, PathBuf, io, read, snapshot, strip_windows_verbatim};

const ASSET_BYTES: usize = 768 * 1024;

#[derive(Clone)]
pub(super) struct Sources {
    theme: Option<PathBuf>,
    pub(super) mobile_baseline: Option<crate::watch::Snapshot>,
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

    pub(super) fn literal_snapshot(&self) -> io::Result<crate::watch::Snapshot> {
        let mut budget = 4 * 1024 * 1024;
        self.literals
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let bytes = read(path, budget)?;
                budget -= bytes.len();
                Ok((format!("site-{i}.rs"), bytes))
            })
            .collect()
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
        let edit = self
            .literal_snapshot()
            .map(|next| classify(&base.keys().cloned().collect(), base, &next));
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
