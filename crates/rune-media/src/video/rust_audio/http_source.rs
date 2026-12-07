//! Seekable HTTP(S) `symphonia::core::io::MediaSource` with custom request headers and
//! Range-based chunk caching.
//!
//! Sends configured headers on every HTTP request without logging their values. When the server
//! supports `Range: bytes=start-end` (`206 Partial Content`), reads are served from a small LRU
//! cache of fixed-size chunks so probing MP4/M4B `moov` atoms and seeking inside multi-hour
//! audiobooks never downloads the entire file into RAM. If the server ignores `Range` and returns
//! `200 OK`, the source falls back to a bounded in-memory buffer.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::time::Duration;
use symphonia::core::io::MediaSource as SymphoniaSource;

/// Size of each Range-fetched chunk (256 KiB).
const CHUNK_SIZE: usize = 256 * 1024;
/// Maximum number of cached chunks per stream (16 * 256 KiB = 4 MiB).
const MAX_CACHED_CHUNKS: usize = 16;
/// Maximum size buffered in memory when a server does not support Range requests (64 MiB).
const MAX_FALLBACK_BYTES: usize = 64 * 1024 * 1024;
/// Per-request network timeout.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

struct CachedChunk {
    index: u64,
    data: Vec<u8>,
}

enum Mode {
    Range {
        total_len: u64,
        chunks: VecDeque<CachedChunk>,
    },
    Buffered {
        data: Vec<u8>,
    },
}

/// A `Read + Seek + symphonia::core::io::MediaSource` backed by HTTP(S) Range requests.
pub(crate) struct HttpMediaSource {
    agent: ureq::Agent,
    url: String,
    headers: Vec<(String, String)>,
    pos: u64,
    mode: Mode,
}

impl HttpMediaSource {
    /// Opens an HTTP(S) audio URL, sending `headers` on every request.
    ///
    /// Probes the first chunk via `Range: bytes=0-<CHUNK_SIZE-1>` so a single round-trip
    /// discovers both total length (from `Content-Range`) and the container header bytes.
    pub(crate) fn open(url: &str, headers: &[(String, String)]) -> Result<Self, String> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            .http_status_as_error(false)
            .build();
        let agent = ureq::Agent::new_with_config(config);

        let initial_end = (CHUNK_SIZE - 1) as u64;
        let mut req = agent.get(url);
        for (name, value) in headers {
            req = req.header(name.as_str(), value.as_str());
        }
        req = req.header("Range", format!("bytes=0-{initial_end}"));

        let mut resp = req
            .call()
            .map_err(|e| format!("HTTP request failed: {e}"))?;
        let status = resp.status().as_u16();

        if status == 206 {
            let content_range = resp
                .headers()
                .get("content-range")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let total_len = content_range.as_deref().and_then(parse_content_range_total);
            let mut first_chunk = Vec::with_capacity(CHUNK_SIZE);
            resp.body_mut()
                .as_reader()
                .take(CHUNK_SIZE as u64)
                .read_to_end(&mut first_chunk)
                .map_err(|e| format!("HTTP read failed: {e}"))?;
            let total_len = total_len.unwrap_or(first_chunk.len() as u64);
            let mut chunks = VecDeque::with_capacity(MAX_CACHED_CHUNKS);
            if !first_chunk.is_empty() {
                chunks.push_back(CachedChunk {
                    index: 0,
                    data: first_chunk,
                });
            }
            Ok(Self {
                agent,
                url: url.to_owned(),
                headers: headers.to_vec(),
                pos: 0,
                mode: Mode::Range { total_len, chunks },
            })
        } else if (200..300).contains(&status) {
            // Server ignored Range and returned the full representation; buffer up to the cap.
            let mut data = Vec::new();
            let mut limited = resp
                .body_mut()
                .as_reader()
                .take((MAX_FALLBACK_BYTES + 1) as u64);
            limited
                .read_to_end(&mut data)
                .map_err(|e| format!("HTTP read failed: {e}"))?;
            if data.len() > MAX_FALLBACK_BYTES {
                return Err(format!(
                    "server does not support HTTP Range requests and stream exceeds {} MiB",
                    MAX_FALLBACK_BYTES / (1024 * 1024)
                ));
            }
            Ok(Self {
                agent,
                url: url.to_owned(),
                headers: headers.to_vec(),
                pos: 0,
                mode: Mode::Buffered { data },
            })
        } else if status == 416 {
            // Empty resource or unsatisfiable range.
            Ok(Self {
                agent,
                url: url.to_owned(),
                headers: headers.to_vec(),
                pos: 0,
                mode: Mode::Buffered { data: Vec::new() },
            })
        } else {
            Err(format!("HTTP error {status}"))
        }
    }

    fn fetch_chunk(&mut self, index: u64, total_len: u64) -> io::Result<Vec<u8>> {
        let start = index.saturating_mul(CHUNK_SIZE as u64);
        if start >= total_len {
            return Ok(Vec::new());
        }
        let end = (start + CHUNK_SIZE as u64 - 1).min(total_len - 1);
        let mut req = self.agent.get(&self.url);
        for (name, value) in &self.headers {
            req = req.header(name.as_str(), value.as_str());
        }
        req = req.header("Range", format!("bytes={start}-{end}"));

        let mut resp = req
            .call()
            .map_err(|e| io::Error::other(format!("HTTP range request failed: {e}")))?;
        let status = resp.status().as_u16();
        if status != 206 && status != 200 {
            return Err(io::Error::other(format!("HTTP range error {status}")));
        }
        let expected = (end - start + 1) as usize;
        let mut data = Vec::with_capacity(expected);
        resp.body_mut()
            .as_reader()
            .take(expected as u64)
            .read_to_end(&mut data)?;
        Ok(data)
    }

    fn total_len(&self) -> u64 {
        match &self.mode {
            Mode::Range { total_len, .. } => *total_len,
            Mode::Buffered { data } => data.len() as u64,
        }
    }
}

