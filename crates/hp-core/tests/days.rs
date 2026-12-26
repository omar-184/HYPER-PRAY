//! The Hijri calendar's days, the evening notices, the lasting notification
//! and the quiet moments for an update.

use hp_core::days::{self, Fast, Occasion};
use hp_core::settings::{Call, Settings};
use hp_core::{api, hijri, home, plan, words};
use jiff::ToSpan;
use jiff::civil::{Date, date};

const MINUTE: i64 = 60_000;

fn noon(day: Date) -> i64 {
    let day = day.at(12, 0, 0, 0).in_tz("Asia/Amman").unwrap();
    day.timestamp().as_millisecond()
}

#[test]
fn every_month_is_whole_and_follows_the_last() {
    for shift in -2..=2 {
        let mut next = hijri::civil(1440, 1, shift);
        for n in 0..12 * 60 {
            let (year, month) = days::turn(1440, 1, n);
            let all = days::month(year, month, shift);
            assert!(
                matches!(all.len(), 29 | 30),
                "{year}-{month}: {}",
                all.len()
            );
            for (d, day) in all.iter().enumerate() {
                assert_eq!(*day, next);
                let h = hijri::of(*day, shift);
                assert_eq!((h.year, h.month, h.day), (year, month, d as u8 + 1));
                next = next.tomorrow().unwrap();
            }
        }
    }
    assert_eq!(days::turn(1448, 1, -1), (1447, 12));
    assert_eq!(days::turn(1448, 12, 1), (1449, 1));
}

#[test]
fn occasions_fall_where_umm_al_qura_puts_them() {
    let found = days::ahead(date(2026, 5, 20), 0);
    assert_eq!(found[0], (Occasion::Arafah, date(2026, 5, 26)));
    assert_eq!(found[1], (Occasion::Adha, date(2026, 5, 27)));
    assert_eq!(found[2], (Occasion::NewYear, date(2026, 6, 16)));
    assert_eq!(found[3], (Occasion::Ashura, date(2026, 6, 25)));
    assert_eq!(found.len(), 6);
    // On the day itself it is today; a day later, a year away.
    assert_eq!(days::ahead(date(2026, 5, 27), 0)[0].0, Occasion::Adha);
    assert_ne!(days::ahead(date(2026, 5, 28), 0)[0].0, Occasion::Adha);
    // Where the month began a day later, so does the Eid.
    assert_eq!(
        days::ahead(date(2026, 5, 20), -1)[1],
        (Occasion::Adha, date(2026, 5, 28))
    );
}

#[test]
fn no_forbidden_day_is_ever_called_good_to_fast() {
    let mut day = date(2024, 1, 1);
    let mut forbidden = 0;
    while day < date(2044, 1, 1) {
        let h = hijri::of(day, 0);
        if matches!((h.month, h.day), (10, 1) | (12, 10..=13)) {
            assert_eq!(days::fast(day, h), None, "{day}");
            forbidden += 1;
        }
        day = day.tomorrow().unwrap();
    }
    assert!(forbidden > 100);
    // 14 Dhu al-Hijja is a white day; the 13th is not.
    let fast = |day: Date| days::fast(day, hijri::of(day, 0));
    assert_eq!(fast(date(2026, 5, 30)), None);
    assert_eq!(fast(date(2026, 5, 31)), Some(Fast::White));
    assert_eq!(fast(date(2026, 5, 26)), Some(Fast::Arafah));
    assert_eq!(fast(date(2026, 12, 28)), Some(Fast::Monday));
    assert_eq!(fast(date(2026, 12, 26)), None);
}

