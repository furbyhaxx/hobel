use super::http_source::{parse_content_range_total, HttpMediaSource};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use symphonia::core::io::MediaSource as SymphoniaSource;

/// Spawns a loopback HTTP/1.1 server requiring `Authorization: Bearer secret-test-token`
/// and serving `206 Partial Content` for `Range: bytes=start-end`.
fn start_range_server(body: Vec<u8>) -> (String, Arc<AtomicUsize>, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let url = format!("http://127.0.0.1:{}/book.wav", addr.port());
    let authorized_reqs = Arc::new(AtomicUsize::new(0));
    let unauthorized_reqs = Arc::new(AtomicUsize::new(0));
    let auth_c = authorized_reqs.clone();
    let unauth_c = unauthorized_reqs.clone();

    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let body = body.clone();
            let auth_c = auth_c.clone();
            let unauth_c = unauth_c.clone();
            thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut req_line = String::new();
                    if reader.read_line(&mut req_line).unwrap_or(0) == 0 {
                        return;
                    }
                    let mut authorized = false;
                    let mut range = None;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        let trimmed = line.trim_end();
                        if trimmed.is_empty() {
                            break;
                        }
                        if let Some((name, value)) = trimmed.split_once(':') {
                            match name.trim().to_ascii_lowercase().as_str() {
                                "authorization" => {
                                    authorized = value.trim() == "Bearer secret-test-token";
                                }
                                "range" => {
                                    range = value.trim().strip_prefix("bytes=").map(str::to_owned);
                                }
                                _ => {}
                            }
                        }
                    }

                    if !authorized {
                        unauth_c.fetch_add(1, Ordering::SeqCst);
                        stream
                            .write_all(
                                b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            )
                            .ok();
                        return;
                    }
                    auth_c.fetch_add(1, Ordering::SeqCst);

                    let total = body.len();
                    let (start, end) = range
                        .and_then(|r| {
                            let (a, b) = r.split_once('-')?;
                            let a: usize = a.parse().ok()?;
                            let b: usize = b
                                .parse()
                                .ok()
                                .map_or(total - 1, |v: usize| v.min(total - 1));
                            (a <= b && a < total).then_some((a, b))
                        })
                        .unwrap_or((0, total - 1));
                    let slice = &body[start..=end];
                    let head = format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/wav\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {start}-{end}/{total}\r\nContent-Length: {}\r\n\r\n",
                        slice.len()
                    );
                    if stream.write_all(head.as_bytes()).is_err()
                        || stream.write_all(slice).is_err()
                    {
                        return;
                    }
                }
            });
        }
    });

    (url, authorized_reqs, unauthorized_reqs)
}

#[test]
fn parses_content_range_totals() {
    assert_eq!(
        parse_content_range_total("bytes 0-262143/1048576"),
        Some(1_048_576)
    );
    assert_eq!(parse_content_range_total("bytes 0-10/*"), None);
    assert_eq!(parse_content_range_total("invalid"), None);
}

#[test]
fn http_media_source_sends_custom_headers_and_seeks_across_ranges() {
    // 600 KiB payload (> 2 chunks of 256 KiB) with deterministic byte pattern.
    let total_len = 600 * 1024;
    let body: Vec<u8> = (0..total_len)
        .map(|i| ((i * 31 + 7) & 0xff) as u8)
        .collect();
    let (url, auth_reqs, unauth_reqs) = start_range_server(body.clone());

    // Without auth header -> 401 failure.
    let err = HttpMediaSource::open(&url, &[])
        .err()
        .expect("missing auth must fail");
    assert!(err.contains("401"), "unexpected error: {err}");
    assert_eq!(unauth_reqs.load(Ordering::SeqCst), 1);

    // With Authorization header -> opens, reads start, seeks to tail chunk, seeks back to cached chunk 0.
    let headers = vec![(
        "Authorization".to_owned(),
        "Bearer secret-test-token".to_owned(),
    )];
    let mut src = HttpMediaSource::open(&url, &headers).expect("authorized open must succeed");
    assert!(src.is_seekable());
    assert_eq!(src.byte_len(), Some(total_len as u64));
    assert_eq!(auth_reqs.load(Ordering::SeqCst), 1);

    let mut buf = [0u8; 64];
    src.read_exact(&mut buf).unwrap();
    assert_eq!(&buf[..], &body[..64]);
    // Chunk 0 was already fetched during open().
    assert_eq!(auth_reqs.load(Ordering::SeqCst), 1);

    // Seek near the end (chunk 2) -> triggers a 206 Range request.
    let tail_offset = total_len - 128;
    assert_eq!(
        src.seek(SeekFrom::Start(tail_offset as u64)).unwrap(),
        tail_offset as u64
    );
    let mut tail_buf = [0u8; 128];
    src.read_exact(&mut tail_buf).unwrap();
    assert_eq!(&tail_buf[..], &body[tail_offset..]);
    assert_eq!(auth_reqs.load(Ordering::SeqCst), 2);

    // Seek back into chunk 0 -> served from LRU cache with zero extra HTTP requests.
    assert_eq!(src.seek(SeekFrom::Start(1024)).unwrap(), 1024);
    let mut cached_buf = [0u8; 32];
    src.read_exact(&mut cached_buf).unwrap();
    assert_eq!(&cached_buf[..], &body[1024..1056]);
    assert_eq!(auth_reqs.load(Ordering::SeqCst), 2);
}
