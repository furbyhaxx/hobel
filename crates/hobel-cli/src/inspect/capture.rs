//! Write live screenshots and bursts without retaining their pixel data in the result.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};

use super::{Client, base64, number};
use crate::CliError;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub(crate) fn crop_rect(crop: [f64; 4]) -> Result<[f64; 4], CliError> {
    let [_, _, w, h] = crop;
    if crop.iter().any(|&coord| !(coord as f32).is_finite()) || w as f32 <= 0.0 || h as f32 <= 0.0 {
        return Err(CliError::usage(
            "crop needs finite x,y,w,h with positive width and height",
        ));
    }
    Ok(crop)
}

pub(super) fn screenshot(
    client: &mut Client<'_>,
    out: &Path,
    crop: Option<[f64; 4]>,
) -> Result<Value, CliError> {
    let response = client.request(
        json!({"version":1,"type":"Screenshot","crop":crop}),
        "Screenshot",
    )?;
    save_png(out, &response)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Burst {
    pub out: PathBuf,
    pub frames: usize,
    pub cols: usize,
    pub gap: u32,
    pub duration_ms: u64,
    pub crop: Option<[f64; 4]>,
}

impl Burst {
    pub(crate) fn new(out: PathBuf) -> Self {
        Self {
            out,
            frames: 12,
            cols: 4,
            gap: 4,
            duration_ms: 1_000,
            crop: None,
        }
    }

    pub(super) fn run<T>(
        &self,
        client: &mut Client<'_>,
        drive: impl FnOnce(&mut Client<'_>) -> Result<T, CliError>,
    ) -> Result<(Value, T), CliError> {
        if client.burst_active {
            return Err(CliError::usage(
                "cannot start an inspector burst inside an active burst",
            ));
        }
        client.request(json!({"version":1,"type":"RecordBurst","enabled":true,"max_frames":self.frames,"crop":self.crop}), "Ack")?;
        client.burst_active = true;
        let driven = drive(client);
        if driven.is_ok() && self.duration_ms > 0 {
            std::thread::sleep(Duration::from_millis(self.duration_ms));
        }
        let stopped = client.request(
            json!({"version":1,"type":"RecordBurst","enabled":false}),
            "BurstStatus",
        );
        client.burst_active = false;
        let driven = driven?;
        let status = stopped?;
        let count = number(&status, "count")?;
        let dropped = number(&status, "dropped")?;
        if count > self.frames as u64 {
            return Err(CliError::new(
                "inspector returned more burst frames than requested",
            ));
        }
        let mut summary = self.save(client, count)?;
        summary["count"] = json!(count);
        summary["dropped"] = json!(dropped);
        if summary.get("frames").is_some() {
            save_json(&self.out.join("manifest.json"), &summary)?;
        }
        Ok((summary, driven))
    }

    fn save(&self, client: &mut Client<'_>, count: u64) -> Result<Value, CliError> {
        if self
            .out
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            let strip = client.request(
                json!({"version":1,"type":"GetBurstStrip","cols":self.cols,"gap":self.gap}),
                "Screenshot",
            )?;
            if number(&strip, "count")? != count {
                return Err(CliError::new(
                    "inspector burst strip count does not match the recorded burst",
                ));
            }
            return save_png(&self.out, &strip);
        }

        fs::create_dir_all(&self.out).map_err(|err| path_error(&self.out, err))?;
        let mut frames = Vec::with_capacity(count as usize);
        for index in 0..count {
            let mut response = client.request(
                json!({"version":1,"type":"GetBurstFrame","index":index}),
                "BurstFrame",
            )?;
            if number(&response, "index")? != index {
                return Err(CliError::new(
                    "inspector returned a different burst frame index",
                ));
            }
            let frame = response
                .get_mut("frame")
                .filter(|frame| frame.is_object())
                .ok_or_else(|| CliError::new("inspector burst frame is missing timing data"))?
                .take();
            let file = format!("frame_{index:04}.png");
            let mut info = save_png(&self.out.join(&file), &response)?;
            if let Some(fields) = info.as_object_mut() {
                fields.remove("path");
            }
            info["file"] = json!(file);
            info["index"] = json!(index);
            info["frame"] = frame;
            frames.push(info);
        }
        Ok(json!({"path":self.out,"frames":frames}))
    }
}

fn save_png(path: &Path, response: &Value) -> Result<Value, CliError> {
    let width = dimension(response, "width")?;
    let height = dimension(response, "height")?;
    let scale = response["scale"]
        .as_f64()
        .filter(|&scale| scale > 0.0 && (scale as f32).is_finite())
        .ok_or_else(|| CliError::new("inspector image has an invalid scale"))?;
    let encoded = response["png_base64"]
        .as_str()
        .ok_or_else(|| CliError::new("inspector image is missing PNG data"))?;
    let bytes = base64::decode(encoded)?;
    if !bytes.starts_with(PNG_SIGNATURE) {
        return Err(CliError::new(
            "inspector image does not have a PNG signature",
        ));
    }
    write_atomic(path, &bytes)?;
    Ok(json!({"path":path,"width":width,"height":height,"scale":scale,"bytes":bytes.len()}))
}

fn dimension(response: &Value, field: &str) -> Result<u32, CliError> {
    let value = number(response, field)?;
    u32::try_from(value)
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| CliError::new(format!("inspector image has an invalid {field}")))
}

pub(super) fn save_json(path: &Path, value: &Value) -> Result<(), CliError> {
    let mut bytes = serde_json::to_vec_pretty(value)
        .map_err(|_| CliError::new("failed to encode inspector output"))?;
    bytes.push(b'\n');
    write_atomic(path, &bytes)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|err| path_error(parent, err))?;
    let tmp = parent.join(format!(
        ".hobel-inspect-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(&tmp).map_err(|err| path_error(path, err))?;
    let result = file.write_all(bytes);
    drop(file);
    let result = result.and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp).ok();
    }
    result.map_err(|err| path_error(path, err))
}

fn path_error(path: &Path, err: io::Error) -> CliError {
    CliError::new(format!("{}: {err}", path.display()))
}
