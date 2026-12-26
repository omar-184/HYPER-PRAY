//! The core, checked against the adhkar app's engine, the Ministry's own
//! timetable, and the ways people use it.

use hp_core::settings::{Call, Quiet, Reminder, Settings};
use hp_core::times::Time;
use hp_core::{api, cities, hijri, home, plan, qibla, times};
use jiff::civil::{Date, date};

const MIN: i64 = 60_000;

/// Milliseconds of a clock time in Jordan.
fn at(day: Date, h: i64, m: i64) -> i64 {
    let zero = day.to_zoned(jiff::tz::TimeZone::UTC).unwrap();
    zero.timestamp().as_millisecond() + (h * 60 + m - 180) * MIN
}

fn hm(day: Date, ms: i64) -> String {
    let m = (ms - at(day, 0, 0)) / MIN;
    format!("{:02}:{:02}", m / 60, m % 60)
}

#[test]
fn every_city_agrees_with_the_adhkar_app() {
    let mut n = 0;
    for line in include_str!("times.csv").lines() {
        let f: Vec<&str> = line.split(',').collect();
        let day: Date = f[1].parse().unwrap();
        let zero = at(day, 3, 0);
        let got = times::of_day(cities::find(f[0]), day, &[0; 5]);
        for (time, want) in Time::PRAYERS.into_iter().zip(&f[2..]) {
            assert_eq!(
                ((got[time as usize] - zero) / MIN).to_string(),
                *want,
                "{line} {time:?}"
            );
            n += 1;
        }
    }
    assert_eq!(n, cities::all().len() * 12 * 5);
}

/// The Jordanian Ministry's published times for Amman, 10 to 19 November
/// 2026, in the order Fajr, Dhuhr, Asr, Maghrib, Isha.
const MINISTRY: &str = "\
10 05:36 12:21 15:19 17:46 19:04
11 05:37 12:21 15:18 17:46 19:03
12 05:38 12:21 15:18 17:45 19:03
13 05:39 12:21 15:17 17:44 19:02
14 05:39 12:21 15:17 17:44 19:02
15 05:40 12:21 15:17 17:43 19:01
16 05:41 12:21 15:16 17:43 19:01
17 05:42 12:22 15:16 17:42 19:01
18 05:42 12:22 15:16 17:42 19:00
19 05:43 12:22 15:15 17:41 19:00";

#[test]
fn amman_matches_the_ministry_to_the_minute() {
    for line in MINISTRY.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let day = date(2026, 11, f[0].parse().unwrap());
        let got = times::of_day(cities::find("JO.Amman"), day, &[0; 5]);
        let got = Time::PRAYERS.map(|t| hm(day, got[t as usize]));
        assert_eq!(got.join(" "), f[1..].join(" "), "{day}");
    }
}

#[test]
fn the_day_is_in_order_everywhere() {
    for city in cities::all() {
        for n in (0..365).step_by(7) {
            let day = date(2027, 1, 1).saturating_add(jiff::ToSpan::days(n));
            let t = times::of_day(city, day, &[0; 5]);
            assert!(t.is_sorted_by(|a, b| a < b), "{} {day} {t:?}", city.id);
        }
    }
}

#[test]
fn hijri_follows_umm_al_qura_and_the_shift() {
    let h = hijri::of(date(2026, 2, 18), 0);
    assert_eq!((h.year, h.month, h.day), (1447, 9, 1));
    let h = hijri::of(date(2026, 2, 18), -1);
    assert_eq!((h.month, h.day), (8, 29));
}

#[test]
fn qibla_points_the_right_way() {
    // Jordan lies north-north-west of Makkah; Jakarta far to its east.
    let from = |id| {
        let c = cities::find(id);
        qibla::bearing(c.lat, c.lng)
    };
    assert!(
        (from("JO.Amman") - 160.6).abs() < 0.5,
        "{}",
        from("JO.Amman")
    );
    assert!(
        (from("ID.Jakarta") - 295.2).abs() < 0.5,
        "{}",
        from("ID.Jakarta")
    );
    assert!((from("US.New York City") - 58.5).abs() < 0.5);
}