impl Read for HttpMediaSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let total = self.total_len();
        if self.pos >= total {
            return Ok(0);
        }

        match &mut self.mode {
            Mode::Buffered { data } => {
                let start = self.pos as usize;
                let avail = data.len().saturating_sub(start);
                let n = avail.min(buf.len());
                buf[..n].copy_from_slice(&data[start..start + n]);
                self.pos += n as u64;
                Ok(n)
            }
            Mode::Range { total_len, chunks } => {
                let total_len = *total_len;
                let chunk_idx = self.pos / CHUNK_SIZE as u64;
                let offset_in_chunk = (self.pos % CHUNK_SIZE as u64) as usize;

                // Promote cached chunk to MRU if present.
                if let Some(pos) = chunks.iter().position(|c| c.index == chunk_idx)
                    && let Some(chunk) = chunks.remove(pos)
                {
                    let n = chunk.data.len().saturating_sub(offset_in_chunk).min(buf.len());
                    if n > 0 {
                        buf[..n].copy_from_slice(&chunk.data[offset_in_chunk..offset_in_chunk + n]);
                        self.pos += n as u64;
                    }
                    chunks.push_back(chunk);
                    return Ok(n);
                }

                // Cache miss: fetch chunk over HTTP Range.
                let data = self.fetch_chunk(chunk_idx, total_len)?;
                let Mode::Range { chunks, .. } = &mut self.mode else {
                    unreachable!();
                };
                if chunks.len() >= MAX_CACHED_CHUNKS {
                    chunks.pop_front();
                }
                let n = data.len().saturating_sub(offset_in_chunk).min(buf.len());
                if n > 0 {
                    buf[..n].copy_from_slice(&data[offset_in_chunk..offset_in_chunk + n]);
                    self.pos += n as u64;
                }
                chunks.push_back(CachedChunk {
                    index: chunk_idx,
                    data,
                });
                Ok(n)
            }
        }
    }
}

impl Seek for HttpMediaSource {
    fn seek(&mut self, style: SeekFrom) -> io::Result<u64> {
        let total = self.total_len();
        let next = match style {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::Current(delta) => self.pos.checked_add_signed(delta),
            SeekFrom::End(delta) => total.checked_add_signed(delta),
        }
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "seek before start of stream")
        })?;
        self.pos = next;
        Ok(self.pos)
    }
}

impl SymphoniaSource for HttpMediaSource {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.total_len())
    }
}

/// Parses the total byte length from an HTTP `Content-Range` header such as
/// `bytes 0-262143/10485760`.
pub(super) fn parse_content_range_total(header: &str) -> Option<u64> {
    let (_, total) = header.trim().rsplit_once('/')?;
    let total = total.trim();
    if total == "*" {
        return None;
    }
    total.parse::<u64>().ok()
}
