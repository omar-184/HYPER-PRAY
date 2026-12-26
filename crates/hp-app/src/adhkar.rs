//! The adhkar as they are drawn: the words of a page, the ring of beads and
//! the largest lettering that fits.

use hp_core::adhkar::{self, Dhikr, Kind};
use hp_core::wird::{END, Wird};
use hp_core::words::{count, digits};

use crate::ui::{Dial, Page, Star};

/// A bead, or an arc: the `k`th of `n` around a circle.
fn arc(k: usize, n: usize, r: f32, w: f32, gap: f32, c: f32) -> String {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let step = TAU / n as f32;
    let mid = -FRAC_PI_2 + (k as f32 + 0.5) * step;
    let cut = (step - (w + gap) / r) / 2.0;
    let at = |a: f32| format!("{:.2} {:.2}", c + r * a.cos(), c + r * a.sin());
    if cut < 0.01 {
        // So many that each is a dot.
        format!("M{}h0.01", at(mid))
    } else {
        let long = u8::from(cut * 2.0 > PI);
        format!("M{}A{r} {r} 0 {long} 1 {}", at(mid - cut), at(mid + cut))
    }
}

/// The five prayers of a day around its number: said, and not.
pub fn day_ring(done: [bool; 5]) -> (String, String) {
    ring(5, |k| done[k], |k| arc(k, 5, 20.0, 4.0, 2.6, 24.0))
}

fn ring(n: usize, on: impl Fn(usize) -> bool, bead: impl Fn(usize) -> String) -> (String, String) {
    let part = |lit: bool| (0..n).filter(|k| on(*k) == lit).map(&bead).collect();
    (part(true), part(false))
}

/// The words of a dhikr long enough to need the counter's room.
fn is_long(d: &Dhikr) -> bool {
    d.kind == Kind::Aya || d.text.chars().count() > 150
}

fn kind(d: &Dhikr) -> i32 {
    match d.kind {
        Kind::Red => 0,
        Kind::Green => 1,
        Kind::Blue => 2,
        Kind::Big => 3,
        Kind::Aya => 4,
    }
}

/// The page of a dhikr, or the closing page. `left` says how many are not
/// read yet, and `name` whose adhkar they are.
pub fn page(id: &str, left: usize, name: &str) -> Page {
    if let Some(d) = adhkar::find(id) {
        let title = if d.kind == Kind::Aya { &*d.name } else { "" };
        return Page {
            title: title.into(),
            words: d.text.as_str().into(),
            more: d.more.as_str().into(),
            note: d.note.as_str().into(),
            kind: kind(d),
            ..Page::default()
        };
    }
    if id != END {
        return Page::default();
    }
    let (words, note) = match left {
        0 => ("تَقَبَّلَ اللهُ", format!("اكتملت أذكار {name}")),
        1 => ("بَقِيَ ذِكْرٌ", "ذكر واحد لم يُقرأ بعد".to_owned()),
        n => (
            "بَقِيَتْ أَذْكَارٌ",
            count(
                n as i64,
                "",
                "ذكران لم يُقرآ بعد",
                "أذكار لم تُقرأ بعد",
                "ذكرًا لم تُقرأ بعد",
            ),
        ),
    };
    Page {
        words: words.into(),
        note: note.into(),
        kind: 5,
        left: left > 0,
        ..Page::default()
    }
}

/// The counter under a page. On the closing page it shows the day's prayers.
pub fn dial(id: &str, wird: &Wird, marks: [bool; 5]) -> Dial {
    let number = |n: u32| digits(&n.to_string());
    let Some(d) = adhkar::find(id) else {
        let (on, off) = ring(5, |k| marks[k], |k| arc(k, 5, 52.0, 6.4, 3.4, 60.0));
        return Dial {
            shown: id == END,
            on: on.into(),
            off: off.into(),
            number: number(marks.iter().filter(|m| **m).count() as u32).into(),
            below: "من ٥ اليوم".into(),
            ..Dial::default()
        };
    };
    let n = d.n[wird.prayer];
    let said = wird.said(id).min(n);
    let mut dial = Dial {
        shown: true,
        done: said >= n,
        long: is_long(d),
        ..Dial::default()
    };
    if n == 1 {
        let whole = "M60 8A52 52 0 1 1 60 112A52 52 0 1 1 60 8ZM41 61l13 13l25 -27".into();
        dial.once = true;
        if said > 0 {
            dial.on = whole;
        } else {
            dial.off = whole;
        }
        return dial;
    }
    let all = n as usize;
    let (on, off) = ring(
        all,
        |k| k < said as usize,
        |k| arc(k, all, 52.0, 6.4, 3.4, 60.0),
    );
    dial.on = on.into();
    dial.off = off.into();
    dial.faint = said == 0;
    dial.number = number(if said == 0 { n } else { said }).into();
    dial.below = match said {
        0 if n > 10 => "مرة".into(),
        0 => "مرات".into(),
        _ => format!("من {}", number(n)).into(),
    };
    dial
}

/// The room the words have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// Its width.
    pub wide: f32,
    /// Its height.
    pub tall: f32,
}

/// The largest size at which `page` fits in `room`, and whether it has to be
/// scrolled because even the smallest does not. `height` and `word` measure:
/// how tall the page is at a size, and how wide its widest word is at 100.
pub fn fit(
    page: &Page,
    room: Room,
    mut height: impl FnMut(f32) -> f32,
    mut word: impl FnMut(&str) -> f32,
) -> (f32, bool) {
    let aya = page.kind == 4;
    let least: f32 = if aya { 26.0 } else { 24.0 };
    let most = match page.kind {
        4 => 72.0,
        5 => 64.0,
        3 => 100.0,
        _ if page.words.chars().count() > 40 => 96.0,
        _ => 190.0,
    };
    let widest = |text: &str, word: &mut dyn FnMut(&str) -> f32| {
        text.split_whitespace().map(word).fold(1.0, f32::max)
    };
    // The first line of the large kind is drawn larger than the size says.
    let first = if page.kind == 3 { 1.42 } else { 1.0 };
    let line = (widest(&page.words, &mut word) * first).max(widest(&page.more, &mut word));
    let most = (room.wide * 0.35)
        .min(room.tall * 0.4)
        .min(most)
        .min(room.wide / line * 100.0)
        .max(least + 1.0);
    if height(most) <= room.tall {
        return (most, false);
    }
    let (mut low, mut high) = (least, most);
    if height(low) > room.tall {
        return (low, true);
    }
    while high - low >= 0.6 {
        let size = (low + high) / 2.0;
        if height(size) <= room.tall {
            low = size;
        } else {
            high = size;
        }
    }
    (low, false)
}

/// The stars of a prayer's sky; none by day. They stand beside the name
/// only: among letters a white dot would read as one.
pub fn stars(prayer: usize) -> Vec<Star> {
    if prayer == 1 || prayer == 2 {
        return Vec::new();
    }
    let mut seed = 41 + prayer as u64 * 977;
    let mut any = || {
        seed = seed * 16_807 % 2_147_483_647;
        seed as f32 / 2_147_483_647.0
    };
    (0..51)
        .map(|i| Star {
            x: (if i % 2 == 1 { 1.0 } else { 70.0 } + any() * 29.0) / 100.0,
            y: (5.0 + any() * any() * 100.0) / 100.0,
            size: 2.0 * (0.55 + any() * any() * 1.15),
            light: 0.45 + any() * 0.5,
            from: (i % 17) as f32 / 17.0,
        })
        .collect()
}
