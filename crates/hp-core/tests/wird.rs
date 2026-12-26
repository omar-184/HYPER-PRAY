//! The adhkar and the way through them.

/// The text as it was taken from the adhkar app, checked there letter by
/// letter. If this fails, the text was changed.
const TEXT: &str = "af72b584503595e2f9cf4ddc7b84d5dd71f2d032d9303de36bec59721ef7baa8";

use hp_core::adhkar;
use hp_core::wird::{Arrival, END, Tap, Undo, Wird};
use jiff::civil::{Date, date};
use sha2::{Digest, Sha256};

const DAY: Date = date(2026, 12, 26);

fn at(prayer: usize) -> Wird {
    let mut w = Wird::default();
    assert_eq!(w.arrive(DAY, prayer, false, false, 0), Arrival::Moved);
    w
}

fn say_all(w: &mut Wird) -> u32 {
    let mut taps = 0;
    while w.place().at != END {
        match w.tap(0) {
            Tap::Finished => {
                taps += 1;
                w.onward();
            }
            Tap::Counted => taps += 1,
            other => panic!("{other:?}"),
        }
    }
    taps
}

#[test]
fn the_text_is_unchanged() {
    let sum = Sha256::digest(include_bytes!("../data/adhkar.json"));
    let sum: String = sum.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(sum, TEXT);
    assert_eq!(adhkar::all().len(), 17);
}

#[test]
fn each_prayer_has_its_own_counts() {
    // Fajr and Maghrib have the ten tahlils and the surahs three times;
    // Fajr has one dhikr three times that the others have once.
    let taps = [0, 1, 2, 3, 4].map(|p| say_all(&mut at(p)));
    assert_eq!(taps, [136, 118, 118, 134, 118]);
    assert_eq!(adhkar::after(0).count(), 17);
    assert_eq!(adhkar::after(1).count(), 16);
}

#[test]
fn saying_all_leaves_nothing_unread() {
    let mut w = at(0);
    say_all(&mut w);
    assert!(w.unread().is_empty());
    assert!((w.part(0) - 1.0).abs() < 1e-5);
}

#[test]
fn a_swipe_passes_and_keeps_the_count() {
    let mut w = at(1);
    w.tap(0);
    assert!(w.forward(0));
    assert_eq!(w.place().at, "salam");
    assert!(w.is_read("istighfar") && w.said("istighfar") == 1);
    assert!(w.backward(0));
    assert!(!w.backward(0), "nothing before the first");
    // Counting it again takes it out of those passed over.
    w.tap(0);
    assert!(!w.is_read("istighfar"));
    assert_eq!(w.tap(0), Tap::Finished);
}

#[test]
fn one_back_at_a_time() {
    let mut w = at(1);
    assert_eq!(w.undo(false, 0), Undo::Nothing);
    w.tap(0);
    w.tap(0);
    assert_eq!(w.undo(false, 0), Undo::Less);
    assert_eq!(w.said("istighfar"), 1);
    say_all(&mut w);
    assert_eq!(w.undo(true, 0), Undo::Unmark);
    assert_eq!(w.place().at, "nas");
}

#[test]
fn beginning_again_can_be_taken_back() {
    let mut w = at(2);
    w.forward(0);
    w.forward(0);
    let was = w.clone();
    w.restart();
    assert_eq!(w.place().at, "istighfar");
    assert_eq!(w.undo(false, 0), Undo::Back);
    assert_eq!(w.place(), was.clone().place());
}

#[test]
fn nobody_is_pulled_away_in_the_middle() {
    let mut w = at(1);
    w.tap(1_000);
    assert_eq!(w.arrive(DAY, 2, false, false, 60_000), Arrival::Tell);
    assert_eq!(w.prayer, 1);
    assert_eq!(w.arrive(DAY, 2, false, true, 60_000), Arrival::Moved);
    assert_eq!(w.prayer, 2);
    // Left alone for long, the app moves on by itself.
    let mut w = at(1);
    w.tap(1_000);
    assert_eq!(w.arrive(DAY, 2, false, false, 3_600_000), Arrival::Moved);
}

#[test]
fn a_new_day_starts_afresh_and_a_marked_prayer_opens_at_its_end() {
    let mut w = at(4);
    say_all(&mut w);
    let next = DAY.tomorrow().unwrap();
    assert_eq!(w.arrive(next, 0, false, false, 0), Arrival::Moved);
    assert_eq!(w.part(4), 0.0);
    w.pick(3, true);
    assert_eq!(w.place().at, END);
    w.follow(3, false);
    assert_eq!(w.place().at, "istighfar");
}

#[test]
fn all_at_once_and_what_is_left() {
    let mut w = at(1);
    w.tap(0);
    w.place().at = END.into();
    w.rest();
    assert_eq!(w.place().at, "istighfar");
    w.finish();
    assert!(w.unread().is_empty() && w.place().at == END);
}

#[test]
fn places_are_kept() {
    let dir = std::env::temp_dir().join(format!("hp-wird-{}", std::process::id()));
    let mut w = at(3);
    w.tap(5);
    w.save(&dir).unwrap();
    assert_eq!(Wird::load(&dir), w);
    std::fs::write(dir.join("wird.json"), "{").unwrap();
    assert_eq!(Wird::load(&dir), Wird::default());
    std::fs::remove_dir_all(dir).unwrap();
}
