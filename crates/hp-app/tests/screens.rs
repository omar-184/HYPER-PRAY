//! Drives the real screens without a display: what a person taps, what is
//! kept, and that nothing is cut off at any size. With HP_SHOTS set to a
//! folder, pictures of every screen are left there.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use hp_app::Screens;
use hp_app::host::Host;
use hp_app::ui::{App, AppWindow, Look};
use hp_core::marks::Marks;
use hp_core::plan::Event;
use hp_core::settings::{Call, Settings};
use i_slint_backend_testing::{TestingBackend, TestingBackendOptions};
use slint::{ComponentHandle, Model, PhysicalSize};

/// 25 December 2026, a Friday, 13:20 in Amman: after the noon adhan.
const FRIDAY: i64 = 1_798_194_000_000;

#[derive(Default)]
struct Hand {
    now: Cell<i64>,
    phone: Cell<bool>,
    done: RefCell<Vec<String>>,
}

impl Host for Hand {
    fn now(&self) -> i64 {
        self.now.get()
    }
    fn is_phone(&self) -> bool {
        self.phone.get()
    }
    fn changed(&self) {
        self.done.borrow_mut().push("changed".into());
    }
    fn buzz(&self, pattern: &[i64]) {
        self.done
            .borrow_mut()
            .push(format!("buzz {}", pattern.len()));
    }
    fn announce(&self, event: &Event) {
        self.done.borrow_mut().push(event.title.clone());
    }
    fn leave(&self) {
        self.done.borrow_mut().push("leave".into());
    }
}

struct Test {
    ui: AppWindow,
    hand: Rc<Hand>,
    dir: PathBuf,
    _screens: Screens,
}

fn open(name: &str, size: (u32, u32), set: impl FnOnce(&mut Settings)) -> Test {
    thread_local!(static ONCE: Cell<bool> = const { Cell::new(false) });
    if !ONCE.replace(true) {
        slint::platform::set_platform(Box::new(TestingBackend::new(TestingBackendOptions {
            mock_time: true,
            renderer_name: Some("software".into()),
            ..Default::default()
        })))
        .unwrap();
    }
    let dir = std::env::temp_dir().join(format!("hp-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut settings = Settings::default();
    set(&mut settings);
    settings.save(&dir).unwrap();
    let hand = Rc::new(Hand::default());
    hand.now.set(FRIDAY);
    hand.phone.set(true);
    let (ui, screens) = hp_app::open(dir.clone(), hand.clone()).unwrap();
    ui.window().set_size(PhysicalSize::new(size.0, size.1));
    ui.show().unwrap();
    let test = Test {
        ui,
        hand,
        dir,
        _screens: screens,
    };
    test.wait(50);
    test
}

impl Test {
    fn app(&self) -> App<'_> {
        self.ui.global::<App>()
    }

    /// Lets both clocks run: the animations' and the springs'.
    fn wait(&self, ms: u64) {
        let step = 16;
        for _ in 0..ms.div_ceil(step) {
            std::thread::sleep(Duration::from_millis(1));
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(step));
        }
    }

    /// Until the page stands still.
    fn still(&self) {
        for _ in 0..200 {
            std::thread::sleep(Duration::from_millis(8));
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(8));
            if self.app().get_offset() == 0.0 {
                return;
            }
        }
        panic!("the page never came to rest");
    }

    fn shot(&self, name: &str) {
        let Some(folder) = std::env::var_os("HP_SHOTS") else {
            return;
        };
        let shot = self.ui.window().take_snapshot().unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        image::save_buffer(
            Path::new(&folder).join(format!("{name}.png")),
            shot.as_bytes(),
            shot.width(),
            shot.height(),
            image::ColorType::Rgba8,
        )
        .unwrap();
    }

    fn sheet(&self, name: &str) {
        self.app().set_sheet(name.into());
        self.wait(500);
    }

    fn kept(&self) -> Settings {
        Settings::load(&self.dir)
    }
}