#[test]
fn the_evening_before_is_told_once_and_only_when_asked() {
    let eves = |s: &Settings, day: Date| -> Vec<(String, String)> {
        plan::events(s, noon(day))
            .into_iter()
            .filter(|e| e.title.starts_with("غدًا"))
            .inspect(|e| assert_eq!(e.call, Call::Notice))
            .take_while(|e| e.at < noon(day.tomorrow().unwrap()))
            .map(|e| (e.title, e.text))
            .collect()
    };
    let day = date(2026, 5, 25);
    assert_eq!(eves(&Settings::default(), day), []);
    let mut s = Settings {
        eve_occasions: true,
        ..Settings::default()
    };
    assert_eq!(
        eves(&s, day),
        [("غدًا يوم عرفة".to_owned(), "٩ ذو الحجة ١٤٤٧".to_owned())]
    );
    s.eve_fasts = true;
    assert_eq!(eves(&s, day).len(), 1);
    assert!(eves(&s, day)[0].1.starts_with("صيام يوم عرفة"));
    // The Eid is told, and fasting it is not suggested.
    let eid = eves(&s, date(2026, 5, 26));
    assert_eq!(eid[0], ("غدًا عيد الأضحى".into(), "١٠ ذو الحجة ١٤٤٧".into()));
    // In Ramadan there is no reminder to fast each evening.
    let ramadan = days::ahead(date(2026, 12, 25), 0)[0];
    assert_eq!(ramadan.0, Occasion::Ramadan);
    assert_eq!(eves(&s, ramadan.1), []);
    // It comes after Maghrib, not over its adhan.
    let all = plan::events(&s, noon(day));
    let maghrib = all.iter().find(|e| e.title.contains("المغرب")).unwrap();
    let eve = all.iter().find(|e| e.title.starts_with("غدًا")).unwrap();
    assert_eq!(eve.at - maghrib.at, 30 * MINUTE);
}

#[test]
fn the_bar_always_counts_to_the_next_prayer() {
    let s = Settings::default();
    let mut now = noon(date(2026, 12, 25));
    let end = now + 48 * 60 * MINUTE;
    while now < end {
        let bar = home::bar(&s, now);
        assert!(bar.at > now);
        assert_eq!(bar.rows.len(), 5);
        let next: Vec<_> = bar.rows.iter().filter(|r| r.current).collect();
        assert_eq!(next.len(), 1);
        assert_eq!((next[0].name, next[0].at), (bar.name, bar.at));
        now += 7 * MINUTE;
    }
    // Straight after a prayer it already counts to the one after it.
    let bar = home::bar(&s, now);
    assert_ne!(home::bar(&s, bar.at).name, bar.name);
}

#[test]
fn an_update_waits_for_a_quiet_moment() {
    let mut s = Settings::default();
    let next = plan::prayers(&s, noon(date(2026, 12, 25))).1.at;
    for (minutes, calm) in [
        (-40, true),
        (-19, false),
        (0, false),
        (14, false),
        (16, true),
    ] {
        assert_eq!(plan::calm(&s, next + minutes * MINUTE), calm, "{minutes}");
    }
    s.quiet_on = true;
    assert!(!plan::calm(&s, next + 30 * MINUTE));
    // The Friday prayer is silent for an hour and a half.
    assert!(!plan::calm(&s, next + 80 * MINUTE));
    assert!(plan::calm(&s, next + 100 * MINUTE));
}

#[test]
fn days_and_months_in_words() {
    assert_eq!(words::away(0), "اليوم");
    assert_eq!(words::away(2), "بعد يومين");
    assert_eq!(words::away(45), "بعد ٤٥ يومًا");
    let day = date(2026, 12, 25);
    assert_eq!(words::months(day, day), "ديسمبر ٢٠٢٦");
    assert_eq!(
        words::months(day, day.saturating_add(20.days())),
        "ديسمبر ٢٠٢٦ – يناير ٢٠٢٧"
    );
}

#[test]
fn android_can_ask_for_all_of_it() {
    let ask = |q: &str| -> serde_json::Value { serde_json::from_str(&api::answer(q)).unwrap() };
    let bar = ask(r#"{"ask":"bar","dir":"/nowhere","now":1798194000000}"#);
    assert_eq!(bar["rows"].as_array().unwrap().len(), 5);
    assert!(ask(r#"{"ask":"calm","dir":"/nowhere","now":1}"#)["calm"].is_boolean());
    assert!(ask(r#"{"ask":"release","reply":"x","end":".apk"}"#)["file"].is_null());
    assert_eq!(
        ask(r#"{"ask":"plan","dir":"/nowhere","now":1}"#)["bar"],
        true
    );
}
