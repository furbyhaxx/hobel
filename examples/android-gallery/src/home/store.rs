use std::io::{self, Read, Write};
use std::path::Path;

use super::{SAMPLE, Session};

const LIMIT: u64 = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub signed_in: bool,
    pub sessions: Vec<Session>,
    pub recents: Vec<&'static str>,
}

impl Snapshot {
    pub fn fresh() -> Self {
        Self {
            signed_in: true,
            sessions: SAMPLE
                .iter()
                .map(|&(id, title)| Session {
                    id,
                    title: title.into(),
                })
                .collect(),
            recents: SAMPLE.iter().map(|&(id, _)| id).collect(),
        }
    }

    fn encode(&self) -> String {
        let mut text = format!(
            "hobel-home-1\n{}\n{} {}\n",
            if self.signed_in { "in" } else { "out" },
            self.sessions.len(),
            self.recents.len(),
        );
        for session in &self.sessions {
            text.push_str("session ");
            text.push_str(session.id);
            text.push(' ');
            for b in session.title.as_bytes() {
                use std::fmt::Write;
                write!(text, "{b:02x}").expect("writing to a string");
            }
            text.push('\n');
        }
        for id in &self.recents {
            text.push_str("recent ");
            text.push_str(id);
            text.push('\n');
        }
        use std::fmt::Write;
        let checksum = checksum(text.as_bytes());
        writeln!(text, "checksum {checksum:016x}").expect("writing to a string");
        text
    }

    fn decode(text: &str) -> Option<Self> {
        let (body, checksum_line) = text.rsplit_once("checksum ")?;
        let checksum_line = checksum_line.strip_suffix('\n')?;
        if checksum_line.len() != 16
            || u64::from_str_radix(checksum_line, 16).ok()? != checksum(body.as_bytes())
        {
            return None;
        }
        let mut lines = body.lines();
        if lines.next()? != "hobel-home-1" {
            return None;
        }
        let signed_in = match lines.next()? {
            "in" => true,
            "out" => false,
            _ => return None,
        };
        let (sessions_count, recents_count) = lines.next()?.split_once(' ')?;
        let sessions_count = sessions_count.parse::<usize>().ok()?;
        let recents_count = recents_count.parse::<usize>().ok()?;
        if sessions_count > SAMPLE.len() || recents_count > SAMPLE.len() {
            return None;
        }
        let mut sessions: Vec<Session> = Vec::new();
        let mut recents = Vec::new();
        for line in lines {
            if let Some(value) = line.strip_prefix("session ") {
                let (id, title) = value.split_once(' ')?;
                let id = known_id(id)?;
                if sessions.iter().any(|s| s.id == id) || title.len() > 512 || title.len() % 2 != 0
                {
                    return None;
                }
                let bytes = title
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|pair| {
                        let digit = |c: u8| match c {
                            b'0'..=b'9' => Some(c - b'0'),
                            b'a'..=b'f' => Some(c - b'a' + 10),
                            _ => None,
                        };
                        Some(digit(pair[0])? * 16 + digit(pair[1])?)
                    })
                    .collect::<Option<Vec<u8>>>()?;
                let title = String::from_utf8(bytes).ok()?;
                if title.trim().is_empty() {
                    return None;
                }
                sessions.push(Session { id, title });
            } else if let Some(id) = line.strip_prefix("recent ") {
                let id = known_id(id)?;
                if recents.contains(&id) {
                    return None;
                }
                recents.push(id);
            } else {
                return None;
            }
        }
        if sessions.len() != sessions_count
            || recents.len() != recents_count
            || recents
                .iter()
                .any(|id| !sessions.iter().any(|s| s.id == *id))
        {
            return None;
        }
        Some(Self {
            signed_in,
            sessions,
            recents,
        })
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

fn known_id(id: &str) -> Option<&'static str> {
    SAMPLE
        .iter()
        .find_map(|&(known, _)| (known == id).then_some(known))
}

pub(super) fn load(path: &Path) -> Result<Snapshot, String> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let fresh = Snapshot::fresh();
            save(path, &fresh)?;
            return Ok(fresh);
        }
        Err(e) => return Err(format!("Cannot open home account: {e}")),
    };
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Cannot read home account: {e}"))?;
    if bytes.len() as u64 > LIMIT {
        return Err("Home account is too large; access is locked.".into());
    }
    let snapshot = std::str::from_utf8(&bytes).ok().and_then(Snapshot::decode);
    snapshot.ok_or_else(|| "Home account is damaged; access is locked.".into())
}

pub(super) fn save(path: &Path, snapshot: &Snapshot) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or("Home account has no storage directory")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create home storage: {e}"))?;
    let temp = path.with_extension("tmp");
    let result = (|| -> io::Result<()> {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(snapshot.encode().as_bytes())?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)?;
        #[cfg(unix)]
        std::fs::File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp).ok();
    }
    result.map_err(|e| format!("Cannot save home account: {e}"))
}
