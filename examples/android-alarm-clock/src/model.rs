use std::time::Duration;

use hobel::TextEdit;
use hobel::alarms::{AlarmClock, Entry, Tone, When};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sound {
    System,
    Bell,
    Silent,
}

impl Sound {
    pub(crate) fn tone(self) -> Tone {
        match self {
            Self::System => Tone::System,
            Self::Bell => Tone::Bundled("hobel_alarm_bell".into()),
            Self::Silent => Tone::Silent,
        }
    }
}

pub(crate) struct Draft {
    pub id: String,
    pub label: TextEdit,
    pub hour: TextEdit,
    pub minute: TextEdit,
    pub snooze: TextEdit,
    pub ring: TextEdit,
    pub days: u8,
    pub sound: Sound,
    pub vibrate: bool,
}

impl Draft {
    pub(crate) fn new(id: String) -> Self {
        Self {
            id,
            label: TextEdit::new("Alarm"),
            hour: TextEdit::new("07"),
            minute: TextEdit::new("00"),
            snooze: TextEdit::new("10"),
            ring: TextEdit::new("15"),
            days: 0,
            sound: Sound::System,
            vibrate: true,
        }
    }

    pub(crate) fn from_entry(entry: &Entry) -> Self {
        Self {
            id: entry.id.clone(),
            label: TextEdit::new(&entry.label),
            hour: TextEdit::new(format!("{:02}", entry.hour)),
            minute: TextEdit::new(format!("{:02}", entry.minute)),
            snooze: TextEdit::new(entry.snooze_minutes.to_string()),
            ring: TextEdit::new(entry.ring_minutes.to_string()),
            days: entry.days,
            sound: match &entry.tone {
                Tone::System => Sound::System,
                Tone::Silent => Sound::Silent,
                Tone::Bundled(_) => Sound::Bell,
            },
            vibrate: entry.vibrate,
        }
    }

    pub(crate) fn when(&self) -> Result<When, &'static str> {
        let hour = number(&self.hour, 0, 23).ok_or("Hour must be 0–23.")?;
        let minute = number(&self.minute, 0, 59).ok_or("Minute must be 0–59.")?;
        Ok(if self.days == 0 {
            When::once_local(hour, minute)
        } else {
            When::weekly_local(hour, minute, self.days)
        })
    }

    pub(crate) fn alarm(&self) -> Result<AlarmClock, &'static str> {
        let when = self.when()?;
        let label = self.label.text.trim();
        if label.is_empty() {
            return Err("Enter a label.");
        }
        if self.sound == Sound::Silent && !self.vibrate {
            return Err("Choose a sound or turn on vibration.");
        }
        let snooze = number(&self.snooze, 1, 60).ok_or("Snooze must be 1–60 minutes.")?;
        let ring = number(&self.ring, 1, 60).ok_or("Auto-silence must be 1–60 minutes.")?;
        Ok(AlarmClock::new(&self.id, when, label)
            .tone(self.sound.tone())
            .vibrate(self.vibrate)
            .snooze_for(Duration::from_secs(u64::from(snooze) * 60))
            .ring_for(Duration::from_secs(u64::from(ring) * 60)))
    }
}

fn number(edit: &TextEdit, min: u8, max: u8) -> Option<u8> {
    edit.text
        .trim()
        .parse::<u8>()
        .ok()
        .filter(|n| (min..=max).contains(n))
}
