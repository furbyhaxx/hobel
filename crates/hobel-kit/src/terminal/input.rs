use hobel::{Key, KeyEvent, Mods};

use super::TerminalModes;

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &[u8] = b"\x1b[201~";

/// Encode a key as terminal input. Empty output means the view does not handle that key.
pub fn encode_key(event: &KeyEvent, modes: TerminalModes) -> Vec<u8> {
    let mods = event.mods;
    if mods.logo || (mods.cmd && !mods.ctrl) {
        return Vec::new();
    }
    match &event.key {
        Key::Text(text) if mods.ctrl && !mods.alt => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(ch), None) => control(ch).into_iter().collect(),
                _ => Vec::new(),
            }
        }
        Key::Text(text) if mods.ctrl && mods.alt && !event.is_command_chord() => text.as_bytes().to_vec(),
        Key::Text(text) => prefix_alt(text.as_bytes(), mods.alt),
        Key::Command(ch) if mods.ctrl => control(*ch).map_or_else(Vec::new, |b| prefix_alt(&[b], mods.alt)),
        Key::Enter => prefix_alt(b"\r", mods.alt),
        Key::Backspace => prefix_alt(if mods.ctrl { b"\x08" } else { b"\x7f" }, mods.alt),
        Key::Tab if mods.shift => prefix_alt(b"\x1b[Z", mods.alt),
        Key::Tab => prefix_alt(b"\t", mods.alt),
        Key::Escape => prefix_alt(b"\x1b", mods.alt),
        Key::Up => cursor_key('A', mods, modes.app_cursor_keys),
        Key::Down => cursor_key('B', mods, modes.app_cursor_keys),
        Key::Right => cursor_key('C', mods, modes.app_cursor_keys),
        Key::Left => cursor_key('D', mods, modes.app_cursor_keys),
        Key::Home => cursor_key('H', mods, modes.app_cursor_keys),
        Key::End => cursor_key('F', mods, modes.app_cursor_keys),
        Key::Insert => numbered_key(2, mods),
        Key::Delete => numbered_key(3, mods),
        Key::PageUp => numbered_key(5, mods),
        Key::PageDown => numbered_key(6, mods),
        Key::Function(n @ 1..=24) => function(*n, mods),
        _ => Vec::new(),
    }
}

fn control(ch: char) -> Option<u8> {
    match ch.to_ascii_uppercase() {
        'A'..='Z' | '@' | '['..='_' => Some(ch.to_ascii_uppercase() as u8 & 0x1f),
        ' ' => Some(0),
        '?' => Some(0x7f),
        _ => None,
    }
}

fn prefix_alt(bytes: &[u8], alt: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + usize::from(alt));
    if alt && !bytes.is_empty() {
        out.push(0x1b);
    }
    out.extend_from_slice(bytes);
    out
}

fn modifier(mods: Mods) -> u8 {
    1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl)
}

fn cursor_key(final_byte: char, mods: Mods, application: bool) -> Vec<u8> {
    match modifier(mods) {
        1 => vec![0x1b, if application { b'O' } else { b'[' }, final_byte as u8],
        n => format!("\x1b[1;{n}{final_byte}").into_bytes(),
    }
}

fn numbered_key(number: u8, mods: Mods) -> Vec<u8> {
    match modifier(mods) {
        1 => format!("\x1b[{number}~").into_bytes(),
        n => format!("\x1b[{number};{n}~").into_bytes(),
    }
}

fn function(mut n: u8, mut mods: Mods) -> Vec<u8> {
    if n > 12 {
        n -= 12;
        mods.shift = true;
    }
    match n {
        1..=4 => cursor_key(char::from(b'P' + n - 1), mods, true),
        _ => numbered_key([15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)], mods),
    }
}

/// Encode paste input. In bracketed mode embedded end markers and escape initiators are
/// removed so untrusted clipboard text cannot terminate the paste early.
pub fn encode_paste(text: &str, modes: TerminalModes) -> Vec<u8> {
    if !modes.bracketed_paste {
        return text.as_bytes().to_vec();
    }
    let mut out = Vec::with_capacity(PASTE_START.len() + text.len() + PASTE_END.len());
    out.extend_from_slice(PASTE_START);
    let mut rest = text;
    while let Some(at) = rest.find(['\x1b', '\u{009b}']) {
        out.extend_from_slice(&rest.as_bytes()[..at]);
        rest = &rest[at..];
        rest = if let Some(after) = rest.strip_prefix("\x1b[201~").or_else(|| rest.strip_prefix("\u{009b}201~")) {
            after
        } else {
            rest.strip_prefix('\x1b').or_else(|| rest.strip_prefix('\u{009b}')).unwrap_or(rest)
        };
    }
    out.extend_from_slice(rest.as_bytes());
    out.extend_from_slice(PASTE_END);
    out
}

/// Encode a focus transition if the terminal program enabled focus reporting.
pub fn encode_focus(focused: bool, modes: TerminalModes) -> Vec<u8> {
    if modes.focus_events {
        vec![0x1b, b'[', if focused { b'I' } else { b'O' }]
    } else {
        Vec::new()
    }
}
