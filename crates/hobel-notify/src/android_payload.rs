use crate::{ACTION, Action, Click, INPUT, Notification, TOKEN};

const QUIET_CHANNEL: &str = "hobel.notifications.silent";
const SOUND_CHANNEL: &str = "hobel.notifications.sound";
const MAX_ACTIONS: usize = 3;

pub(crate) fn channel(sound: bool) -> &'static str {
    if sound { SOUND_CHANNEL } else { QUIET_CHANNEL }
}

pub(crate) fn notification_id(id: &str) -> i32 {
    let hash = id.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    i32::from_ne_bytes(hash.to_ne_bytes())
}

pub(crate) fn pending_key(id: &str, slot: usize) -> String {
    // Intent extras are not part of PendingIntent identity. Slot zero is the body tap.
    format!("{slot}:{id}")
}

fn reserved(key: &str) -> bool {
    key == ACTION || key == TOKEN || key.starts_with(INPUT)
}

pub(crate) fn encode_info(n: &Notification) -> impl Iterator<Item = &str> + Clone {
    n.info
        .iter()
        .filter(|(key, _)| !reserved(key))
        .flat_map(|(key, value)| [key.as_str(), value.as_str()])
}

pub(crate) fn buttons(n: &Notification) -> impl Iterator<Item = (&str, &str)> {
    n.actions
        .iter()
        .filter_map(|action| match action {
            Action::Button { id, label } => Some((id.as_str(), label.as_str())),
            Action::Reply { .. } => None,
        })
        .take(MAX_ACTIONS)
}

pub(crate) fn decode_click(id: String, action: Option<String>, info: Vec<String>) -> Option<Click> {
    if !info.len().is_multiple_of(2) {
        return None;
    }
    let mut values = info.into_iter();
    let mut info = Vec::with_capacity(values.len() / 2 + usize::from(action.is_some()));
    while let Some(key) = values.next() {
        let value = values.next()?;
        if !reserved(&key) {
            info.push((key, value));
        }
    }
    if let Some(action) = action {
        info.push((ACTION.to_owned(), action));
    }
    Some(Click { id, info })
}

#[cfg(test)]
#[path = "android_payload_tests.rs"]
mod tests;
