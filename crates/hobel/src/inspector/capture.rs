//! Capture replies and bounded storage for rendered frame bursts.

use std::collections::BTreeMap;
use std::io::{self, Cursor, Write};
use std::sync::{Arc, Condvar, Mutex, mpsc::Sender};
use std::time::Duration;

use serde_json::Value;

use crate::frame::capture::DirectCaptureReply;
use crate::sync::lock_unpoisoned;
use crate::{CaptureError, FramePixels};

use super::protocol::{Crop, Image, Response};

const BYTE_LIMIT: usize = 16 * 1024 * 1024;
const IN_FLIGHT_LIMIT: usize = 2;
const IMAGE_ERROR: &str = "image exceeds 16 MiB response limit";
const WORKER: &str = "hobel-capture";

type Stream = Sender<Response>;
type Shared = Arc<(Mutex<BurstState>, Condvar)>;

struct Png {
    width: u32,
    height: u32,
    scale: f32,
    bytes: Box<[u8]>,
}

impl Png {
    fn encode(pixels: FramePixels) -> Result<Self, String> {
        let bytes = pixels.to_png().ok_or("could not encode capture PNG")?;
        Ok(Self {
            width: pixels.width,
            height: pixels.height,
            scale: pixels.scale,
            bytes: bytes.into_boxed_slice(),
        })
    }

    fn image(&self) -> Result<Image, String> {
        let encoded_len = self.bytes.len().div_ceil(3).saturating_mul(4);
        if encoded_len >= super::server::MAX_OUTPUT {
            return Err(IMAGE_ERROR.into());
        }
        Ok(Image {
            width: self.width,
            height: self.height,
            scale: self.scale,
            png_base64: base64(&self.bytes, encoded_len),
        })
    }
}

fn base64(bytes: &[u8], encoded_len: usize) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let digit = |i| char::from(DIGITS[i as usize]);
    let mut output = String::with_capacity(encoded_len);
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        output.push(digit(a >> 2));
        output.push(digit(((a & 3) << 4) | (b >> 4)));
        output.push(if chunk.len() >= 2 {
            digit(((b & 15) << 2) | (c >> 6))
        } else {
            '='
        });
        output.push(if chunk.len() == 3 { digit(c & 63) } else { '=' });
    }
    output
}

fn respond(reply: Stream, result: Result<Response, String>) {
    let _ = reply.send(result.unwrap_or_else(Response::Error)).ok();
}

fn worker(reply: Stream, job: impl FnOnce() -> Result<Response, String> + Send + 'static) {
    let worker_reply = reply.clone();
    if std::thread::Builder::new()
        .name(WORKER.into())
        .spawn(move || respond(worker_reply, job()))
        .is_err()
    {
        respond(reply, Err("could not start capture worker".into()));
    }
}

pub(super) fn screenshot(reply: Stream) -> DirectCaptureReply {
    Box::new(move |pixels| match pixels {
        Ok(pixels) => {
            let encode = move || {
                Png::encode(pixels)?
                    .image()
                    .map(|image| Response::Screenshot { image, count: None })
            };
            if std::thread::current().name() == Some(WORKER) {
                respond(reply, encode());
            } else {
                worker(reply, encode);
            }
        }
        Err(err) => respond(reply, Err(err.to_string())),
    })
}

#[derive(Default)]
pub(super) struct BurstRecorder(Option<Session>);

struct Session {
    client: u64,
    phase: Phase,
    shared: Shared,
}

enum Phase {
    Recording {
        crop: Crop,
        max_frames: usize,
        next_seq: u64,
    },
    Stopped,
}

#[derive(Default)]
struct BurstState {
    frames: BTreeMap<u64, Entry>,
    bytes: usize,
    in_flight: usize,
    dropped: usize,
    retired: bool,
}

#[derive(Default)]
struct Entry {
    png: Option<Arc<Png>>,
    frame: Option<Value>,
}

impl BurstRecorder {
    pub(super) fn start(&mut self, client: u64, max_frames: usize, crop: Crop) -> Response {
        if self
            .0
            .as_ref()
            .is_some_and(|session| session.client != client)
        {
            return Response::Error("another client owns the burst".into());
        }
        self.disconnect(client);
        self.0 = Some(Session {
            client,
            phase: Phase::Recording {
                crop,
                max_frames,
                next_seq: 0,
            },
            shared: Arc::default(),
        });
        Response::Ack
    }