/// Amman, Wednesday 18 November 2026.
const DAY: Date = date(2026, 11, 18);

fn dhuhr() -> i64 {
    times::of_day(cities::find("JO.Amman"), DAY, &[0; 5])[Time::Dhuhr as usize]
}

#[test]
fn home_counts_up_for_half_an_hour_then_down() {
    let s = Settings::default();
    let h = home::at(&s, dhuhr());
    assert!(h.since && h.name == "الظهر" && h.prayer == 1);
    assert_eq!(h.until, dhuhr() + 30 * MIN);
    let h = home::at(&s, dhuhr() + 30 * MIN);
    assert!(!h.since && h.name == "العصر" && h.prayer == 1);
    assert_eq!(h.until, h.at);
    assert_eq!(h.rows.len(), 6);
    assert_eq!(h.rows.iter().filter(|r| r.current).count(), 1);
}

/// The night counts down to a dawn that is on the list.
#[test]
fn after_isha_home_lists_the_day_of_the_next_fajr() {
    let s = Settings::default();
    let isha = times::of_day(cities::find("JO.Amman"), DAY, &[0; 5])[Time::Isha as usize];
    let first = |h: &home::Home| h.rows.iter().position(|r| r.current);
    // While it counts up from Isha, that day stays.
    assert_eq!(first(&home::at(&s, isha + MIN)), Some(5));
    let h = home::at(&s, isha + 30 * MIN);
    assert_eq!((h.name, first(&h)), ("الفجر", Some(0)));
    assert_eq!((h.rows.len(), h.rows[0].at), (6, h.at));
}

#[test]
fn home_works_past_midnight_and_at_sunrise() {
    let s = Settings::default();
    let h = home::at(&s, at(DAY, 0, 30));
    assert!(!h.since && h.name == "الفجر" && h.prayer == 4);
    let rise = times::of_day(cities::find("JO.Amman"), DAY, &[0; 5])[1];
    assert_eq!(home::at(&s, rise - MIN).name, "الشروق");
    assert_eq!(home::at(&s, rise).name, "الظهر");
}

#[test]
fn friday_is_named() {
    let friday = date(2026, 11, 20);
    let h = home::at(&Settings::default(), at(friday, 12, 0));
    assert_eq!(h.name, "الجمعة");
}

#[test]
fn a_prayer_that_has_begun_is_not_called_again() {
    let s = Settings::default();
    let first = &plan::events(&s, dhuhr() - 1)[0];
    assert_eq!(
        (first.at, first.title.as_str()),
        (dhuhr(), "حان وقت صلاة الظهر")
    );
    assert!(plan::events(&s, dhuhr())[0].at > dhuhr());
}

#[test]
fn moving_a_prayer_moves_its_call_and_silence() {
    let mut s = Settings {
        quiet_on: true,
        ..Settings::default()
    };
    s.adjust[1] = 7;
    assert_eq!(plan::events(&s, dhuhr())[0].at, dhuhr() + 7 * MIN);
    assert_eq!(plan::silences(&s, dhuhr())[0].from, dhuhr() + 7 * MIN);
}

#[test]
fn reminders_come_on_their_days_only() {
    let mut s = Settings {
        calls: [Call::Off; 5],
        ..Settings::default()
    };
    s.reminders.push(Reminder {
        name: "سورة الكهف".into(),
        times: [false, false, true, false, false, false],
        minutes: -20,
        days: [false, false, false, false, true, false, false],
        ..Reminder::default()
    });
    let due = plan::events(&s, at(DAY, 6, 0));
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].text, "٢٠ دقيقة قبل الجمعة");
    let friday = date(2026, 11, 20);
    assert_eq!(hm(friday, due[0].at), "12:02");
}

