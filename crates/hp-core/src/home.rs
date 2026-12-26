//! What the home screen and the widgets show.

use jiff::Timestamp;
use serde::Serialize;

use crate::plan::{self, Moment};
use crate::settings::Settings;
use crate::{cities, hijri, qibla, words};

/// How long after a prayer the app counts up from its adhan, before it
/// counts down to the next.
pub const SINCE: i64 = 30 * 60_000;

/// One line of the day's table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// The time's name.
    pub name: &'static str,
    /// The clock time, such as ٥:٤٣.
    pub clock: String,
    /// When, in milliseconds since 1970.
    pub at: i64,
    /// It is the one being counted from or to.
    pub current: bool,
}

/// The home screen.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Home {
    /// The city's name.
    pub city: String,
    /// The time counted from or to.
    pub name: &'static str,
    /// Its clock time.
    pub clock: String,
    /// When it is.
    pub at: i64,
    /// Counting up from it; otherwise down to it.
    pub since: bool,
    /// The prayer whose time it is, from 0 for Fajr.
    pub prayer: usize,
    /// When this screen next changes.
    pub until: i64,
    /// The Hijri date in words.
    pub hijri: String,
    /// The six times of the day the counter is in: after Isha, the next day's.
    pub rows: Vec<Row>,
    /// Degrees from true north to the qibla.
    pub qibla: f64,
    /// Degrees north.
    pub lat: f64,
    /// Degrees east.
    pub lng: f64,
}

/// The phone's lasting notification: the next prayer and the day's five.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    /// The next prayer's name.
    pub name: &'static str,
    /// Its clock time.
    pub clock: String,
    /// When it is.
    pub at: i64,
    /// The Hijri date in words.
    pub hijri: String,
    /// The five prayers of the next prayer's day.
    pub rows: Vec<Row>,
}

/// What the lasting notification shows at `now`.
pub fn bar(settings: &Settings, now: i64) -> Bar {
    let city = cities::find(&settings.city);
    let zone = plan::zone(city);
    let clock = |at: i64| {
        let t = Timestamp::from_millisecond(at)
            .unwrap_or(Timestamp::UNIX_EPOCH)
            .to_zoned(zone.clone());
        words::clock(t.hour(), t.minute())
    };
    let next = plan::prayers(settings, now).1;
    Bar {
        name: words::name(next.time, next.day),
        clock: clock(next.at),
        at: next.at,
        hijri: words::hijri(hijri::of(plan::today(city, now), settings.hijri)),
        rows: plan::around(settings, now, 1)
            .iter()
            .filter(|m| m.day == next.day && m.time.prayer().is_some())
            .map(|m| Row {
                name: words::name(m.time, m.day),
                clock: clock(m.at),
                at: m.at,
                current: *m == next,
            })
            .collect(),
    }
}

/// The home screen at `now`.
pub fn at(settings: &Settings, now: i64) -> Home {
    let city = cities::find(&settings.city);
    let zone = plan::zone(city);
    let all = plan::around(settings, now, 1);
    let clock = |at: i64| {
        let t = Timestamp::from_millisecond(at)
            .unwrap_or(Timestamp::UNIX_EPOCH)
            .to_zoned(zone.clone());
        words::clock(t.hour(), t.minute())
    };
    let next = all.partition_point(|m| m.at <= now).min(all.len() - 1);
    let before = &all[..next];
    let prayer: Option<&Moment> = before.iter().rev().find(|m| m.time.prayer().is_some());
    let since = prayer.filter(|m| now - m.at < SINCE);
    let shown = since.copied().unwrap_or(all[next]);
    let today = plan::today(city, now);
    Home {
        city: city.name.clone(),
        name: words::name(shown.time, shown.day),
        clock: clock(shown.at),
        at: shown.at,
        since: since.is_some(),
        prayer: prayer.and_then(|m| m.time.prayer()).unwrap_or(4),
        until: since.map_or(all[next].at, |m| (m.at + SINCE).min(all[next].at)),
        hijri: words::hijri(hijri::of(today, settings.hijri)),
        rows: all
            .iter()
            .filter(|m| m.day == shown.day)
            .map(|m| Row {
                name: words::name(m.time, m.day),
                clock: clock(m.at),
                at: m.at,
                current: *m == shown,
            })
            .collect(),
        qibla: qibla::bearing(city.lat, city.lng),
        lat: city.lat,
        lng: city.lng,
    }
}