    pub(super) fn recording(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|s| matches!(s.phase, Phase::Recording { .. }))
    }

    pub(super) fn disconnect(&mut self, client: u64) {
        if let Some(session) = self.0.take_if(|session| session.client == client) {
            let (state, ready) = &*session.shared;
            let mut state = lock_unpoisoned(state);
            state.retired = true;
            state.frames.clear();
            state.bytes = 0;
            ready.notify_all();
        }
    }

    pub(super) fn on_render(&mut self) -> Option<(u64, Crop, DirectCaptureReply)> {
        let session = self.0.as_mut()?;
        let Phase::Recording {
            crop,
            max_frames,
            next_seq,
        } = &mut session.phase
        else {
            return None;
        };
        let mut state = lock_unpoisoned(&session.shared.0);
        if state.frames.len() == *max_frames
            || state.in_flight == IN_FLIGHT_LIMIT
            || state.bytes == BYTE_LIMIT
        {
            state.dropped += 1;
            return None;
        }
        let seq = *next_seq;
        *next_seq += 1;
        state.in_flight += 1;
        state.frames.insert(seq, Entry::default());
        let shared = Arc::clone(&session.shared);
        let reply = Box::new(move |pixels: Result<FramePixels, CaptureError>| {
            let Ok(pixels) = pixels else {
                complete(&shared, seq, None);
                return;
            };
            if std::thread::current().name() == Some(WORKER) {
                finish_image(&shared, seq, pixels);
            } else {
                let job = Arc::clone(&shared);
                if std::thread::Builder::new()
                    .name(WORKER.into())
                    .spawn(move || finish_image(&job, seq, pixels))
                    .is_err()
                {
                    complete(&shared, seq, None);
                }
            }
        });
        Some((seq, *crop, reply))
    }

    pub(super) fn attach(&self, seq: u64, frame: Value) {
        if let Some(session) = &self.0 {
            let (state, ready) = &*session.shared;
            let mut state = lock_unpoisoned(state);
            if let Some(entry) = state.frames.get_mut(&seq) {
                entry.frame = Some(frame);
                ready.notify_all();
            }
        }
    }

    pub(super) fn stop(&mut self, client: u64, reply: Stream) {
        let Some(session) = &mut self.0 else {
            respond(
                reply,
                Ok(Response::BurstStatus {
                    count: 0,
                    dropped: 0,
                }),
            );
            return;
        };
        if session.client != client {
            respond(reply, Err("another client owns the burst".into()));
            return;
        }
        session.phase = Phase::Stopped;
        let shared = Arc::clone(&session.shared);
        worker(reply, move || {
            let (state, ready) = &*shared;
            let (mut state, _) = ready
                .wait_timeout_while(lock_unpoisoned(state), Duration::from_secs(5), |state| {
                    !state.retired && state.in_flight != 0
                })
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let count = state
                .frames
                .values()
                .filter(|f| f.png.is_some() && f.frame.is_some())
                .count();
            let incomplete = state.frames.len() - count;
            state
                .frames
                .retain(|_, f| f.png.is_some() && f.frame.is_some());
            state.bytes = state
                .frames
                .values()
                .filter_map(|f| f.png.as_ref())
                .map(|png| png.bytes.len())
                .sum();
            state.dropped += incomplete;
            Ok(Response::BurstStatus {
                count,
                dropped: state.dropped,
            })
        });
    }

    fn shared(&self, client: u64) -> Option<Shared> {
        self.0
            .as_ref()
            .filter(|session| session.client == client)
            .map(|session| Arc::clone(&session.shared))
    }

    pub(super) fn frame(&self, client: u64, index: usize, reply: Stream) {
        let shared = self.shared(client);
        worker(reply, move || {
            let (png, frame) = shared
                .and_then(|shared| {
                    lock_unpoisoned(&shared.0)
                        .frames
                        .values()
                        .filter_map(|entry| Some((entry.png.as_ref()?, entry.frame.as_ref()?)))
                        .nth(index)
                        .map(|(png, frame)| (Arc::clone(png), frame.clone()))
                })
                .ok_or("burst frame index out of range")?;
            Ok(Response::BurstFrame {
                index,
                image: png.image()?,
                frame,
            })
        });
    }

    pub(super) fn strip(&self, client: u64, cols: usize, gap: u32, reply: Stream) {
        let shared = self.shared(client);
        worker(reply, move || {
            let frames: Vec<_> = shared.map_or_else(Vec::new, |shared| {
                lock_unpoisoned(&shared.0)
                    .frames
                    .values()
                    .filter_map(|f| f.frame.as_ref().and(f.png.as_ref()).map(Arc::clone))
                    .collect()
            });
            if frames.is_empty() {
                return Err("no burst frames recorded".into());
            }
            let image = strip(&frames, cols, gap)?.image()?;
            Ok(Response::Screenshot {
                image,
                count: Some(frames.len()),
            })
        });
    }
}

