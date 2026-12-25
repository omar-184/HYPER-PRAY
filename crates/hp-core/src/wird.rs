//! Where the person is in the adhkar of each of the day's prayers. The same
//! behaviour as the adhkar app: a tap counts, a swipe passes on, and nobody
//! is pulled away in the middle.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::{fs, io};

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::adhkar;

/// The closing page's place, after the last dhikr.
pub const END: &str = "end";
/// Someone who counted this recently is still at it.
const STILL: i64 = 15 * 60_000;

/// The place in one prayer's adhkar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// The dhikr on the screen, or [`END`].
    pub at: String,
    /// How often each was said.
    pub said: BTreeMap<String, u32>,
    /// Those passed over by a swipe: read, but not counted.
    pub passed: BTreeSet<String>,
    /// Begun again on purpose.
    pub again: bool,
    /// The place before that, to go back to.
    pub old: Option<Box<Place>>,
}

impl Place {
    fn fresh(prayer: usize) -> Place {
        Place {
            at: first(prayer),
            ..Place::default()
        }
    }

    fn untouched(&self) -> bool {
        self.said.values().all(|n| *n == 0) && self.passed.is_empty()
    }

    /// Something was said, passed or begun again.
    pub fn begun(&self) -> bool {
        self.again || !self.untouched()
    }
}

fn first(prayer: usize) -> String {
    adhkar::after(prayer)
        .next()
        .map_or_else(|| END.to_owned(), |d| d.id.clone())
}

fn need(id: &str, prayer: usize) -> u32 {
    adhkar::find(id).map_or(0, |d| d.n[prayer])
}

/// What a tap did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    /// Counted one, with more to say.
    Counted,
    /// Counted the last one.
    Finished,
    /// It had been said already: moved on.
    Onward,
    /// The closing page has nothing to count.
    Nothing,
}

/// What taking one back did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undo {
    /// One less.
    Less,
    /// Came back from beginning again.
    Back,
    /// The prayer's mark is to be taken off.
    Unmark,
    /// There was nothing to take back.
    Nothing,
}

/// What coming to the app did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    /// The same prayer as before.
    Same,
    /// Another prayer is on the screen now.
    Moved,
    /// The person is in the middle: only tell that a time has come.
    Tell,
}

/// The day's places.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wird {
    /// The civil day they belong to.
    pub day: Option<Date>,
    /// The prayer on the screen.
    pub prayer: usize,
    places: [Option<Place>; 5],
    touched: i64,
}

impl Wird {
    /// The place in the prayer on the screen.
    pub fn place(&mut self) -> &mut Place {
        let p = self.prayer;
        self.places[p].get_or_insert_with(|| Place::fresh(p))
    }

    /// Whether anything was done in a prayer's adhkar.
    pub fn begun(&self, prayer: usize) -> bool {
        self.places[prayer].as_ref().is_some_and(Place::begun)
    }

    /// How often this dhikr was said.
    pub fn said(&self, id: &str) -> u32 {
        self.places[self.prayer]
            .as_ref()
            .and_then(|p| p.said.get(id).copied())
            .unwrap_or(0)
    }

    /// Whether it was said as often as it should be, or passed.
    pub fn is_read(&self, id: &str) -> bool {
        self.said(id) >= need(id, self.prayer)
            || self.places[self.prayer]
                .as_ref()
                .is_some_and(|p| p.passed.contains(id))
    }

