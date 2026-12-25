//! The settings on the screen, and the list of cities.

use hp_core::cities;
use hp_core::plan::{Event, Kind};
use hp_core::settings::{ADHAN, Call, Look, Settings};
use hp_core::words;

use crate::ui::Town;
use crate::{Screens, list};

/// A shift such as +٣; nothing when there is none.
pub(crate) fn signed(n: i32) -> String {
    let number = words::digits(&n.abs().to_string());
    match n {
        0 => String::new(),
        // Isolated, so that the sign stays on the number's left.
        1.. => format!("\u{2066}+{number}\u{2069}"),
        _ => format!("\u{2066}−{number}\u{2069}"),
    }
}

/// How a time is announced, in words.
pub(crate) fn call(call: Call) -> &'static str {
    match call {
        Call::Adhan => "أذان",
        Call::Tone => "صوت قصير",
        Call::Notice => "إشعار",
        Call::Off => "بلا تنبيه",
    }
}

pub(crate) fn minutes(n: i32) -> String {
    format!("{} د", words::digits(&n.to_string()))
}

/// So many minutes before or after the adhan.
fn from_adhan(n: i32) -> String {
    match n {
        0 => "مع الأذان".to_owned(),
        1.. => format!("بعد {}", minutes(n)),
        _ => format!("قبل {}", minutes(-n)),
    }
}

impl Screens {
    /// Changes the settings, keeps them, and sets the alarms by them.
    pub(crate) fn change(&self, change: impl FnOnce(&mut Settings)) {
        let kept = {
            let mut s = self.state();
            change(&mut s.set);
            s.set = std::mem::take(&mut s.set).tidy();
            s.set.save(&s.dir).is_ok()
        };
        if !kept {
            self.app(|a| a.set_notice("تعذّر حفظ الإعدادات على هذا الجهاز.".into()));
        }
        self.host().changed();
        self.apply_look();
        self.paint();
        self.paint_settings();
        self.paint_missing();
    }

    pub(crate) fn changed(&self, what: &str, which: i32, by: i32) {
        if self.bell_change(what, which, by) {
            return;
        }
        let k = which.max(0) as usize;
        match what {
            "adjust" => self.change(|s| s.adjust[k] += by),
            "zero" => self.change(|s| s.adjust = [0; 5]),
            "hijri" => self.change(|s| s.hijri += by),
            "call" => self.change(|s| {
                s.calls[k] = match s.calls[k] {
                    Call::Adhan => Call::Tone,
                    Call::Tone => Call::Notice,
                    Call::Notice => Call::Off,
                    Call::Off => Call::Adhan,
                }
            }),
            "adhan" => self.host().choose_adhan(),
            "adhan-none" => {
                let file = self.state().dir.join(ADHAN);
                let _ = std::fs::remove_file(file);
                self.change(|s| s.adhan = None);
            }
            "test" => {
                let event = Event {
                    kind: Kind::Prayer,
                    at: self.now(),
                    call: Call::Adhan,
                    title: "تجربة الأذان".to_owned(),
                    text: String::new(),
                };
                self.host().announce(&event);
                if !self.host().is_phone() {
                    self.app(|a| a.set_notice("تجربة الأذان. اضغط هنا للإيقاف".into()));
                }
            }
            "quiet" => {
                self.change(|s| s.quiet_on = !s.quiet_on);
                let (on, host) = {
                    let s = self.state();
                    (s.set.quiet_on, s.host.clone())
                };
                // Silence needs the person's leave in Android's settings.
                if on && !host.missing().is_empty() {
                    host.allow();
                }
            }
            "vibrate" => self.change(|s| s.quiet_vibrate = !s.quiet_vibrate),
            "quiet-start" => self.change(|s| {
                let start = s.quiet[0].start + by;
                for q in s.quiet.iter_mut().chain([&mut s.quiet_friday]) {
                    q.start = start;
                }
            }),
            "quiet-minutes" => self.change(|s| {
                let q = s.quiet.get_mut(k).unwrap_or(&mut s.quiet_friday);
                q.minutes += by;
            }),
            "look" => self.change(|s| {
                s.look = match which {
                    1 => Look::Paper,
                    2 => Look::Panel,
                    _ => Look::Sky,
                }
            }),
            "buzz" => {
                self.change(|s| s.buzz = !s.buzz);
                self.buzz(&[20]);
            }
            "flip" => self.change(|s| s.flip = !s.flip),
            "bar" => self.change(|s| s.bar = !s.bar),
            "eve-occasions" => self.change(|s| s.eve_occasions = !s.eve_occasions),
            "eve-fasts" => self.change(|s| s.eve_fasts = !s.eve_fasts),
            "update" => {
                self.change(|s| s.update = !s.update);
                let on = self.state().set.update;
                if on {
                    self.update_now();
                } else {
                    self.app(|a| a.set_update_note("".into()));
                }
            }
            "update-now" => self.update_now(),
            _ => {}
        }
    }

    fn update_now(&self) {
        self.app(|a| a.set_update_note("جارٍ البحث عن تحديث…".into()));
        self.host().update();
    }

    pub(crate) fn paint_settings(&self) {
        let s = self.state();
        let set = s.set.clone();
        drop(s);
        let city = cities::find(&set.city);
        self.app(|a| {
            a.set_by(
                format!(
                    "محسوبة على طريقة {}، وتتغير كل يوم وحدها. إن اختلف أذان مسجدك فعدّل الدقائق.",
                    city.rule.by
                )
                .into(),
            );
            a.set_flip(set.flip);
            a.set_bar(set.bar);
            a.set_update(set.update);
            a.set_version(words::digits(hp_core::release::VERSION).into());
            a.set_eve_occasions(set.eve_occasions);
            a.set_eve_fasts(set.eve_fasts);
            a.set_adjusted(set.adjust != [0; 5]);
            a.set_buzz(set.buzz);
            a.set_adhan_own(set.adhan.is_some());
            a.set_adhan(set.adhan.as_deref().unwrap_or("أذان التطبيق").into());
            a.set_quiet_on(set.quiet_on);
            a.set_quiet_vibrate(set.quiet_vibrate);
            a.set_quiet_start(from_adhan(set.quiet[0].start).into());
            a.set_quiet_friday(minutes(set.quiet_friday.minutes).into());
        });
        self.paint_bells();
    }

    pub(crate) fn paint_towns(&self) {
        let (query, here) = {
            let s = self.state();
            (s.query.clone(), s.set.city.clone())
        };
        let mut towns = Vec::new();
        let mut land = "";
        for city in cities::search(&query) {
            let first = city.land() != land;
            if query.trim().is_empty() && first {
                land = city.land();
                towns.push(Town {
                    name: land.into(),
                    head: true,
                    ..Town::default()
                });
            }
            towns.push(Town {
                id: city.id.as_str().into(),
                name: city.name.as_str().into(),
                land: if query.trim().is_empty() {
                    "".into()
                } else {
                    city.land().into()
                },
                chosen: city.id == here,
                first: first && query.trim().is_empty() || towns.is_empty(),
                ..Town::default()
            });
        }
        self.app(|a| a.set_towns(list(towns)));
    }

    pub(crate) fn choose_town(&self, id: &str) {
        let mut back = false;
        self.app(|a| back = a.get_sheet() == "city-set");
        self.change(|s| {
            if s.city != id {
                s.city = id.to_owned();
                s.adjust = [0; 5];
            }
        });
        self.arrive(true);
        self.paint_towns();
        self.sheet(if back { "set" } else { "" });
    }
}
