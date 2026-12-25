//! The Hijri year's days: occasions, and days it is good to fast.
//!
//! They follow the Umm al-Qura calendar, moved by the person's own shift. The
//! moon may be seen a day earlier or later, which the app says beside them.

use jiff::{
    ToSpan,
    civil::{Date, Weekday},
};

use crate::hijri::{self, HijriDate};

/// A day the year is known by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Occasion {
    /// 1 Muharram.
    NewYear,
    /// 10 Muharram.
    Ashura,
    /// 1 Ramadan.
    Ramadan,
    /// 1 Shawwal.
    Fitr,
    /// 9 Dhu al-Hijja.
    Arafah,
    /// 10 Dhu al-Hijja.
    Adha,
}

impl Occasion {
    /// All, in the year's order.
    pub const ALL: [Occasion; 6] = [
        Occasion::NewYear,
        Occasion::Ashura,
        Occasion::Ramadan,
        Occasion::Fitr,
        Occasion::Arafah,
        Occasion::Adha,
    ];

    /// Its month and day.
    pub fn date(self) -> (u8, u8) {
        match self {
            Occasion::NewYear => (1, 1),
            Occasion::Ashura => (1, 10),
            Occasion::Ramadan => (9, 1),
            Occasion::Fitr => (10, 1),
            Occasion::Arafah => (12, 9),
            Occasion::Adha => (12, 10),
        }
    }

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Occasion::NewYear => "رأس السنة الهجرية",
            Occasion::Ashura => "يوم عاشوراء",
            Occasion::Ramadan => "أول رمضان",
            Occasion::Fitr => "عيد الفطر",
            Occasion::Arafah => "يوم عرفة",
            Occasion::Adha => "عيد الأضحى",
        }
    }
}

/// Why a day is good to fast.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fast {
    /// Ramadan.
    Ramadan,
    /// The day of Arafah, for those not on pilgrimage.
    Arafah,
    /// 9 Muharram, beside Ashura.
    Tasua,
    /// 10 Muharram.
    Ashura,
    /// The 13th, 14th and 15th.
    White,
    /// A Monday.
    Monday,
    /// A Thursday.
    Thursday,
}

impl Fast {
    /// The day in words.
    pub fn name(self) -> &'static str {
        match self {
            Fast::Ramadan => "شهر رمضان",
            Fast::Arafah => "صيام يوم عرفة لغير الحاج",
            Fast::Tasua => "صيام تاسوعاء مع عاشوراء",
            Fast::Ashura => "صيام يوم عاشوراء",
            Fast::White => "صيام الأيام البيض",
            Fast::Monday => "صيام الاثنين",
            Fast::Thursday => "صيام الخميس",
        }
    }
}

/// The occasion on a Hijri day.
pub fn occasion(h: HijriDate) -> Option<Occasion> {
    Occasion::ALL
        .into_iter()
        .find(|o| o.date() == (h.month, h.day))
}

/// Whether fasting is forbidden: the two Eids and the three days after Adha.
pub fn forbidden(h: HijriDate) -> bool {
    matches!((h.month, h.day), (10, 1) | (12, 10..=13))
}

/// Why a day is good to fast, the strongest reason first; none when it is
/// not, or when fasting it is forbidden.
pub fn fast(day: Date, h: HijriDate) -> Option<Fast> {
    if forbidden(h) {
        return None;
    }
    match (h.month, h.day) {
        (9, _) => Some(Fast::Ramadan),
        (12, 9) => Some(Fast::Arafah),
        (1, 9) => Some(Fast::Tasua),
        (1, 10) => Some(Fast::Ashura),
        (_, 13..=15) => Some(Fast::White),
        _ => match day.weekday() {
            Weekday::Monday => Some(Fast::Monday),
            Weekday::Thursday => Some(Fast::Thursday),
            _ => None,
        },
    }
}

/// The days of a Hijri month, in order.
pub fn month(year: i32, month: u8, shift: i32) -> Vec<Date> {
    let first = hijri::civil(year, month, shift);
    (0..30)
        .map(|n| first.saturating_add(n.days()))
        .filter(|d| hijri::of(*d, shift).month == month)
        .collect()
}

/// A year and month, moved by some months.
pub fn turn(year: i32, month: u8, by: i32) -> (i32, u8) {
    let all = year * 12 + i32::from(month) - 1 + by;
    (all.div_euclid(12), all.rem_euclid(12) as u8 + 1)
}

/// The next time each occasion comes, today included, soonest first.
pub fn ahead(today: Date, shift: i32) -> Vec<(Occasion, Date)> {
    let year = hijri::of(today, shift).year;
    let mut all: Vec<(Occasion, Date)> = Occasion::ALL
        .into_iter()
        .filter_map(|o| {
            let (m, d) = o.date();
            (year..=year + 1)
                .map(|y| hijri::civil(y, m, shift).saturating_add((i64::from(d) - 1).days()))
                .find(|day| *day >= today)
                .map(|day| (o, day))
        })
        .collect();
    all.sort_by_key(|(_, day)| *day);
    all
}