fn finish_image(shared: &Shared, seq: u64, pixels: FramePixels) {
    let retired = lock_unpoisoned(&shared.0).retired;
    let png = if retired {
        None
    } else {
        Png::encode(pixels).ok()
    };
    complete(shared, seq, png);
}

fn complete(shared: &Shared, seq: u64, png: Option<Png>) {
    let (state, ready) = &**shared;
    let mut state = lock_unpoisoned(state);
    state.in_flight -= 1;
    if state.frames.contains_key(&seq) {
        if let Some(png) = png.filter(|png| png.bytes.len() <= BYTE_LIMIT - state.bytes) {
            state.bytes += png.bytes.len();
            if let Some(entry) = state.frames.get_mut(&seq) {
                entry.png = Some(Arc::new(png));
            }
        } else {
            state.frames.remove(&seq);
            state.dropped += 1;
        }
    }
    ready.notify_all();
}

fn strip(frames: &[Arc<Png>], cols: usize, gap: u32) -> Result<Png, String> {
    let (cols, gap) = (cols.min(frames.len()), gap as usize);
    let rows = frames.len().div_ceil(cols);
    let first = &frames[0];
    let cell_w = frames.iter().map(|f| f.width as usize).max().unwrap_or(0);
    let cell_h = frames.iter().map(|f| f.height as usize).max().unwrap_or(0);
    let limit = "burst strip is too large";
    let width = cell_w
        .checked_mul(cols)
        .and_then(|v| v.checked_add((cols - 1) * gap))
        .ok_or(limit)?;
    let height = cell_h
        .checked_mul(rows)
        .and_then(|v| v.checked_add((rows - 1) * gap))
        .ok_or(limit)?;
    let row_bytes = width.checked_mul(4).ok_or(limit)?;
    let (width, height) = (
        u32::try_from(width).map_err(|_| limit)?,
        u32::try_from(height).map_err(|_| limit)?,
    );
    let mut bytes = PngOutput(Vec::new());
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().map_err(|err| err.to_string())?;
    let mut stream = writer.stream_writer().map_err(|err| err.to_string())?;
    let mut row = vec![0; row_bytes];
    let gutter = [128u8, 128, 128, 255].repeat(width as usize);
    let mut readers = Vec::with_capacity(cols);
    for (band, tiles) in frames.chunks(cols).enumerate() {
        if band != 0 {
            for _ in 0..gap {
                stream.write_all(&gutter).map_err(|err| err.to_string())?;
            }
        }
        for frame in tiles {
            readers.push(png::Decoder::new(Cursor::new(&frame.bytes)).read_info().map_err(|err| err.to_string())?);
        }
        for y in 0..cell_h {
            row.copy_from_slice(&gutter);
            for (col, (frame, reader)) in tiles.iter().zip(&mut readers).enumerate() {
                if y < frame.height as usize {
                    let src = reader.next_row().map_err(|err| err.to_string())?.ok_or("truncated burst frame")?;
                    let x = col * (cell_w + gap) * 4;
                    row[x..x + src.data().len()].copy_from_slice(src.data());
                }
            }
            stream.write_all(&row).map_err(|err| err.to_string())?;
        }
        readers.clear();
    }
    stream.finish().map_err(|err| err.to_string())?;
    writer.finish().map_err(|err| err.to_string())?;
    Ok(Png {
        width,
        height,
        scale: first.scale,
        bytes: bytes.0.into_boxed_slice(),
    })
}

struct PngOutput(Vec<u8>);

impl Write for PngOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        const LIMIT: usize = (super::server::MAX_OUTPUT - 1) / 4 * 3;
        if bytes.len() > LIMIT - self.0.len() {
            return Err(io::Error::other(IMAGE_ERROR));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "capture_tests.rs"]
mod tests;
