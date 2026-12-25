//! The Hijri calendar on the screen.

use hp_core::days::{self, Occasion};
use hp_core::times::{self, Time};
use hp_core::{cities, hijri, plan, words};
use jiff::civil::Date;

use crate::ui::{Ahead, Moon, Row};
use crate::{Screens, list};

impl Screens {
    /// The civil day it is now, even when older adhkar are on the screen.
    fn calendar_today(&self) -> Date {
        let now = self.now();
        plan::today(cities::find(&self.state().set.city), now)
    }

    pub(crate) fn open_calendar(&self) {
        let today = self.calendar_today();
        self.calendar_show(today);
    }

    fn calendar_show(&self, day: Date) {
        {
            let mut s = self.state();
            let h = hijri::of(day, s.set.hijri);
            s.moon = (h.year, h.month);
            s.moon_day = day;
        }
        self.paint_calendar();
    }

    pub(crate) fn calendar_by(&self, n: i32) {
        let today = self.calendar_today();
        {
            let mut s = self.state();
            let (year, month) = days::turn(s.moon.0, s.moon.1, n);
            // As far as the calendar is reckoned in advance.
            if !(1400..=1500).contains(&year) {
                return;
            }
            let all = days::month(year, month, s.set.hijri);
            s.moon = (year, month);
            s.moon_day = if all.contains(&today) { today } else { all[0] };
        }
        self.paint_calendar();
    }

    pub(crate) fn calendar_choose(&self, day: &str) {
        if let Ok(day) = day.parse() {
            self.calendar_show(day);
        }
    }

    pub(crate) fn paint_calendar(&self) {
        let today = self.calendar_today();
        let (set, (year, month), chosen) = {
            let s = self.state();
            (s.set.clone(), s.moon, s.moon_day)
        };
        let shift = set.hijri;
        let all = days::month(year, month, shift);
        let (Some(first), Some(last)) = (all.first(), all.last()) else {
            return;
        };
        // Weeks begin on Saturday.
        let lead = (first.weekday().to_monday_zero_offset() + 2) % 7;
        let cells = (0..lead)
            .map(|_| Moon::default())
            .chain(all.iter().map(|day| {
                let h = hijri::of(*day, shift);
                Moon {
                    text: words::digits(&h.day.to_string()).into(),
                    small: words::digits(&day.day().to_string()).into(),
                    kind: if days::occasion(h).is_some() {
                        1
                    } else {
                        i32::from(days::fast(*day, h).is_some()) * 2
                    },
                    today: *day == today,
                    chosen: *day == chosen,
                    id: day.to_string().into(),
                }
            }));
        let h = hijri::of(chosen, shift);
        let note = [
            days::occasion(h).map(Occasion::name),
            days::fast(chosen, h).map(days::Fast::name),
            days::forbidden(h).then_some("لا يُصام هذا اليوم"),
        ];
        let city = cities::find(&set.city);
        let zone = plan::zone(city);
        let times = times::of_day(city, chosen, &set.adjust);
        let rows = Time::ALL.into_iter().zip(times).map(|(time, at)| {
            let t = jiff::Timestamp::from_millisecond(at)
                .unwrap_or_default()
                .to_zoned(zone.clone());
            Row {
                name: words::name(time, chosen).into(),
                clock: words::clock(t.hour(), t.minute()).into(),
                current: false,
            }
        });
        let ahead = days::ahead(today, shift).into_iter().map(|(o, day)| {
            let left = today.until(day).map_or(0, |s| i64::from(s.get_days()));
            Ahead {
                name: o.name().into(),
                date: format!(
                    "{} {}",
                    words::day(day),
                    words::digits(&day.year().to_string())
                )
                .into(),
                left: words::away(left).into(),
                id: day.to_string().into(),
            }
        });
        self.app(|a| {
            a.set_cal_month(words::hijri_month(year, month).into());
            a.set_cal_civil(words::months(*first, *last).into());
            a.set_cal_days(list(cells));
            a.set_cal_day(format!("{} · {}", words::day(chosen), words::hijri(h)).into());
            a.set_cal_note(
                note.into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("، ")
                    .into(),
            );
            a.set_cal_times(list(rows));
            a.set_cal_ahead(list(ahead));
        });
    }
}
