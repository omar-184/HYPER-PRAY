//! What the person chose, kept as one JSON file.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::cities;

/// How a time is announced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Call {
    /// The adhan.
    Adhan,
    /// A short sound.
    Tone,
    /// A notice with no sound.
    Notice,
    /// Nothing.
    Off,
}

/// A reminder before or after chosen times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reminder {
    /// What it says.
    pub name: String,
    /// Which of the six times, in the day's order, sunrise included.
    pub times: [bool; 6],
    /// Minutes from the time: before it when negative.
    pub minutes: i32,
    /// Which days, from Monday.
    pub days: [bool; 7],
    /// How it is announced.
    pub call: Call,
    /// Switched on.
    pub on: bool,
}

impl Default for Reminder {
    fn default() -> Self {
        Reminder {
            name: String::new(),
            times: [false; 6],
            minutes: -15,
            days: [true; 7],
            call: Call::Tone,
            on: true,
        }
    }
}

/// When the phone is silent around one prayer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quiet {
    /// Switched on for this prayer.
    pub on: bool,
    /// Minutes from the adhan to the start: before it when negative.
    pub start: i32,
    /// How long it lasts, in minutes.
    pub minutes: i32,
}

impl Default for Quiet {
    fn default() -> Self {
        Quiet {
            on: true,
            start: 0,
            minutes: 45,
        }
    }
}

/// The colours of the screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// The sky at the prayer's time.
    #[default]
    Sky,
    /// A plain page.
    Paper,
    /// The mosque panel's colours.
    Panel,
}

/// Everything the person can change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The city's id.
    pub city: String,
    /// Minutes each prayer is moved by.
    pub adjust: [i32; 5],
    /// Days the Hijri date is moved by.
    pub hijri: i32,
    /// How each prayer is announced.
    pub calls: [Call; 5],
    /// The name of the person's own adhan recording. The app keeps a copy of
    /// it beside the settings, as [`ADHAN`].
    pub adhan: Option<String>,
    /// Reminders.
    pub reminders: Vec<Reminder>,
    /// Silence during prayers: off until the person asks for it.
    pub quiet_on: bool,
    /// Vibrate instead of full silence.
    pub quiet_vibrate: bool,
    /// Each prayer's silence.
    pub quiet: [Quiet; 5],
    /// The Friday prayer's.
    pub quiet_friday: Quiet,
    /// Turning the phone face down ends the adhan.
    pub flip: bool,
    /// The time left to the next prayer stays in the phone's notifications.
    pub bar: bool,
    /// A notice on the evening before an occasion.
    pub eve_occasions: bool,
    /// And before a day it is good to fast.
    pub eve_fasts: bool,
    /// New versions are fetched and installed without asking.
    pub update: bool,
    /// The colours of the screens.
    pub look: Look,
    /// A short vibration with every count.
    pub buzz: bool,
    /// How the adhkar are counted has been shown.
    pub shown: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            city: cities::DEFAULT.to_owned(),
            adjust: [0; 5],
            hijri: 0,
            calls: [Call::Adhan; 5],
            adhan: None,
            reminders: Vec::new(),
            quiet_on: false,
            quiet_vibrate: false,
            quiet: [Quiet::default(); 5],
            quiet_friday: Quiet {
                minutes: 90,
                ..Quiet::default()
            },
            flip: true,
            bar: true,
            eve_occasions: false,
            eve_fasts: false,
            update: true,
            look: Look::Sky,
            buzz: true,
            shown: false,
        }
    }
}

/// The file that holds the person's own adhan recording.
pub const ADHAN: &str = "adhan.sound";

fn file(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

impl Settings {
    /// Brings every number back inside what the app allows.
    pub fn tidy(mut self) -> Settings {
        for a in &mut self.adjust {
            *a = (*a).clamp(-60, 60);
        }
        self.hijri = self.hijri.clamp(-2, 2);
        for r in &mut self.reminders {
            r.minutes = r.minutes.clamp(-180, 180);
        }
        for q in self.quiet.iter_mut().chain([&mut self.quiet_friday]) {
            q.start = q.start.clamp(-60, 60);
            q.minutes = q.minutes.clamp(5, 180);
        }
        self
    }

    /// Whether anything was ever chosen here.
    pub fn kept(dir: &Path) -> bool {
        file(dir).exists()
    }

    /// Reads the settings kept in `dir`. A file that cannot be understood is
    /// put aside, not overwritten, and the app starts with its own choices.
    pub fn load(dir: &Path) -> Settings {
        let Ok(text) = fs::read_to_string(file(dir)) else {
            return Settings::default();
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(found) => found.tidy(),
            Err(_) => {
                let _ = fs::rename(file(dir), dir.join("settings.damaged.json"));
                Settings::default()
            }
        }
    }

    /// Keeps the settings in `dir`: written beside the old file first, so
    /// that a phone switched off half way loses nothing.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let new = dir.join("settings.new.json");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(new, file(dir))
    }
}