impl Drop for Test {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn every_screen(size: (u32, u32), name: &str) {
    {
        let t = open(name, size, |s| {
            s.reminders.push(hp_core::settings::Reminder {
                name: "سورة الكهف".into(),
                times: [false, false, true, false, false, false],
                days: [false, false, false, false, true, false, false],
                minutes: -60,
                ..Default::default()
            });
            s.quiet_on = true;
            s.adjust[1] = 3;
        });
        t.shot(&format!("{name}-1-home"));
        t.app().set_adhkar(true);
        t.wait(100);
        t.shot(&format!("{name}-2-first"));
        // Every page: its words are inside the room they have.
        let mut n = 2;
        loop {
            let here = t.app().get_here();
            assert!(here.size >= 24.0, "{size:?} {}", here.words);
            if !here.scrolls && here.kind != 5 {
                t.ui.set_ruler(here.clone());
                t.ui.set_ruler_size(here.size);
                t.ui.set_ruler_width(t.ui.get_room_width());
                let dial = if t.app().get_dial().long {
                    t.ui.get_room_dial_small()
                } else {
                    t.ui.get_room_dial()
                };
                let room = t.ui.get_room_tall() - t.ui.get_room_top() - dial;
                let tall = t.ui.get_ruler_height();
                assert!(tall <= room, "{size:?}: {tall} in {room}: {}", here.words);
            }
            if here.kind == 5 {
                break;
            }
            t.app().invoke_turn(1);
            t.still();
            n += 1;
            if ["mukhlisin", "tasbih", "kursi", "nas"].iter().any(|id| {
                hp_core::adhkar::find(id)
                    .is_some_and(|d| d.text == t.app().get_here().words.as_str())
            }) {
                t.shot(&format!("{name}-2-page{n}"));
            }
        }
        t.wait(700);
        t.shot(&format!("{name}-2-page-end"));
        t.app().set_card(true);
        t.wait(400);
        t.shot(&format!("{name}-3-card"));
        t.app().set_card(false);
        for sheet in [
            "log", "cal", "panel", "set", "city", "bells", "bell", "qibla", "sync",
        ] {
            t.sheet(sheet);
            t.shot(&format!("{name}-4-{sheet}"));
        }
        if name == "phone" {
            // The long sheets, all of them at once.
            t.ui.window().set_size(PhysicalSize::new(size.0, 2300));
            for sheet in ["set", "panel", "bell", "cal"] {
                t.sheet(sheet);
                t.shot(&format!("long-{sheet}"));
            }
        }
    }
}

#[test]
fn every_screen_on_a_small_phone() {
    every_screen((360, 640), "small");
}

#[test]
fn every_screen_on_a_phone() {
    every_screen((390, 844), "phone");
}

#[test]
fn every_screen_sideways() {
    every_screen((844, 390), "sideways");
}

#[test]
fn every_screen_on_a_computer() {
    every_screen((1280, 800), "desktop");
}

#[test]
fn the_three_looks_by_day_and_night() {
    use hp_core::settings::Look as L;
    for (look, name) in [(L::Sky, "sky"), (L::Paper, "paper"), (L::Panel, "panel")] {
        for dark in [false, true] {
            let t = open("look", (390, 844), |s| s.look = look);
            let l = t.ui.global::<Look>();
            l.set_force_dark(dark);
            l.set_force_light(!dark);
            let tone = if dark { "dark" } else { "light" };
            t.wait(100);
            t.shot(&format!("look-{name}-{tone}-home"));
            t.app().set_adhkar(true);
            t.wait(100);
            t.shot(&format!("look-{name}-{tone}-adhkar"));
            t.sheet("set");
            t.shot(&format!("look-{name}-{tone}-set"));
        }
    }
}

#[test]
fn counting_to_the_end_marks_the_prayer() {
    let t = open("count", (390, 844), |_| {});
    t.app().set_adhkar(true);
    let day = hp_core::plan::prayers(&t.kept(), FRIDAY).0.day;
    let mut taps = 0;
    while t.app().get_here().kind != 5 {
        // As a person does: a tap, and the page turns by itself.
        std::thread::sleep(Duration::from_millis(2));
        t.app().invoke_tap();
        let dial = t.app().get_dial();
        if dial.done {
            std::thread::sleep(Duration::from_millis(620));
            i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(440));
            t.still();
        }
        taps += 1;
        assert!(taps < 400, "never finished");
    }
    assert!(t.app().get_prayer_done());
    assert!(Marks::load(&t.dir).unwrap().done(day, 1));
    assert_eq!(t.app().get_here().words, "تَقَبَّلَ اللهُ");
    assert!(t.hand.done.borrow().iter().any(|d| d == "buzz 5"));
    // Taking it back takes the mark off.
    t.app().invoke_undo();
    t.still();
    assert!(!Marks::load(&t.dir).unwrap().done(day, 1));
}

