//! Reminders before and after the times.

use hp_core::settings::{Call, Reminder};
use hp_core::times::Time;
use hp_core::words;

use crate::ui::Bell;
use crate::{Screens, list, settings};

/// The reminder being written.
#[derive(Default)]
pub(crate) struct Edit {
    /// Its place in the list; none for a new one.
    at: Option<usize>,
    bell: Reminder,
}

const TIMES: [&str; 6] = ["الفجر", "الشروق", "الظهر", "العصر", "المغرب", "العشاء"];
const DAYS: [&str; 7] = [
    "الاثنين",
    "الثلاثاء",
    "الأربعاء",
    "الخميس",
    "الجمعة",
    "السبت",
    "الأحد",
];

fn names(of: &[&str], on: &[bool]) -> String {
    of.iter()
        .zip(on)
        .filter(|(_, on)| **on)
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join("، ")
}

/// A reminder in one line.
fn tell(bell: &Reminder) -> String {
    let when = match bell.minutes {
        0 => "عند".to_owned(),
        n if n < 0 => format!("قبل {} من", words::span(i64::from(-n) * 60_000)),
        n => format!("بعد {} من", words::span(i64::from(n) * 60_000)),
    };
    let times = names(&TIMES, &bell.times);
    let days = if bell.days == [true; 7] {
        "كل يوم".to_owned()
    } else {
        names(&DAYS, &bell.days)
    };
    format!("{when} {times}، {days}")
}

impl Screens {
    pub(crate) fn paint_bells(&self) {
        let bells: Vec<Bell> = self
            .state()
            .set
            .reminders
            .iter()
            .map(|r| Bell {
                name: r.name.as_str().into(),
                text: tell(r).into(),
                on: r.on,
            })
            .collect();
        self.app(|a| a.set_bells(list(bells)));
    }

    fn paint_bell(&self) {
        let bell = self.state().bell.bell.clone();
        self.app(|a| {
            a.set_bell_times(list(bell.times));
            a.set_bell_days(list(bell.days));
            a.set_bell_minutes(settings::minutes(bell.minutes.abs()).into());
            a.set_bell_side(if bell.minutes > 0 { 1 } else { -1 });
            a.set_bell_call(match bell.call {
                Call::Adhan => 0,
                Call::Tone => 1,
                Call::Notice | Call::Off => 2,
            });
        });
    }

    pub(crate) fn bell_open(&self, which: i32) {
        let (name, kept) = {
            let mut s = self.state();
            let at = usize::try_from(which).ok();
            let bell = at.and_then(|k| s.set.reminders.get(k).cloned());
            s.bell = Edit {
                at: at.filter(|_| bell.is_some()),
                bell: bell.unwrap_or_default(),
            };
            (s.bell.bell.name.clone(), s.bell.at.is_some())
        };
        self.app(|a| {
            a.set_bell_name(name.into());
            a.set_bell_kept(kept);
            a.set_sheet("bell".into());
        });
        self.paint_bell();
    }

    pub(crate) fn bell_toggle(&self, which: usize) {
        self.change(|s| {
            if let Some(bell) = s.reminders.get_mut(which) {
                bell.on = !bell.on;
            }
        });
    }

    /// Whether `what` was about a reminder.
    pub(crate) fn bell_change(&self, what: &str, which: i32, by: i32) -> bool {
        let k = which.max(0) as usize;
        let mut s = self.state();
        let bell = &mut s.bell.bell;
        match what {
            "bell-time" => bell.times[k] = !bell.times[k],
            "bell-day" => bell.days[k] = !bell.days[k],
            "bell-side" => bell.minutes = bell.minutes.abs().max(1) * which,
            "bell-minutes" => {
                let side = if bell.minutes > 0 { 1 } else { -1 };
                let length = bell.minutes.abs();
                // By single minutes at first, then in fives.
                let step = if length + by.min(0) >= 10 { 5 } else { 1 };
                bell.minutes = (length + by * step).clamp(1, 180) * side;
            }
            "bell-call" => {
                bell.call = match which {
                    0 => Call::Adhan,
                    1 => Call::Tone,
                    _ => Call::Notice,
                }
            }
            "bell-save" => {
                drop(s);
                self.bell_save();
                return true;
            }
            "bell-delete" => {
                let at = s.bell.at;
                drop(s);
                if let Some(k) = at {
                    self.change(|s| {
                        s.reminders.remove(k);
                    });
                }
                self.sheet("bells");
                return true;
            }
            _ => return false,
        }
        drop(s);
        self.paint_bell();
        true
    }

    fn bell_save(&self) {
        let mut name = String::new();
        self.app(|a| name = a.get_bell_name().trim().to_owned());
        let (at, mut bell) = {
            let s = self.state();
            (s.bell.at, s.bell.bell.clone())
        };
        // With no prayer or day chosen it would never come.
        if bell.times == [false; 6] || bell.days == [false; 7] {
            self.app(|a| a.set_bell_problem("اختر صلاة واحدة ويومًا واحدًا على الأقل.".into()));
            return;
        }
        bell.name = if name.is_empty() {
            "تذكير".to_owned()
        } else {
            name
        };
        self.change(|s| match at {
            Some(k) => s.reminders[k] = bell,
            None => s.reminders.push(bell),
        });
        self.sheet("bells");
    }
}

const _: () = assert!(TIMES.len() == Time::ALL.len());
