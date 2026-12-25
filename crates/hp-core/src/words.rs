//! Names and numbers as the app writes them.

use jiff::civil::{Date, Weekday};

use crate::hijri::HijriDate;
use crate::times::Time;

const MONTHS: [&str; 12] = [
    "محرم",
    "صفر",
    "ربيع الأول",
    "ربيع الآخر",
    "جمادى الأولى",
    "جمادى الآخرة",
    "رجب",
    "شعبان",
    "رمضان",
    "شوال",
    "ذو القعدة",
    "ذو الحجة",
];

/// The time's name on that day: Dhuhr is the Friday prayer on Fridays.
pub fn name(time: Time, day: Date) -> &'static str {
    match time {
        Time::Fajr => "الفجر",
        Time::Sunrise => "الشروق",
        Time::Dhuhr if day.weekday() == Weekday::Friday => "الجمعة",
        Time::Dhuhr => "الظهر",
        Time::Asr => "العصر",
        Time::Maghrib => "المغرب",
        Time::Isha => "العشاء",
    }
}

/// Digits as ٠١٢٣.
pub fn digits(text: &str) -> String {
    text.chars()
        .map(|c| match c.to_digit(10) {
            Some(n) => char::from_u32(0x660 + n).unwrap_or(c),
            None => c,
        })
        .collect()
}

/// A clock time on the 12-hour clock, such as ٥:٤٣.
pub fn clock(hour: i8, minute: i8) -> String {
    digits(&format!("{}:{minute:02}", (hour + 11) % 12 + 1))
}

/// A Hijri date in words.
pub fn hijri(date: HijriDate) -> String {
    let month = MONTHS[usize::from(date.month.clamp(1, 12)) - 1];
    digits(&format!("{} {month} {}", date.day, date.year))
}
