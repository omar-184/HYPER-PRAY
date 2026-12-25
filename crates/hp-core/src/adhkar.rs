//! The adhkar said after each prayer, in order. The text is the adhkar
//! app's own, unchanged; a test holds it to that.

use std::sync::LazyLock;

use serde::Deserialize;

/// How a dhikr is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// In the panel's red.
    Red,
    /// In its green.
    Green,
    /// In its blue.
    Blue,
    /// A large red line with a green one below.
    Big,
    /// Quran: a title and verses.
    Aya,
}

/// One dhikr.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Dhikr {
    /// Its short name in the kept files.
    pub id: String,
    /// How it is written.
    pub kind: Kind,
    /// How often it is said after each prayer; 0 where it is not.
    pub n: [u32; 5],
    /// A surah's name.
    pub name: String,
    /// The words.
    pub text: String,
    /// The second line, or the verses after the basmala.
    pub more: String,
    /// A small line under the words.
    pub note: String,
    /// The panel's own remark on when and how often.
    pub label: String,
    /// How a surah begins, on the panel.
    pub first: String,
}

static ALL: LazyLock<Vec<Dhikr>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../data/adhkar.json")).unwrap_or_default());

/// Every dhikr, in the panel's order.
pub fn all() -> &'static [Dhikr] {
    &ALL
}

/// Those said after a prayer, in order.
pub fn after(prayer: usize) -> impl Iterator<Item = &'static Dhikr> {
    ALL.iter().filter(move |d| d.n[prayer] > 0)
}

/// The dhikr with this id.
pub fn find(id: &str) -> Option<&'static Dhikr> {
    ALL.iter().find(|d| d.id == id)
}
