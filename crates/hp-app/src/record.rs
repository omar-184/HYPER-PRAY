//! The marks: which prayers' adhkar were said, by day.

use std::path::Path;
use std::time::SystemTime;

use hp_core::marks::{self, Marks};
use hp_core::words;
use jiff::ToSpan;
use jiff::civil::Date;

use crate::ui::{Day, Prayer};
use crate::{NAMES, Screens, adhkar, list};

/// When the marks file last changed.
pub(crate) fn changed(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(dir.join("marks.json"))
        .and_then(|m| m.modified())
        .ok()
}

impl Screens {
    /// Keeps a mark, and tells the other devices.
    pub(crate) fn mark(&self, day: Date, prayer: usize, done: bool) {
        let now = self.now();
        let kept = {
            let mut s = self.state();
            let kept = marks::update(&s.dir, |m| m.set(day, prayer, done, now));
            match kept {
                Ok(marks) => {
                    s.marks = marks;
                    s.marks_seen = changed(&s.dir);
                    true
                }
                Err(_) => false,
            }
        };
        if kept {
            self.sync_soon();
        } else {
            self.app(|a| a.set_notice("تعذّر حفظ السجل على هذا الجهاز.".into()));
        }
    }

    /// The person changes a mark on the record.
    pub(crate) fn mark_by_hand(&self, prayer: usize) {
        let (day, done) = {
            let s = self.state();
            (s.chosen, !s.marks.done(s.chosen, prayer))
        };
        self.mark(day, prayer, done);
        self.follow(day, prayer);
        self.save();
        self.paint();
        self.paint_record();
    }

    fn follow(&self, day: Date, prayer: usize) {
        let mut s = self.state();
        if s.wird.day == Some(day) {
            let done = s.marks.done(day, prayer);
            s.wird.follow(prayer, done);
        }
    }

    /// Another device's marks came in.
    pub(crate) fn marks_from_outside(&self) {
        let new = {
            let mut s = self.state();
            let seen = changed(&s.dir);
            if seen == s.marks_seen {
                return;
            }
            s.marks_seen = seen;
            let Ok(marks) = Marks::load(&s.dir) else {
                return;
            };
            let day = s.day();
            let new: Vec<usize> = (0..5)
                .filter(|p| marks.done(day, *p) != s.marks.done(day, *p))
                .collect();
            s.marks = marks;
            new
        };
        let day = self.state().day();
        for prayer in new {
            self.follow(day, prayer);
        }
        self.save();
        self.paint();
        self.paint_record();
    }

    pub(crate) fn open_record(&self) {
        {
            let mut s = self.state();
            let day = s.day();
            s.month = day.first_of_month();
            s.chosen = day;
        }
        self.paint_record();
    }

    pub(crate) fn month_by(&self, n: i32) {
        {
            let mut s = self.state();
            let today = s.day();
            let Ok(month) = s.month.checked_add(n.months()) else {
                return;
            };
            if month > today.first_of_month() {
                return;
            }
            s.month = month;
            s.chosen = if month == today.first_of_month() {
                today
            } else {
                month
            };
        }
        self.paint_record();
    }

    pub(crate) fn choose_day(&self, day: &str) {
        if let Ok(day) = day.parse() {
            self.state().chosen = day;
            self.paint_record();
        }
    }

    pub(crate) fn paint_record(&self) {
        let s = self.state();
        let (month, chosen, today) = (s.month, s.chosen, s.day());
        // Weeks begin on Saturday.
        let lead = (month.weekday().to_monday_zero_offset() + 2) % 7;
        let mut total = 0;
        let days: Vec<Day> = (0..lead)
            .map(|_| Day::default())
            .chain((0..month.days_in_month()).map(|n| {
                let day = month.saturating_add(i32::from(n).days());
                let done: [bool; 5] = std::array::from_fn(|p| s.marks.done(day, p));
                total += done.iter().filter(|d| **d).count() as i64;
                let (on, off) = adhkar::day_ring(done);
                Day {
                    text: words::digits(&day.day().to_string()).into(),
                    on: on.into(),
                    off: off.into(),
                    all: done == [true; 5],
                    today: day == today,
                    chosen: day == chosen,
                    enabled: day <= today,
                    id: day.to_string().into(),
                }
            }))
            .collect();
        let marks: Vec<Prayer> = NAMES
            .iter()
            .enumerate()
            .map(|(p, t)| Prayer {
                name: words::name(*t, chosen).into(),
                done: s.marks.done(chosen, p),
                ..Prayer::default()
            })
            .collect();
        drop(s);
        let sum = if total == 0 {
            "لا أذكار مسجلة في هذا الشهر".to_owned()
        } else {
            let n = words::count(total, "صلاة واحدة", "صلاتين", "صلوات", "صلاة");
            format!("أذكار {n} في هذا الشهر")
        };
        self.app(|a| {
            a.set_month(words::month(month).into());
            a.set_later(month < today.first_of_month());
            a.set_days(list(days));
            a.set_month_sum(sum.into());
            a.set_chosen_day(words::day(chosen).into());
            a.set_chosen_marks(list(marks));
        });
    }
}
