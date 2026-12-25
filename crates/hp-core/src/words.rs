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

/// A Hijri month and its year, such as رجب ١٤٤٨.
pub fn hijri_month(year: i32, month: u8) -> String {
    let name = MONTHS[usize::from(month.clamp(1, 12)) - 1];
    digits(&format!("{name} {year}"))
}

/// The civil months a stretch of days lies in, such as ديسمبر – يناير ٢٠٢٧.
pub fn months(from: Date, to: Date) -> String {
    if from.first_of_month() == to.first_of_month() {
        return month(from);
    }
    let first = YEAR[from.month() as usize - 1];
    if from.year() == to.year() {
        format!("{first} – {}", month(to))
    } else {
        format!("{} – {}", month(from), month(to))
    }
}

/// How far away a day is: today, tomorrow, or after so many days.
pub fn away(days: i64) -> String {
    match days {
        0 => "اليوم".to_owned(),
        1 => "غدًا".to_owned(),
        _ => format!("بعد {}", count(days, "يوم", "يومين", "أيام", "يومًا")),
    }
}

/// A Hijri date in words.
pub fn hijri(date: HijriDate) -> String {
    let month = MONTHS[usize::from(date.month.clamp(1, 12)) - 1];
    digits(&format!("{} {month} {}", date.day, date.year))
}

const DAYS: [&str; 7] = [
    "الاثنين",
    "الثلاثاء",
    "الأربعاء",
    "الخميس",
    "الجمعة",
    "السبت",
    "الأحد",
];

const YEAR: [&str; 12] = [
    "يناير",
    "فبراير",
    "مارس",
    "أبريل",
    "مايو",
    "يونيو",
    "يوليو",
    "أغسطس",
    "سبتمبر",
    "أكتوبر",
    "نوفمبر",
    "ديسمبر",
];

/// A month and its year, such as ديسمبر ٢٠٢٦.
pub fn month(day: Date) -> String {
    digits(&format!(
        "{} {}",
        YEAR[day.month() as usize - 1],
        day.year()
    ))
}

/// A day of the week and the date, such as الجمعة، ٢٥ ديسمبر.
pub fn day(day: Date) -> String {
    let weekday = DAYS[day.weekday().to_monday_zero_offset() as usize];
    digits(&format!(
        "{weekday}، {} {}",
        day.day(),
        YEAR[day.month() as usize - 1]
    ))
}

/// A number with the noun's right form: for one, two, a few and many.
pub fn count(n: i64, one: &str, two: &str, few: &str, many: &str) -> String {
    match n {
        1 => one.to_owned(),
        2 => two.to_owned(),
        _ if (3..=10).contains(&(n % 100)) => format!("{} {few}", digits(&n.to_string())),
        _ => format!("{} {many}", digits(&n.to_string())),
    }
}

/// A length of time in hours and minutes, rounded up.
pub fn span(ms: i64) -> String {
    let all = (ms + 59_999).div_euclid(60_000).max(1);
    let hours = (all >= 60).then(|| count(all / 60, "ساعة", "ساعتين", "ساعات", "ساعة"));
    let minutes = (all % 60 > 0).then(|| minutes(all % 60));
    [hours, minutes]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" و")
}

/// So many minutes.
pub fn minutes(n: i64) -> String {
    count(n, "دقيقة", "دقيقتين", "دقائق", "دقيقة")
}
