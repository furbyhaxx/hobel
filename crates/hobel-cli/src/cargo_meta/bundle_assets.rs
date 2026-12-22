use super::*;
use std::io::{self, Read, Write};

fn io_error(err: io::Error) -> CliError {
    CliError::new(format!("Hobel asset staging failed: {err}"))
}

/// An invocation-private staging tree prevents concurrent builds from mixing resources.
pub(crate) struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn published_hashes(path: &Path) -> Result<Option<BTreeSet<String>>, CliError> {
    let bytes = match fs::read(path) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_error(e)),
    };
    let invalid = || CliError::new(format!("invalid asset manifest {}", path.display()));
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if value["version"] != 1 {
        return Err(invalid());
    }
    let hashes = value["blake3"]
        .as_object()
        .ok_or_else(invalid)?
        .values()
        .map(|v| {
            v.as_str()
                .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .map(str::to_owned)
                .ok_or_else(invalid)
        })
        .collect::<Result<_, _>>()?;
    Ok(Some(hashes))
}

impl Bundle {
    fn stage(&self) -> Result<Option<Stage>, CliError> {
        if self.assets.is_empty() {
            return Ok(None);
        }
        let rand = getrandom::u64()
            .map_err(|e| CliError::new(format!("cannot name asset staging directory: {e}")))?;
        let dir = std::env::temp_dir().join(format!("hobel-assets-{rand:016x}"));
        fs::create_dir(&dir).map_err(io_error)?;
        let stage = Stage(dir);
        let out = stage.0.join("hob-assets");
        fs::create_dir(&out).map_err(io_error)?;
        let mut entries = BTreeMap::new();
        let mut buf = vec![0u8; 65536];
        for (id, src) in &self.assets {
            let temp = stage.0.join("pending");
            let mut input = fs::File::open(src).map_err(io_error)?;
            let mut output = fs::File::create(&temp).map_err(io_error)?;
            let mut hasher = blake3::Hasher::new();
            loop {
                let n = input.read(&mut buf).map_err(io_error)?;
                if n == 0 {
                    break;
                }
                hasher.update(&buf[..n]);
                output.write_all(&buf[..n]).map_err(io_error)?;
            }
            drop(output);
            let hash = hasher.finalize().to_hex().to_string();
            let dest = out.join(&hash);
            if dest.exists() {
                fs::remove_file(temp).map_err(io_error)?;
            } else {
                fs::rename(temp, dest).map_err(io_error)?;
            }
            entries.insert(id, hash);
        }
        let data = serde_json::json!({"version":1,"blake3":entries});
        fs::write(out.join("manifest.json"), data.to_string()).map_err(io_error)?;
        Ok(Some(stage))
    }

    pub(crate) fn publish(&self, dir: &Path, package: &str) -> Result<(), CliError> {
        let dest = dir.join("hob-assets").join(package);
        let manifest = dest.join("manifest.json");
        let previous = published_hashes(&manifest)?;
        let mut obsolete = previous.clone().unwrap_or_default();
        if let Some(stage) = self.stage()? {
            let src = stage.0.join("hob-assets");
            fs::create_dir_all(&dest).map_err(io_error)?;
            let entries = fs::read_dir(&src).map_err(io_error)?;
            for entry in entries {
                let file = entry.map_err(io_error)?;
                if file.file_name() != "manifest.json" {
                    obsolete.remove(file.file_name().to_string_lossy().as_ref());
                    fs::copy(file.path(), dest.join(file.file_name())).map_err(io_error)?;
                }
            }
            fs::copy(src.join("manifest.json"), &manifest).map_err(io_error)?;
        } else if previous.is_some() {
            fs::remove_file(manifest).map_err(io_error)?;
        }
        for digest in obsolete {
            match fs::remove_file(dest.join(digest)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(io_error(e)),
                _ => {}
            }
        }
        Ok(())
    }

    /// Keep the stage alive until the child packager exits, including signing.
    pub(crate) fn append_args(&self, args: &mut Vec<String>) -> Result<Option<Stage>, CliError> {
        let stage = self.stage()?;
        if let Some(s) = &stage {
            args.extend(["--hob-assets".into(), s.0.to_string_lossy().into_owned()]);
        }
        if self.min_sdk > 0 {
            args.extend(["--hob-min-sdk".into(), self.min_sdk.to_string()]);
        }
        for name in &self.permissions {
            args.extend(["--permission".into(), name.clone()]);
        }
        for name in &self.denied {
            args.extend(["--hob-deny-permission".into(), name.clone()]);
        }
        for path in &self.kotlin {
            args.extend(["--kotlin-src".into(), path.to_string_lossy().into_owned()]);
        }
        for spec in self.gradle.values() {
            args.extend(["--hob-gradle".into(), spec.clone()]);
        }
        for source in &self.swift {
            args.extend(["--hob-swift".into(), source.to_string_lossy().into_owned()]);
        }
        for name in &self.frameworks {
            args.extend(["--hob-framework".into(), name.clone()]);
        }
        for (name, value) in &self.plist {
            args.extend(["--hob-plist".into(), name.clone(), value.clone()]);
        }
        Ok(stage)
    }
}
