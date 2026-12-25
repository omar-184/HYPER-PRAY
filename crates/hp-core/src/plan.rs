//! What is due, and when: the adhan, reminders and silent periods.

use jiff::{Timestamp, ToSpan, civil::Date, civil::Weekday, tz::TimeZone};
use serde::Serialize;

use crate::cities::{self, City};
use crate::days::{self, Fast};
use crate::hijri;
use crate::settings::{Call, Settings};
use crate::times::{self, Time};
use crate::words;

const MINUTE: i64 = 60_000;

/// One of the times around now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// Which time.
    pub time: Time,
    /// The civil day it belongs to.
    pub day: Date,
    /// When, in milliseconds since 1970.
    pub at: i64,
}

/// The kind of thing that is due.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A prayer's time.
    Prayer,
    /// A reminder.
    Reminder,
}

/// Something to announce.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    /// What it is.
    pub kind: Kind,
    /// When.
    pub at: i64,
    /// How.
    pub call: Call,
    /// What the notice says first.
    pub title: String,
    /// And below it.
    pub text: String,
}

/// The prayer whose time it is, and the one after it.
pub fn prayers(settings: &Settings, now: i64) -> (Moment, Moment) {
    let all: Vec<Moment> = around(settings, now, 1)
        .into_iter()
        .filter(|m| m.time.prayer().is_some())
        .collect();
    let next = all.partition_point(|m| m.at <= now).clamp(1, all.len() - 1);
    (all[next - 1], all[next])
}

/// A stretch of silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Silence {
    /// From.
    pub from: i64,
    /// Until.
    pub until: i64,
}

/// The city's time zone.
pub fn zone(city: &City) -> TimeZone {
    TimeZone::get(&city.zone).unwrap_or(TimeZone::UTC)
}

/// The civil day it is in the city.
pub fn today(city: &City, now: i64) -> Date {
    Timestamp::from_millisecond(now)
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned(zone(city))
        .date()
}

/// Every time from the day before to `days` days after, in order.
pub fn around(settings: &Settings, now: i64, days: i32) -> Vec<Moment> {
    let city = cities::find(&settings.city);
    let today = today(city, now);
    let mut all: Vec<Moment> = (-1..=days)
        .flat_map(|n| {
            let day = today.saturating_add(n.days());
            let at = times::of_day(city, day, &settings.adjust);
            Time::ALL
                .into_iter()
                .zip(at)
                .map(move |(time, at)| Moment { time, day, at })
        })
        .collect();
    all.sort_by_key(|m| m.at);
    all
}

/// The adhans and reminders after `now`, soonest first, for two days ahead.
pub fn events(settings: &Settings, now: i64) -> Vec<Event> {
    let mut due = Vec::new();
    for m in around(settings, now, 2) {
        let name = words::name(m.time, m.day);
        if let Some(p) = m.time.prayer()
            && settings.calls[p] != Call::Off
        {
            due.push(Event {
                kind: Kind::Prayer,
                at: m.at,
                call: settings.calls[p],
                title: format!("حان وقت صلاة {name}"),
                text: cities::find(&settings.city).name.clone(),
            });
        }
        let weekday = m.day.weekday().to_monday_zero_offset() as usize;
        for r in &settings.reminders {
            if r.on && r.call != Call::Off && r.times[m.time as usize] && r.days[weekday] {
                due.push(Event {
                    kind: Kind::Reminder,
                    at: m.at + i64::from(r.minutes) * MINUTE,
                    call: r.call,
                    title: if r.name.trim().is_empty() {
                        "تذكير".to_owned()
                    } else {
                        r.name.clone()
                    },
                    text: before_after(r.minutes, name),
                });
            }
        }
    }
    due.extend(eves(settings, now));
    due.retain(|e| e.at > now);
    due.sort_by_key(|e| e.at);
    due
}

/// How long after Maghrib the next day is announced: the prayer first.
const EVE: i64 = 30 * MINUTE;

/// The notices on the evening before a day.
fn eves(settings: &Settings, now: i64) -> Vec<Event> {
    if !settings.eve_occasions && !settings.eve_fasts {
        return Vec::new();
    }
    around(settings, now, 2)
        .into_iter()
        .filter(|m| m.time == Time::Maghrib)
        .filter_map(|m| {
            let day = m.day.saturating_add(1.days());
            let h = hijri::of(day, settings.hijri);
            let occasion = days::occasion(h).filter(|_| settings.eve_occasions);
            let fast = days::fast(day, h)
                .filter(|_| settings.eve_fasts)
                // Ramadan needs no reminder each day.
                .filter(|f| *f != Fast::Ramadan);
            let title = occasion.map(|o| o.name()).or(fast.map(Fast::name))?;
            Some(Event {
                kind: Kind::Reminder,
                at: m.at + EVE,
                call: Call::Notice,
                title: format!("غدًا {title}"),
                text: match (occasion, fast) {
                    (Some(_), Some(f)) => format!("{}، {}", f.name(), words::hijri(h)),
                    _ => words::hijri(h),
                },
            })
        })
        .collect()
}

/// Whether nothing is due soon, was just announced or is silent now: a time
/// when the app may stop for a moment, as it does when it is replaced.
pub fn calm(settings: &Settings, now: i64) -> bool {
    let (before, after) = (15 * MINUTE, 20 * MINUTE);
    !events(settings, now - before)
        .iter()
        .any(|e| e.at <= now + after)
        && silences(settings, now)
            .first()
            .is_none_or(|s| s.from > now + after)
}

/// "15 minutes before Asr", with the noun Arabic asks for after each number.
fn before_after(minutes: i32, name: &str) -> String {
    let n = minutes.unsigned_abs();
    let side = if minutes < 0 { "قبل" } else { "بعد" };
    let count = match n {
        0 => return format!("وقت {name}"),
        1 => "دقيقة".to_owned(),
        2 => "دقيقتان".to_owned(),
        _ if (3..=10).contains(&(n % 100)) => format!("{n} دقائق"),
        _ => format!("{n} دقيقة"),
    };
    words::digits(&format!("{count} {side} {name}"))
}

/// The silent periods not over yet, in order, joined where they touch.
pub fn silences(settings: &Settings, now: i64) -> Vec<Silence> {
    if !settings.quiet_on {
        return Vec::new();
    }
    let mut found: Vec<Silence> = around(settings, now, 2)
        .into_iter()
        .filter_map(|m| {
            let p = m.time.prayer()?;
            let friday = m.time == Time::Dhuhr && m.day.weekday() == Weekday::Friday;
            let q = if friday {
                settings.quiet_friday
            } else {
                settings.quiet[p]
            };
            let from = m.at + i64::from(q.start) * MINUTE;
            q.on.then_some(Silence {
                from,
                until: from + i64::from(q.minutes) * MINUTE,
            })
        })
        .collect();
    found.sort_by_key(|s| s.from);
    let mut joined: Vec<Silence> = Vec::new();
    for s in found {
        match joined.last_mut() {
            Some(last) if s.from <= last.until => last.until = last.until.max(s.until),
            _ => joined.push(s),
        }
    }
    joined.retain(|s| s.until > now);
    joined
}