    /// Those not read yet, in order.
    pub fn unread(&self) -> Vec<&'static str> {
        adhkar::after(self.prayer)
            .map(|d| d.id.as_str())
            .filter(|id| !self.is_read(id))
            .collect()
    }

    /// How much of a prayer's adhkar is read, from 0 to 1.
    pub fn part(&self, prayer: usize) -> f32 {
        let Some(place) = &self.places[prayer] else {
            return 0.0;
        };
        let (mut sum, mut all) = (0.0, 0.0);
        for d in adhkar::after(prayer) {
            all += 1.0;
            sum += if place.passed.contains(&d.id) {
                1.0
            } else {
                let said = place.said.get(&d.id).copied().unwrap_or(0);
                (said as f32 / d.n[prayer] as f32).min(1.0)
            };
        }
        sum / all
    }

    /// The page after this one, or before it.
    pub fn beside(&mut self, forward: bool) -> Option<String> {
        let at = self.place().at.clone();
        let list: Vec<&str> = adhkar::after(self.prayer).map(|d| d.id.as_str()).collect();
        let k = list.iter().position(|id| *id == at).unwrap_or(list.len());
        if forward {
            (k < list.len()).then(|| list.get(k + 1).map_or(END, |id| id).to_owned())
        } else {
            k.checked_sub(1).map(|k| list[k].to_owned())
        }
    }

    /// Counts one.
    pub fn tap(&mut self, now: i64) -> Tap {
        let id = self.place().at.clone();
        let n = need(&id, self.prayer);
        if n == 0 {
            return Tap::Nothing;
        }
        self.touched = now;
        let place = self.place();
        let said = place.said.entry(id.clone()).or_insert(0);
        if *said >= n {
            self.onward();
            return Tap::Onward;
        }
        *said += 1;
        let done = *said == n;
        place.passed.remove(&id);
        if done { Tap::Finished } else { Tap::Counted }
    }

    /// Goes to the next dhikr not read yet, or the closing page.
    pub fn onward(&mut self) {
        let at = self.place().at.clone();
        let next = adhkar::after(self.prayer)
            .map(|d| d.id.as_str())
            .skip_while(|id| *id != at)
            .skip(1)
            .find(|id| !self.is_read(id))
            .unwrap_or(END);
        self.place().at = next.to_owned();
    }

    /// Turns the page forward, which says that this one was read; what was
    /// counted stays as it is.
    pub fn forward(&mut self, now: i64) -> bool {
        let Some(to) = self.beside(true) else {
            return false;
        };
        let id = self.place().at.clone();
        let (n, said) = (need(&id, self.prayer), self.said(&id));
        self.touched = now;
        let place = self.place();
        if n == 1 {
            place.said.insert(id, 1);
        } else if said < n {
            place.passed.insert(id);
        }
        place.at = to;
        true
    }

    /// Turns the page back.
    pub fn backward(&mut self, now: i64) -> bool {
        let Some(to) = self.beside(false) else {
            return false;
        };
        self.touched = now;
        self.place().at = to;
        true
    }

    /// Whether there is anything to take back.
    pub fn can_undo(&mut self, marked: bool) -> bool {
        let at = self.place().at.clone();
        if at == END {
            return marked;
        }
        self.said(&at) > 0 || (self.place().old.is_some() && self.place().untouched())
    }

    /// Takes one back.
    pub fn undo(&mut self, marked: bool, now: i64) -> Undo {
        if !self.can_undo(marked) {
            return Undo::Nothing;
        }
        self.touched = now;
        let at = self.place().at.clone();
        if at == END {
            if let Some(last) = adhkar::after(self.prayer).last() {
                self.place().at = last.id.clone();
            }
            return Undo::Unmark;
        }
        let p = self.prayer;
        let place = self.place();
        if let Some(said) = place.said.get_mut(&at).filter(|n| **n > 0) {
            *said -= 1;
            place.passed.remove(&at);
            return Undo::Less;
        }
        self.places[p] = place.old.take().map(|old| *old);
        Undo::Back
    }

    /// Begins this prayer's adhkar again. Can be taken back.
    pub fn restart(&mut self) {
        let mut was = std::mem::take(self.place());
        was.old = None;
        self.places[self.prayer] = Some(Place {
            again: true,
            old: Some(Box::new(was)),
            ..Place::fresh(self.prayer)
        });
    }

    /// Everything left counts as read.
    pub fn finish(&mut self) {
        for id in self.unread() {
            if need(id, self.prayer) == 1 {
                self.place().said.insert(id.to_owned(), 1);
            } else {
                self.place().passed.insert(id.to_owned());
            }
        }
        self.place().at = END.to_owned();
    }

    /// Goes to the first one not read.
    pub fn rest(&mut self) {
        if let Some(id) = self.unread().first() {
            self.place().at = (*id).to_owned();
        }
    }

    /// Opens a dhikr from the panel; one that was read starts afresh.
    pub fn open(&mut self, id: &str) {
        if need(id, self.prayer) == 0 || self.place().at == id {
            return;
        }
        if self.is_read(id) {
            self.place().said.remove(id);
            self.place().passed.remove(id);
        }
        self.place().at = id.to_owned();
    }

    /// Shows a prayer; a finished one opens on its closing page.
    pub fn pick(&mut self, prayer: usize, marked: bool) {
        self.prayer = prayer.min(4);
        if marked && !self.place().begun() {
            self.place().at = END.to_owned();
        }
    }

    /// Keeps the page in step with a mark changed by hand or on another
    /// device.
    pub fn follow(&mut self, prayer: usize, marked: bool) {
        let place = self.places[prayer].get_or_insert_with(|| Place::fresh(prayer));
        if marked && !place.begun() {
            place.at = END.to_owned();
        } else if !marked && place.at == END {
            *place = Place::fresh(prayer);
        }
    }

    /// The app is opened, or a prayer's time comes: shows the prayer whose
    /// time it is, unless the person is in the middle of another's and has
    /// not asked to be taken there.
    pub fn arrive(
        &mut self,
        day: Date,
        prayer: usize,
        marked: bool,
        asked: bool,
        now: i64,
    ) -> Arrival {
        let same = self.day == Some(day) && self.prayer == prayer;
        let middle = self.day.is_some()
            && self.begun(self.prayer)
            && self.place().at != END
            && now.saturating_sub(self.touched) < STILL;
        if !same && middle && !asked {
            return Arrival::Tell;
        }
        if self.day != Some(day) {
            self.places = Default::default();
        }
        self.day = Some(day);
        self.pick(prayer, marked);
        let p = self.prayer;
        if self.place().at != END && need(&self.place().at.clone(), p) == 0 {
            self.place().at = first(p);
        }
        if same { Arrival::Same } else { Arrival::Moved }
    }

    /// Reads the places kept in `dir`. They are a day's worth at most, so a
    /// file that cannot be read only starts the day afresh.
    pub fn load(dir: &Path) -> Wird {
        let mut wird: Wird = fs::read(dir.join("wird.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        wird.prayer = wird.prayer.min(4);
        wird
    }

    /// Keeps them.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let new = dir.join("wird.new.json");
        fs::create_dir_all(dir)?;
        fs::write(&new, serde_json::to_vec(self)?)?;
        fs::rename(new, dir.join("wird.json"))
    }
}
