//! Hijri dates by the Umm al-Qura calendar.

use icu_calendar::{Date as IcuDate, cal::Hijri};
use jiff::{ToSpan, civil::Date};

/// A Hijri date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HijriDate {
    /// Year.
    pub year: i32,
    /// Month, from 1.
    pub month: u8,
    /// Day, from 1.
    pub day: u8,
}

/// The civil day a Hijri month begins on, with the same shift as [`of`].
pub fn civil(year: i32, month: u8, shift: i32) -> Date {
    // A month begins within two days of this mean count from 1 Muharram 1.
    let months = i64::from(year - 1) * 12 + i64::from(month) - 1;
    let about = (months as f64 * 29.530_588_86) as i64;
    let near = jiff::civil::date(622, 7, 19).saturating_add((about - 4).days());
    (0..10)
        .map(|n| near.saturating_add(n.days()))
        .find(|d| {
            let h = of(*d, 0);
            (h.year, h.month, h.day) == (year, month, 1)
        })
        .unwrap_or(near)
        .saturating_sub(shift.days())
}

/// The Hijri date of a civil day, moved by `shift` days for places that
/// begin their months a day earlier or later.
pub fn of(day: Date, shift: i32) -> HijriDate {
    let day = day.saturating_add(shift.days());
    IcuDate::try_new_iso(day.year().into(), day.month() as u8, day.day() as u8)
        .map(|d| d.to_calendar(Hijri::new_umm_al_qura()))
        .map_or(
            HijriDate {
                year: 1,
                month: 1,
                day: 1,
            },
            |d| HijriDate {
                year: d.year().extended_year(),
                month: d.month().ordinal,
                day: d.day_of_month().0,
            },
        )
}