#[test]
fn a_finger_turns_the_page_and_a_tap_counts() {
    let t = open("finger", (390, 844), |_| {});
    t.app().set_adhkar(true);
    let first = t.app().get_here().words;
    let send = |kind, x| {
        t.app().invoke_finger(kind, x, 0.5, 0.025);
        std::thread::sleep(Duration::from_millis(10));
    };
    // A tap counts one.
    send(0, 0.5);
    send(2, 0.5);
    assert_eq!(t.app().get_dial().number, "١");
    // Pulled a little and let go slowly, it goes back.
    send(0, 0.3);
    for x in [0.34, 0.4, 0.42] {
        send(1, x);
    }
    assert!(t.app().get_offset() > 0.05);
    std::thread::sleep(Duration::from_millis(120));
    send(1, 0.42);
    send(2, 0.42);
    t.still();
    assert_eq!(t.app().get_here().words, first);
    // To the right is forward, as the page of an Arabic book.
    send(0, 0.2);
    for x in [0.24, 0.4, 0.6, 0.85] {
        send(1, x);
    }
    send(2, 0.85);
    t.still();
    assert_ne!(t.app().get_here().words, first);
    // And to the left is back.
    send(0, 0.8);
    for x in [0.76, 0.6, 0.4, 0.15] {
        send(1, x);
    }
    send(2, 0.15);
    t.still();
    assert_eq!(t.app().get_here().words, first);
}

#[test]
fn settings_are_kept_and_the_alarms_follow() {
    let t = open("settings", (390, 844), |_| {});
    let a = t.app();
    let before = a.get_prayers().row_data(1).unwrap().clock;
    a.invoke_change("adjust".into(), 1, 1);
    assert_eq!(t.kept().adjust[1], 1);
    assert_ne!(a.get_prayers().row_data(1).unwrap().clock, before);
    a.invoke_change("call".into(), 0, 1);
    assert_eq!(t.kept().calls[0], Call::Tone);
    a.invoke_change("quiet".into(), 0, 0);
    a.invoke_change("quiet-minutes".into(), 5, -5);
    assert!(t.kept().quiet_on);
    assert_eq!(t.kept().quiet_friday.minutes, 85);
    a.invoke_change("hijri".into(), 0, 1);
    assert_eq!(t.kept().hijri, 1);
    assert_eq!(
        t.hand
            .done
            .borrow()
            .iter()
            .filter(|d| *d == "changed")
            .count(),
        5
    );
    // Another city starts without the old one's minutes.
    a.set_sheet("city-set".into());
    t.wait(50);
    a.invoke_find("القاهره".into());
    assert_eq!(a.get_towns().row_count(), 1);
    a.invoke_choose_town("EG.Cairo".into());
    assert_eq!(
        (t.kept().city.as_str(), t.kept().adjust),
        ("EG.Cairo", [0; 5])
    );
    assert_eq!(a.get_city(), "القاهرة");
    assert_eq!(a.get_sheet(), "set");
}

#[test]
fn a_reminder_is_written_and_removed() {
    let t = open("bell", (390, 844), |_| {});
    let a = t.app();
    a.invoke_bell_open(-1);
    a.invoke_change("bell-save".into(), 0, 0);
    assert!(
        t.kept().reminders.is_empty(),
        "one with no prayer never comes"
    );
    a.set_bell_name("الإقامة".into());
    a.invoke_change("bell-time".into(), 2, 0);
    a.invoke_change("bell-side".into(), 1, 0);
    a.invoke_change("bell-minutes".into(), 0, 1);
    a.invoke_change("bell-save".into(), 0, 0);
    let kept = t.kept().reminders;
    assert_eq!((kept[0].name.as_str(), kept[0].minutes), ("الإقامة", 20));
    a.invoke_bell_toggle(0);
    assert!(!t.kept().reminders[0].on);
    a.invoke_bell_open(0);
    a.invoke_change("bell-delete".into(), 0, 0);
    assert!(t.kept().reminders.is_empty());
}