#[test]
fn silence_is_off_until_asked_for_and_long_on_friday() {
    let mut s = Settings::default();
    assert!(plan::silences(&s, dhuhr()).is_empty());
    s.quiet_on = true;
    let one = plan::silences(&s, dhuhr() + 10 * MIN)[0];
    assert_eq!((one.from, one.until), (dhuhr(), dhuhr() + 45 * MIN));
    assert!(plan::silences(&s, dhuhr() + 45 * MIN)[0].from > dhuhr());
    let friday = date(2026, 11, 20);
    let one = plan::silences(&s, at(friday, 12, 10))[0];
    assert_eq!(one.until - one.from, 90 * MIN);
}

#[test]
fn silences_that_touch_become_one() {
    let mut s = Settings {
        quiet_on: true,
        ..Settings::default()
    };
    s.quiet[3] = Quiet {
        on: true,
        start: 0,
        minutes: 120,
    };
    let maghrib = times::of_day(cities::find("JO.Amman"), DAY, &[0; 5]);
    let one = plan::silences(&s, maghrib[4])[0];
    assert_eq!((one.from, one.until), (maghrib[4], maghrib[5] + 45 * MIN));
}

#[test]
fn settings_survive_and_damage_is_put_aside() {
    let dir = std::env::temp_dir().join(format!("hyper-pray-{}", std::process::id()));
    let mut s = Settings {
        city: "SA.Mecca".into(),
        ..Settings::default()
    };
    s.adjust[0] = 3;
    s.save(&dir).unwrap();
    assert_eq!(Settings::load(&dir), s);
    // A file from a version that knew less keeps what it has.
    std::fs::write(dir.join("settings.json"), r#"{"city":"JO.Amman"}"#).unwrap();
    assert_eq!(Settings::load(&dir).city, "JO.Amman");
    std::fs::write(dir.join("settings.json"), "{\"city\":").unwrap();
    assert_eq!(Settings::load(&dir), Settings::default());
    assert!(dir.join("settings.damaged.json").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn android_gets_answers_and_never_a_crash() {
    let ask = |q: &str| serde_json::from_str::<serde_json::Value>(&api::answer(q)).unwrap();
    let q = format!(r#"{{"ask":"plan","dir":"/nowhere","now":{}}}"#, dhuhr() - 1);
    let a = ask(&q);
    assert_eq!(a["events"][0]["kind"], "prayer");
    assert_eq!(a["events"][0]["call"], "adhan");
    assert_eq!(a["change"], dhuhr());
    assert!(ask("nonsense")["error"].is_string());
    for now in [i64::MIN, -1, i64::MAX] {
        ask(&format!(r#"{{"ask":"home","dir":"/nowhere","now":{now}}}"#));
    }
}

#[test]
fn a_city_is_found_however_it_is_written() {
    let ids = |q: &str| -> Vec<&str> { cities::search(q).iter().map(|c| &*c.id).collect() };
    assert_eq!(ids("").len(), 188);
    for q in ["عمان", "عمّان", "amman", "Amm"] {
        assert!(ids(q).contains(&"JO.Amman"), "{q}");
    }
    assert_eq!(ids("القاهره"), ["EG.Cairo"]);
    assert_eq!(ids("قاهرة"), ["EG.Cairo"]);
    assert!(ids("الاردن").len() > 10, "a country brings its cities");
    assert!(ids("zzz").is_empty());
    assert!(cities::all().iter().all(|c| c.land().chars().count() > 2));
}

#[test]
fn numbers_take_the_right_noun() {
    use hp_core::words::span;
    const M: i64 = 60_000;
    assert_eq!(span(M), "دقيقة");
    assert_eq!(span(2 * M), "دقيقتين");
    assert_eq!(span(5 * M), "٥ دقائق");
    assert_eq!(span(11 * M), "١١ دقيقة");
    assert_eq!(span(120 * M), "ساعتين");
    assert_eq!(span(195 * M), "٣ ساعات و١٥ دقيقة");
}
