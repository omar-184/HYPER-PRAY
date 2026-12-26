//! Which prayers' adhkar were said. Each mark remembers when it last
//! changed, so two devices that were apart can be brought together.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};
use std::{fs, io};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

/// A clock this far ahead is wrong, and must not win for ever.
const AHEAD: i64 = 24 * 60 * 60_000;

/// One prayer's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Mark {
    /// When it last changed, in milliseconds since 1970.
    pub at: i64,
    /// Said, or not after all.
    pub done: bool,
}

/// Every mark, by day and prayer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Marks(BTreeMap<String, Mark>);

fn key(day: Date, prayer: usize) -> String {
    format!("{day}/{prayer}")
}

fn is_key(key: &str) -> bool {
    key.split_once('/').is_some_and(|(day, prayer)| {
        day.len() == 10
            && day.parse::<Date>().is_ok()
            && matches!(prayer, "0" | "1" | "2" | "3" | "4")
    })
}

impl Marks {
    /// Whether this prayer's adhkar were said.
    pub fn done(&self, day: Date, prayer: usize) -> bool {
        self.0.get(&key(day, prayer)).is_some_and(|m| m.done)
    }

    /// Changes a mark. A change always counts as newer than what it
    /// changes, even when the clock went back.
    pub fn set(&mut self, day: Date, prayer: usize, done: bool, now: i64) {
        let old = self.0.get(&key(day, prayer)).map_or(i64::MIN, |m| m.at);
        let at = now.max(old.saturating_add(1));
        self.0.insert(key(day, prayer), Mark { at, done });
    }

    /// Takes over every mark that changed later on the other device. In any
    /// order, and however often, both end with the same marks.
    pub fn merge(&mut self, other: &Marks, now: i64) {
        for (key, mark) in &other.0 {
            if !is_key(key) || mark.at > now.saturating_add(AHEAD) {
                continue;
            }
            let mine = self.0.entry(key.clone()).or_insert(*mark);
            // Changed at the same moment: said wins.
            *mine = (*mine).max(*mark);
        }
    }

    /// Reads the marks kept in `dir`. None were kept when there is no file;
    /// a file that cannot be understood is an error, never overwritten.
    pub fn load(dir: &Path) -> io::Result<Marks> {
        match fs::read(dir.join("marks.json")) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Marks::default()),
            Err(e) => Err(e),
        }
    }

    fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let new = dir.join("marks.new.json");
        fs::write(&new, serde_json::to_vec(self)?)?;
        fs::rename(new, dir.join("marks.json"))
    }
}

/// Changes the marks kept in `dir`, one change at a time, and gives back
/// what they are now.
pub fn update(dir: &Path, change: impl FnOnce(&mut Marks)) -> io::Result<Marks> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    let mut marks = Marks::load(dir)?;
    let before = marks.clone();
    change(&mut marks);
    if marks != before {
        marks.save(dir)?;
    }
    Ok(marks)
}