#[test]
fn the_next_prayer_comes_while_the_app_is_open() {
    let t = open("next", (390, 844), |_| {});
    let next = hp_core::plan::prayers(&t.kept(), FRIDAY).1.at;
    // At home the new prayer simply takes the old one's place.
    assert_eq!(t.app().get_prayer(), "الجمعة");
    t.hand.now.set(next + 1000);
    t.wait(1100);
    assert_eq!(t.app().get_prayer(), "العصر");
    // In the middle of the adhkar it is only told.
    t.app().set_adhkar(true);
    let after = hp_core::plan::prayers(&t.kept(), next + 1000).1.at;
    t.hand.now.set(after - 1000);
    t.app().invoke_tap();
    t.hand.now.set(after + 1000);
    t.wait(1100);
    assert_eq!(t.app().get_prayer(), "العصر");
    assert_eq!(t.app().get_arrived(), "دخل وقت المغرب");
    t.app().invoke_go_now();
    assert_eq!(t.app().get_prayer(), "المغرب");
    assert_eq!(t.app().get_arrived(), "");
}

#[test]
fn back_closes_one_thing_at_a_time() {
    let t = open("back", (390, 844), |_| {});
    t.app().set_adhkar(true);
    t.sheet("city-set");
    t.ui.invoke_escape();
    assert_eq!(t.app().get_sheet(), "set");
    t.ui.invoke_escape();
    assert_eq!(t.app().get_sheet(), "");
    assert!(t.app().get_adhkar());
    t.ui.invoke_escape();
    assert!(!t.app().get_adhkar());
    t.ui.invoke_escape();
    assert_eq!(t.hand.done.borrow().last().unwrap(), "leave");
}

#[test]
fn a_mark_from_another_device_shows_at_once() {
    let t = open("other", (390, 844), |_| {});
    let day = hp_core::plan::prayers(&t.kept(), FRIDAY).0.day;
    hp_core::marks::update(&t.dir, |m| m.set(day, 1, true, FRIDAY)).unwrap();
    t.wait(1100);
    assert!(t.app().get_prayer_done());
    t.sheet("log");
    assert!(t.app().get_chosen_marks().row_data(1).unwrap().done);
    t.app().invoke_mark(1);
    assert!(!Marks::load(&t.dir).unwrap().done(day, 1));
    t.app().invoke_month_by(1);
    assert!(!t.app().get_later(), "the future has no record");
}

#[test]
fn the_first_time_it_asks_for_the_city() {
    let t = open("first", (390, 844), |_| {});
    let dir = t.dir.join("new");
    let (ui, _screens) = hp_app::open(dir, t.hand.clone()).unwrap();
    assert_eq!(ui.global::<App>().get_sheet(), "city");
}

#[test]
fn a_code_on_the_screen_pairs_two_devices() {
    let t = open("pair", (390, 844), |_| {});
    let a = t.app();
    assert!(!a.get_paired());
    a.invoke_sync("invite".into());
    let code = a.get_code();
    assert_eq!(code.chars().count(), 9, "{code} {}", a.get_sync_note());
    // The other device: typed as it is shown, space and ٠١٢ included.
    let other = t.dir.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let day = hp_core::plan::prayers(&t.kept(), FRIDAY).0.day;
    hp_core::marks::update(&other, |m| m.set(day, 0, true, FRIDAY)).unwrap();
    let here = [([127, 0, 0, 1], hp_sync::PORT).into()];
    hp_sync::pair_at(&other, &code, &here).unwrap();
    t.wait(1100);
    assert!(a.get_paired());
    assert_eq!(a.get_code(), "");
    // Its marks arrive on this screen.
    hp_sync::sync_at(&other, &here).unwrap();
    t.wait(1100);
    assert!(a.get_prayers().row_data(0).unwrap().done);
    a.invoke_sync("unpair".into());
    assert!(!a.get_paired());
}

/// A busy phone may tell of a whole swipe in one move, or only at its end.
#[test]
fn a_swipe_told_in_few_steps_still_turns() {
    for (between, tell_move, to) in [
        (0, true, 0.9),
        (150, true, 0.9),
        (150, false, 0.9),
        (60, true, 0.5),
    ] {
        let t = open("swipe", (390, 844), |_| {});
        let a = t.app();
        a.set_adhkar(true);
        let before = a.get_here().words;
        a.invoke_finger(0, 0.2, 1.0, 0.026);
        std::thread::sleep(Duration::from_millis(between));
        if tell_move {
            a.invoke_finger(1, to, 1.0, 0.026);
        }
        a.invoke_finger(2, to, 1.0, 0.026);
        t.still();
        assert_ne!(a.get_here().words, before, "{between} {tell_move} {to}");
    }
}

/// The adhan can be ended from any screen, not only at home.
#[test]
fn what_is_due_is_shown_over_everything() {
    use i_slint_backend_testing::ElementHandle;
    let t = open("notice", (360, 640), |_| {});
    t.hand.phone.set(false);
    let a = t.app();
    let banner =
        || ElementHandle::find_by_accessible_label(&t.ui, "تجربة الأذان. اضغط هنا للإيقاف").count();
    for sheet in ["", "set"] {
        t.sheet(sheet);
        a.set_adhkar(sheet.is_empty());
        a.invoke_change("test".into(), 0, 0);
        t.wait(100);
        assert!(banner() > 0, "{sheet}");
        t.shot(&format!("notice-{sheet}"));
        a.invoke_notice_done();
        t.wait(50);
        assert_eq!(banner(), 0);
    }
}

#[test]
fn the_calendar_turns_and_shows_any_day() {
    let t = open("moon", (390, 844), |_| {});
    let a = t.app();
    t.sheet("cal");
    assert_eq!(a.get_cal_month(), "رجب ١٤٤٨");
    let today = |a: &App| a.get_cal_days().iter().filter(|d| d.today).count();
    assert_eq!(today(&a), 1);
    assert!(a.get_cal_day().starts_with("الجمعة، ٢٥ ديسمبر"));
    let friday: Vec<_> = a.get_cal_times().iter().map(|r| r.clock).collect();
    // Two months on: Ramadan, its first day an occasion.
    a.invoke_cal_by(1);
    a.invoke_cal_by(1);
    assert_eq!(a.get_cal_month(), "رمضان ١٤٤٨");
    assert_eq!(today(&a), 0);
    assert_eq!(a.get_cal_note(), "أول رمضان، شهر رمضان");
    let first = a
        .get_cal_days()
        .iter()
        .find(|d| !d.text.is_empty())
        .unwrap();
    assert_eq!((first.kind, first.chosen), (1, true));
    let ramadan: Vec<_> = a.get_cal_times().iter().map(|r| r.clock).collect();
    assert_eq!(ramadan.len(), 6);
    assert_ne!(ramadan, friday);
    t.shot("phone-5-ramadan");
    // An occasion in the list opens its own month.
    let adha = a
        .get_cal_ahead()
        .iter()
        .find(|o| o.name == "عيد الأضحى")
        .unwrap();
    a.invoke_cal_choose(adha.id);
    assert_eq!(a.get_cal_month(), "ذو الحجة ١٤٤٨");
    assert_eq!(a.get_cal_note(), "عيد الأضحى، لا يُصام هذا اليوم");
}

#[test]
fn the_new_switches_are_kept() {
    let t = open("switches", (390, 844), |_| {});
    let a = t.app();
    for what in ["flip", "bar", "eve-occasions", "eve-fasts", "update"] {
        a.invoke_change(what.into(), 0, 0);
    }
    let s = t.kept();
    assert_eq!((s.flip, s.bar, s.update), (false, false, false));
    assert_eq!((s.eve_occasions, s.eve_fasts), (true, true));
    assert_eq!((a.get_flip(), a.get_eve_fasts()), (false, true));
}
