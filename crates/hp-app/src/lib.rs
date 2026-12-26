//! The screens of HYPER-PRAY, shared by Android and Windows: what they show
//! comes from `hp-core`, and what a person does on them goes back to it.

#![cfg_attr(target_os = "android", allow(unsafe_code))]

mod adhkar;
#[cfg(target_os = "android")]
pub mod android;
mod bells;
mod calendar;
#[cfg(not(target_os = "android"))]
pub mod desktop;
pub mod host;
mod record;
mod settings;
mod sync;
#[cfg(not(target_os = "android"))]
mod update;

/// The screens as compiled from `ui/`.
#[allow(missing_docs, missing_debug_implementations, unreachable_pub)]
pub mod ui {
    slint::include_modules!();
}

use std::cell::{RefCell, RefMut};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use hp_core::plan::{self, Event};
use hp_core::settings::{Look, Settings};
use hp_core::wird::{Arrival, END, Tap, Undo, Wird};
use hp_core::{hijri, home, marks::Marks, words};
use jiff::civil::Date;
use slint::{
    ComponentHandle, Global, Model as _, ModelRc, SharedString, Timer, TimerMode, VecModel,
};

use host::Host;
use ui::{App, AppWindow, Prayer, Row, Said};

const NAMES: [hp_core::times::Time; 5] = {
    use hp_core::times::Time::*;
    [Fajr, Dhuhr, Asr, Maghrib, Isha]
};

/// A spring that brings the page to its place, from where the finger left it
/// and at the speed it had.
#[derive(Default)]
struct Glide {
    v: f32,
    response: f32,
    damping: f32,
    timer: Timer,
}

/// The finger on the words.
struct Finger {
    x: f32,
    y: f32,
    dragging: bool,
    scrolling: bool,
    /// Where the page was when the drag began.
    from: f32,
    trail: Vec<(Instant, f32)>,
}

impl Finger {
    /// Screens a second over the last tenth of a second.
    fn speed(&self) -> f32 {
        let Some(last) = self.trail.last() else {
            return 0.0;
        };
        // At least the last two places, however long the phone took between.
        let before = self.trail.len().saturating_sub(2);
        let first = self
            .trail
            .iter()
            .enumerate()
            .find(|(i, t)| *i == before || last.0 - t.0 < Duration::from_millis(90))
            .map(|(_, t)| t);
        first.map_or(0.0, |f| {
            let time = (last.0 - f.0).as_secs_f32();
            if time > 0.0 {
                (last.1 - f.1) / time
            } else {
                0.0
            }
        })
    }
}

type Fits = HashMap<(String, u32, u32), (f32, bool)>;

struct State {
    dir: PathBuf,
    host: Rc<dyn Host>,
    set: Settings,
    wird: Wird,
    marks: Marks,
    /// When the marks file last changed.
    marks_seen: Option<std::time::SystemTime>,
    offset: f32,
    glide: Glide,
    finger: Option<Finger>,
    /// The page that is going out while another comes in, and its side.
    leaving: Option<(String, i32)>,
    going: Timer,
    ticking: Timer,
    /// A tap left over from the last count must not count again.
    quiet: Option<Instant>,
    turned: Option<Instant>,
    taps: u32,
    touched: i64,
    seen: Option<(Date, usize)>,
    until: i64,
    fits: Fits,
    month: Date,
    chosen: Date,
    /// The Hijri month on the calendar, and the day chosen there.
    moon: (i32, u8),
    moon_day: Date,
    query: String,
    bell: bells::Edit,
    sync: sync::Sync,
}

/// The running screens. Cheap to copy; everything happens on their thread.
#[derive(Clone)]
pub struct Screens {
    ui: slint::Weak<AppWindow>,
    state: Rc<RefCell<State>>,
}

thread_local! {
    static HERE: RefCell<Option<Screens>> = const { RefCell::new(None) };
}

/// Runs `f` with the screens, from any thread.
pub(crate) fn with_screens(f: impl FnOnce(&Screens) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        let screens = HERE.with(|h| h.borrow().clone());
        if let Some(screens) = screens {
            f(&screens);
        }
    });
}

/// The person chose a recording, which is kept in the app's folder now; or
/// none, when `name` is empty.
pub fn adhan_chosen(name: String) {
    if !name.is_empty() {
        with_screens(move |s| s.change(|set| set.adhan = Some(name)));
    }
}

/// How looking for a new version went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    /// This is the newest.
    Newest,
    /// It could not be asked.
    Offline,
    /// The new one is being fetched.
    Fetching,
    /// It waits until no prayer is near.
    Waiting,
    /// It is in place, and runs when the app is next opened.
    Ready,
    /// The person has to allow it, or to confirm.
    Ask,
    /// It could not be installed.
    Failed,
}

/// Tells the person how looking for a new version went.
pub fn update_told(update: Update) {
    with_screens(move |s| {
        s.app(|a| {
            a.set_update_note(
                match update {
                    Update::Newest => "لديك أحدث إصدار.",
                    Update::Offline => "تعذّر الاتصال بـ GitHub. تأكد من الإنترنت ثم حاول مرة أخرى.",
                    Update::Fetching => "يوجد إصدار جديد. جارٍ تنزيله وتثبيته…",
                    Update::Waiting => "الإصدار الجديد جاهز، ويُثبَّت بعد وقت الصلاة.",
                    Update::Ready => "الإصدار الجديد جاهز، ويعمل عند فتح البرنامج من جديد.",
                    Update::Ask => "يوجد إصدار جديد. اسمح للتطبيق بتثبيته.",
                    Update::Failed => "تعذّر تثبيت الإصدار الجديد. سيحاول التطبيق مرة أخرى.",
                }
                .into(),
            );
        });
    });
}

/// The device points `degrees` from true north; `sure` when its compass
/// trusts itself.
pub fn turned(degrees: f32, sure: bool) {
    with_screens(move |s| {
        if let Some(ui) = s.ui.upgrade() {
            let app = App::get(&ui);
            app.set_heading(degrees);
            app.set_compass(if sure { 2 } else { 1 });
        }
    });
}

/// The app is in front again.
pub fn resumed() {
    with_screens(|s| {
        s.state.borrow_mut().touched = 0;
        s.arrive(false);
        s.apply_look();
        s.paint_missing();
        s.sync_wake();
        s.compass();
    });
}

/// The app is put aside.
pub fn aside() {
    with_screens(|s| {
        s.host().compass(None);
        s.sync_rest();
    });
}

/// Something is due while the app is open and has to announce it itself.
pub fn announce(event: Event) {
    with_screens(move |s| {
        if let Some(ui) = s.ui.upgrade() {
            let text = format!("{}\n{}", event.title, event.text);
            App::get(&ui).set_notice(text.trim().into());
        }
        s.host().announce(&event);
    });
}

fn list<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(items))
}

/// Opens the screens on the files in `dir`.
pub fn open(
    dir: PathBuf,
    host: Rc<dyn Host>,
) -> Result<(AppWindow, Screens), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let set = Settings::load(&dir);
    let first = !Settings::kept(&dir);
    let now = host.now();
    let today = plan::prayers(&set, now).0.day;
    let app = App::get(&ui);
    app.set_phone(host.is_phone());
    let state = State {
        wird: Wird::load(&dir),
        marks: Marks::load(&dir).unwrap_or_default(),
        marks_seen: record::changed(&dir),
        dir,
        host,
        set,
        offset: 0.0,
        glide: Glide::default(),
        finger: None,
        leaving: None,
        going: Timer::default(),
        ticking: Timer::default(),
        quiet: None,
        turned: None,
        taps: 0,
        touched: 0,
        seen: None,
        until: 0,
        fits: Fits::new(),
        month: today.first_of_month(),
        chosen: today,
        moon: (1448, 1),
        moon_day: today,
        query: String::new(),
        bell: bells::Edit::default(),
        sync: sync::Sync::default(),
    };
    let screens = Screens {
        ui: ui.as_weak(),
        state: Rc::new(RefCell::new(state)),
    };
    HERE.with(|h| *h.borrow_mut() = Some(screens.clone()));
    screens.connect(&ui);
    screens.apply_look();
    screens.arrive(false);
    screens.paint_settings();
    screens.paint_towns();
    screens.paint_missing();
    screens.sync_wake();
    if first {
        // The times are only right for the right city.
        app.set_sheet("city".into());
    }
    let tick = screens.clone();
    screens
        .state()
        .ticking
        .start(TimerMode::Repeated, Duration::from_secs(1), move || {
            tick.tick();
        });
    Ok((ui, screens))
}

impl Screens {
    /// Nobody has touched the screens for ten minutes.
    pub fn idle(&self) -> bool {
        self.now() - self.state().touched > 600_000
    }

    fn state(&self) -> RefMut<'_, State> {
        self.state.borrow_mut()
    }

    fn host(&self) -> Rc<dyn Host> {
        self.state().host.clone()
    }

    /// The day and prayer whose adhkar are on the screen.
    fn stage(&self) -> (Date, usize) {
        let s = self.state();
        (s.day(), s.wird.prayer)
    }

    fn connect(&self, ui: &AppWindow) {
        let app = App::get(ui);
        macro_rules! on {
            ($callback:ident, |$me:ident $(, $arg:ident)*| $do:expr) => {{
                let $me = self.clone();
                app.$callback(move |$($arg),*| {
                    $me.touch();
                    $do;
                });
            }};
        }
        on!(on_tap, |me| me.tap());
        on!(on_turn, |me, way| me.step(way > 0, 0.0));
        on!(on_finger, |me, kind, x, y, slop| me
            .finger(kind, x, y, slop));
        on!(on_undo, |me| me.undo());
        on!(on_go_now, |me| me.arrive(true));
        on!(on_pick, |me, prayer| me.pick(prayer as usize));
        on!(on_closing, |me, what| me.closing(&what));
        on!(on_open_adhkar, |me| me.open_adhkar());
        on!(on_board_pick, |me, id| me.board_pick(&id));
        on!(on_restart, |me| {
            me.sheet("");
            me.restart();
        });
        on!(on_month_by, |me, n| me.month_by(n));
        on!(on_choose_day, |me, day| me.choose_day(&day));
        on!(on_cal_by, |me, n| me.calendar_by(n));
        on!(on_cal_choose, |me, day| me.calendar_choose(&day));
        on!(on_mark, |me, prayer| me.mark_by_hand(prayer as usize));
        on!(on_change, |me, what, which, by| me
            .changed(&what, which, by));
        on!(on_find, |me, text| {
            me.state().query = text.to_string();
            me.paint_towns();
        });
        on!(on_choose_town, |me, id| me.choose_town(&id));
        on!(on_bell_open, |me, which| me.bell_open(which));
        on!(on_bell_toggle, |me, which| me.bell_toggle(which as usize));
        on!(on_pair, |me, code| me.pair(&code));
        on!(on_sync, |me, what| me.sync_do(&what));
        on!(on_allow, |me| me.host().allow());
        on!(on_notice_done, |me| {
            me.host().hush();
            me.app(|a| a.set_notice("".into()));
        });
        let me = self.clone();
        app.on_sheet_changed(move |name| {
            match name.as_str() {
                "log" => me.open_record(),
                "panel" => me.paint_board(),
                "cal" => me.open_calendar(),
                "set" | "bells" => me.paint_settings(),
                "city" | "city-set" => {
                    me.state().query.clear();
                    me.paint_towns();
                }
                _ => {}
            }
            me.compass();
        });
        let me = self.clone();
        ui.on_resized(move || {
            me.state().fits.clear();
            me.paint();
        });
        let me = self.clone();
        ui.on_escape(move || me.escape());
    }

    fn app(&self, f: impl FnOnce(App<'_>)) {
        if let Some(ui) = self.ui.upgrade() {
            f(App::get(&ui));
        }
    }

    fn sheet(&self, name: &str) {
        self.app(|a| a.set_sheet(name.into()));
    }

    fn touch(&self) {
        let mut s = self.state();
        s.touched = s.host.now();
    }

    fn now(&self) -> i64 {
        self.host().now()
    }

    /// One step back: a sheet, the card, the adhkar, and then the app.
    fn escape(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let app = App::get(&ui);
        let sheet = app.get_sheet();
        if !sheet.is_empty() {
            app.set_sheet(match sheet.as_str() {
                "city-set" | "sync" => "set".into(),
                "bell" => "bells".into(),
                _ => SharedString::new(),
            });
        } else if app.get_card() {
            app.set_card(false);
        } else if app.get_adhkar() {
            app.set_adhkar(false);
        } else {
            self.host().leave();
        }
    }

    // ---- the prayer whose time it is ----

    fn arrive(&self, asked: bool) {
        let now = self.now();
        let told = {
            let mut s = self.state();
            let (prayer, _) = plan::prayers(&s.set, now);
            let p = prayer.time.prayer().unwrap_or(0);
            let marked = s.marks.done(prayer.day, p);
            let told = s.wird.arrive(prayer.day, p, marked, asked, now);
            s.seen = Some((prayer.day, p));
            match told {
                Arrival::Tell => Some(words::name(prayer.time, prayer.day)),
                Arrival::Same => None,
                Arrival::Moved => {
                    s.settle();
                    None
                }
            }
        };
        self.app(|a| {
            a.set_arrived(
                told.map_or_else(SharedString::new, |name| format!("دخل وقت {name}").into()),
            )
        });
        self.save();
        self.paint();
    }

    /// Every second: the counter, and a prayer that comes while the app is
    /// open.
    fn tick(&self) {
        let now = self.now();
        let (new, idle, home_over) = {
            let s = self.state();
            let (prayer, _) = plan::prayers(&s.set, now);
            let new = s.seen != Some((prayer.day, prayer.time.prayer().unwrap_or(0)));
            (new, now - s.touched > 600_000, now >= s.until)
        };
        if new && idle {
            self.arrive(false);
        } else if new {
            let mut s = self.state();
            let (prayer, _) = plan::prayers(&s.set, now);
            let p = prayer.time.prayer().unwrap_or(0);
            s.seen = Some((prayer.day, p));
            let elsewhere = s.wird.day != Some(prayer.day) || s.wird.prayer != p;
            drop(s);
            let reading = self
                .ui
                .upgrade()
                .is_some_and(|ui| App::get(&ui).get_adhkar());
            if elsewhere && reading {
                let name = words::name(prayer.time, prayer.day);
                self.app(|a| a.set_arrived(format!("دخل وقت {name}").into()));
            } else if elsewhere {
                self.arrive(true);
            }
        }
        if home_over {
            self.paint_home();
        }
        self.paint_counter();
        self.marks_from_outside();
        self.sync_tick();
    }

    fn paint_counter(&self) {
        let now = self.now();
        let (home, next) = {
            let s = self.state();
            (home::at(&s.set, now), plan::prayers(&s.set, now).1)
        };
        let left = if home.since {
            (now - home.at) / 1000
        } else {
            (home.at - now + 999) / 1000
        };
        let (h, m, sec) = (left / 3600, left / 60 % 60, left % 60);
        let text = if h > 0 {
            format!("{h}:{m:02}:{sec:02}")
        } else {
            format!("{m:02}:{sec:02}")
        };
        let clock = {
            let s = self.state();
            let t = jiff::Timestamp::from_millisecond(next.at)
                .unwrap_or_default()
                .to_zoned(plan::zone(hp_core::cities::find(&s.set.city)));
            words::clock(t.hour(), t.minute())
        };
        self.app(|a| {
            a.set_counter(words::digits(&text).into());
            a.set_until_next(
                format!(
                    "{} {clock}، بعد {}",
                    words::name(next.time, next.day),
                    words::span(next.at - now)
                )
                .into(),
            );
        });
    }

    fn paint_home(&self) {
        let now = self.now();
        let home = {
            let mut s = self.state();
            let home = home::at(&s.set, now);
            s.until = home.until;
            home
        };
        self.app(|a| {
            a.set_city(home.city.as_str().into());
            a.set_hijri(home.hijri.as_str().into());
            a.set_name(home.name.into());
            a.set_since(home.since);
            a.set_side(
                if home.since {
                    "مضى على أذان"
                } else {
                    "بقي على"
                }
                .into(),
            );
            a.set_rows(list(home.rows.iter().map(|r| Row {
                name: r.name.into(),
                clock: r.clock.as_str().into(),
                current: r.current,
            })));
            a.set_qibla(home.qibla as f32);
            let degrees = words::digits(&home.qibla.round().to_string());
            a.set_qibla_text(format!("القبلة من {}: {degrees}°", home.city).into());
        });
        self.paint_counter();
    }

    fn paint_missing(&self) {
        let missing = self.host().missing();
        self.app(|a| a.set_missing(missing.into()));
    }

    fn compass(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let app = App::get(&ui);
        let host = self.host();
        if app.get_sheet() == "qibla" {
            let city = hp_core::cities::find(&self.state().set.city);
            if !host.compass(Some((city.lat, city.lng))) {
                app.set_compass(0);
            }
        } else {
            host.compass(None);
        }
    }

    // ---- the adhkar ----

    fn save(&self) {
        let s = self.state();
        // The place is only a convenience: a full disk must not stop anyone.
        let _ = s.wird.save(&s.dir);
    }

    fn names(&self) -> [&'static str; 5] {
        let day = self.state().day();
        NAMES.map(|t| words::name(t, day))
    }

    /// Everything that depends on the place in the adhkar.
    fn paint(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let app = App::get(&ui);
        let names = self.names();
        let mut s = self.state();
        let p = s.wird.prayer;
        let day = s.day();
        let marks: [bool; 5] = std::array::from_fn(|k| s.marks.done(day, k));
        let at = s.wird.place().at.clone();
        let left = if marks[p] {
            0
        } else {
            s.wird.unread().iter().filter(|id| **id != at).count()
        };
        let mut next = s.wird.beside(true).unwrap_or_default();
        let mut before = s.wird.beside(false).unwrap_or_default();
        app.set_can_next(!next.is_empty());
        app.set_can_undo(s.wird.can_undo(marks[p]));
        if let Some((id, side)) = &s.leaving {
            *(if *side > 0 { &mut next } else { &mut before }) = id.clone();
        }
        let mut draw = |id: &str| {
            let mut page = adhkar::page(id, left, names[p]);
            let dial = adhkar::dial(id, &s.wird, marks);
            fit(&ui, &mut s.fits, id, left, &mut page, dial.long);
            (page, dial)
        };
        let (here, next, before) = (draw(&at), draw(&next), draw(&before));
        app.set_here(here.0);
        app.set_dial(here.1);
        app.set_next(next.0);
        app.set_dial_next(next.1);
        app.set_before(before.0);
        app.set_dial_before(before.1);
        app.set_prayer(names[p].into());
        app.set_prayer_done(marks[p]);
        app.set_read(if marks[p] && at == END {
            1.0
        } else {
            s.wird.part(p)
        });
        app.set_offset(s.offset);
        app.set_tip(!s.set.shown);
        if ui.global::<ui::Look>().get_prayer() != p as i32 || app.get_stars().row_count() == 0 {
            ui.global::<ui::Look>().set_prayer(p as i32);
            app.set_stars(list(adhkar::stars(p)));
        }
        drop(s);
        self.paint_prayers();
        self.paint_home();
    }

    fn open_adhkar(&self) {
        self.app(|a| a.set_adhkar(true));
    }

    fn tap(&self) {
        let now = Instant::now();
        let time = self.now();
        let told = {
            let mut s = self.state();
            if s.quiet.is_some_and(|q| now < q) {
                return;
            }
            let at = s.wird.place().at.clone();
            let once = hp_core::adhkar::find(&at).is_some_and(|d| d.n[s.wird.prayer] == 1);
            let fresh = s
                .turned
                .is_some_and(|t| now - t < Duration::from_millis(600));
            if once && fresh {
                return;
            }
            let was = at.clone();
            let told = s.wird.tap(time);
            if told != Tap::Nothing {
                s.taps += 1;
            }
            if told == Tap::Onward {
                s.leave(was, 1);
            }
            if told == Tap::Finished {
                s.quiet = Some(now + Duration::from_millis(380));
            }
            let me = self.clone();
            if told == Tap::Finished {
                let wait = Duration::from_millis(if once { 360 } else { 430 });
                s.going
                    .start(TimerMode::SingleShot, wait, move || me.onward());
            }
            told
        };
        match told {
            Tap::Nothing => return,
            Tap::Counted => self.buzz(&[9]),
            Tap::Finished => {
                self.buzz(&[22, 50, 30]);
                self.app(|a| a.set_waves(a.get_waves() + 1));
            }
            Tap::Onward => {
                self.glide(0.0, 0.5, 1.0);
            }
        }
        if self.state().taps == 3 {
            self.tip_done();
        }
        self.save();
        self.paint();
        self.at_end();
    }

    fn buzz(&self, pattern: &[i64]) {
        let s = self.state();
        if s.set.buzz {
            s.host.buzz(pattern);
        }
    }

    fn tip_done(&self) {
        let mut s = self.state();
        if !s.set.shown {
            s.set.shown = true;
            // Not worth a message: at worst the hint is shown once more.
            let _ = s.set.save(&s.dir);
        }
    }

    /// To the next one not read yet.
    fn onward(&self) {
        {
            let mut s = self.state();
            let was = s.wird.place().at.clone();
            if was == END {
                return;
            }
            s.wird.onward();
            s.leave(was, 1);
        }
        self.glide(0.0, 0.5, 1.0);
        self.save();
        self.paint();
        self.at_end();
    }

    /// Turns one page, at the finger's speed.
    fn step(&self, forward: bool, speed: f32) {
        let now = self.now();
        self.tip_done();
        let moved = {
            let mut s = self.state();
            s.going.stop();
            let was = s.wird.place().at.clone();
            let moved = if forward {
                s.wird.forward(now)
            } else {
                s.wird.backward(now)
            };
            if moved {
                s.leave(was, if forward { 1 } else { -1 });
            }
            moved
        };
        let flick = speed != 0.0;
        self.glide(
            speed,
            if flick { 0.36 } else { 0.44 },
            if flick { 0.84 } else { 1.0 },
        );
        if moved {
            self.save();
            self.paint();
            self.at_end();
        }
    }

    /// The last page is reached with nothing left: the prayer is marked.
    fn at_end(&self) {
        let done = {
            let mut s = self.state();
            let (day, p) = (s.day(), s.wird.prayer);
            s.wird.place().at == END && s.wird.unread().is_empty() && !s.marks.done(day, p)
        };
        if done {
            self.buzz(&[26, 60, 26, 60, 60]);
            let (day, p) = self.stage();
            self.mark(day, p, true);
            self.app(|a| a.set_waves(a.get_waves() + 1));
            self.paint();
        }
    }

    fn undo(&self) {
        let now = self.now();
        let told = {
            let mut s = self.state();
            s.going.stop();
            s.quiet = None;
            let (day, p) = (s.day(), s.wird.prayer);
            let marked = s.marks.done(day, p);
            let was = s.wird.place().at.clone();
            let told = s.wird.undo(marked, now);
            match told {
                Undo::Unmark => s.leave(was, -1),
                Undo::Back => s.leave(was, 1),
                _ => {}
            }
            told
        };
        match told {
            Undo::Nothing => return,
            Undo::Less => {}
            Undo::Back => self.glide(0.0, 0.44, 1.0),
            Undo::Unmark => {
                let (day, p) = self.stage();
                self.mark(day, p, false);
                self.glide(0.0, 0.44, 1.0);
            }
        }
        self.save();
        self.paint();
    }

    fn restart(&self) {
        {
            let mut s = self.state();
            s.going.stop();
            let was = s.wird.place().at.clone();
            s.wird.restart();
            s.leave(was, -1);
        }
        self.app(|a| a.set_adhkar(true));
        self.glide(0.0, 0.44, 1.0);
        self.save();
        self.paint();
    }

    fn closing(&self, what: &str) {
        match what {
            "again" => return self.restart(),
            "rest" => {
                let mut s = self.state();
                s.wird.rest();
                s.leave(END.to_owned(), -1);
            }
            _ => self.state().wird.finish(),
        }
        self.glide(0.0, 0.44, 1.0);
        self.save();
        self.paint();
        self.at_end();
    }

    fn pick(&self, prayer: usize) {
        {
            let mut s = self.state();
            s.settle();
            let day = s.day();
            let marked = s.marks.done(day, prayer);
            s.wird.pick(prayer, marked);
        }
        self.app(|a| a.set_arrived("".into()));
        self.save();
        self.paint();
    }

    fn paint_board(&self) {
        let mut s = self.state();
        let at = s.wird.place().at.clone();
        let p = s.wird.prayer;
        let board: Vec<Said> = hp_core::adhkar::all()
            .iter()
            .map(|d| {
                use hp_core::adhkar::Kind;
                let page = adhkar::page(&d.id, 0, "");
                let three = ["tasbih", "tahmid", "takbir"].contains(&d.id.as_str());
                let (words, label) = match d.kind {
                    Kind::Aya if d.first.is_empty() => (d.name.clone(), d.note.clone()),
                    Kind::Aya => (d.name.clone(), format!("({})", d.first)),
                    _ if d.id == "istighfar" => ([&*d.text; 3].join("   "), String::new()),
                    _ if three => (d.text.clone(), "(٣٣ مرة)".to_owned()),
                    _ => (d.text.clone(), d.label.clone()),
                };
                Said {
                    id: d.id.as_str().into(),
                    kind: match d.kind {
                        _ if three => 5,
                        Kind::Aya if d.first.is_empty() => 0,
                        Kind::Aya => 2,
                        _ => page.kind,
                    },
                    words: words.into(),
                    more: d.more.as_str().into(),
                    label: label.into(),
                    enabled: d.n[p] > 0,
                    here: d.id == at,
                    read: d.n[p] > 0 && s.wird.is_read(&d.id),
                }
            })
            .collect();
        drop(s);
        self.app(|a| a.set_board(list(board)));
    }

    fn board_pick(&self, id: &str) {
        self.sheet("");
        let moved = {
            let mut s = self.state();
            let was = s.wird.place().at.clone();
            s.wird.open(id);
            let moved = s.wird.place().at != was;
            if moved {
                let all = hp_core::adhkar::all();
                let place = |id: &str| all.iter().position(|d| d.id == id).unwrap_or(all.len());
                let side = if place(id) < place(&was) { -1 } else { 1 };
                s.leave(was, side);
            }
            moved
        };
        self.app(|a| a.set_adhkar(true));
        if moved {
            self.glide(0.0, 0.44, 1.0);
        }
        self.save();
        self.paint();
    }

    // ---- the finger ----

    fn finger(&self, kind: i32, x: f32, y: f32, slop: f32) {
        let now = Instant::now();
        match kind {
            0 => {
                self.state().finger = Some(Finger {
                    x,
                    y,
                    dragging: false,
                    scrolling: false,
                    from: 0.0,
                    trail: vec![(now, x)],
                });
                self.app(|a| a.set_pressed(true));
            }
            1 => self.drag(now, x, y, slop),
            _ => {
                // A busy phone tells of a whole swipe at its end.
                if kind == 2 {
                    self.drag(now, x, y, slop);
                }
                self.app(|a| a.set_pressed(false));
                let Some(mut finger) = self.state().finger.take() else {
                    return;
                };
                if finger.dragging {
                    if kind != 2 {
                        finger.trail.push((now, x));
                    }
                    let speed = if kind == 2 { finger.speed() } else { 0.0 };
                    self.let_go(speed, finger.from);
                } else if kind == 2 && !finger.scrolling {
                    self.tap();
                }
            }
        }
    }

    fn drag(&self, now: Instant, x: f32, y: f32, slop: f32) {
        let mut s = self.state();
        let offset = s.offset;
        let Some(finger) = &mut s.finger else { return };
        finger.trail.push((now, x));
        if finger.trail.len() > 12 {
            finger.trail.remove(0);
        }
        if finger.scrolling {
            return;
        }
        if !finger.dragging {
            let (dx, dy) = (x - finger.x, y - finger.y);
            if dx.hypot(dy) < slop {
                return;
            }
            if dx.abs() <= dy.abs() {
                finger.scrolling = true;
            } else {
                finger.dragging = true;
                // The page moves from where the drag began, so that nothing
                // is lost when the first move is already a long one.
                finger.x += dx.signum() * slop.min(dx.abs());
                finger.from = offset;
            }
            let scrolling = finger.scrolling;
            s.glide.timer.stop();
            drop(s);
            self.app(|a| a.set_pressed(false));
            if scrolling {
                return;
            }
            s = self.state();
        }
        let Some(finger) = &s.finger else { return };
        let mut to = finger.from + x - finger.x;
        // Past the end it gives, less and less.
        let give = |over: f32| over * 0.55 / (1.0 + 0.55 * over.abs());
        let leaving = s.leaving.as_ref().map_or(0, |l| l.1);
        let ahead = leaving > 0 || s.wird.beside(true).is_some();
        let behind = leaving < 0 || s.wird.beside(false).is_some();
        if to > 0.0 && !ahead || to < 0.0 && !behind {
            to = give(to);
        }
        s.offset = to.clamp(-1.0, 1.0);
        let offset = s.offset;
        drop(s);
        self.app(|a| a.set_offset(offset));
    }

    fn let_go(&self, speed: f32, from: f32) {
        let offset = self.state().offset;
        let flick = speed.abs() > 0.66;
        let way = if flick && speed * (offset - from) >= 0.0 {
            speed.signum()
        } else {
            // Let go slowly, it settles where it was heading.
            let coast = offset + speed * 0.499;
            if coast.abs() > 0.5 && offset * coast > 0.0 {
                coast.signum()
            } else {
                0.0
            }
        };
        let can = {
            let mut s = self.state();
            way != 0.0 && s.wird.beside(way > 0.0).is_some()
        };
        if can {
            self.step(way > 0.0, speed);
        } else {
            self.glide(speed, 0.42, 1.0);
        }
    }

    /// Lets the page glide to its place.
    fn glide(&self, v: f32, response: f32, damping: f32) {
        let mut s = self.state();
        s.glide.v = v;
        s.glide.response = response;
        s.glide.damping = damping;
        let me = self.clone();
        let mut last = Instant::now();
        s.glide
            .timer
            .start(TimerMode::Repeated, Duration::from_millis(8), move || {
                let now = Instant::now();
                let dt = (now - last).as_secs_f32().clamp(0.001, 0.034);
                last = now;
                me.glide_on(dt);
            });
    }

    fn glide_on(&self, dt: f32) {
        let mut s = self.state();
        let (w, z) = (std::f32::consts::TAU / s.glide.response, s.glide.damping);
        let (mut x, mut v) = (s.offset, s.glide.v);
        for _ in 0..5 {
            let h = dt / 5.0;
            v += (-w * w * x - 2.0 * z * w * v) * h;
            x += v * h;
        }
        let still = x.abs() < 0.001 && v.abs() < 0.025;
        s.offset = if still { 0.0 } else { x.clamp(-1.0, 1.0) };
        s.glide.v = v;
        let offset = s.offset;
        if still {
            s.glide.timer.stop();
            s.leaving = None;
        }
        drop(s);
        self.app(|a| a.set_offset(offset));
        if still {
            self.paint();
        }
    }

    // ---- one row for each prayer, for the card, the record and settings ----

    fn paint_prayers(&self) {
        let names = self.names();
        let now = self.now();
        let s = self.state();
        let day = s.day();
        let times = hp_core::plan::around(&s.set, now, 1);
        let zone = plan::zone(hp_core::cities::find(&s.set.city));
        let clock = |p: usize| {
            times
                .iter()
                .find(|m| m.day == day && m.time.prayer() == Some(p))
                .and_then(|m| jiff::Timestamp::from_millisecond(m.at).ok())
                .map(|t| t.to_zoned(zone.clone()))
                .map(|t| words::clock(t.hour(), t.minute()))
                .unwrap_or_default()
        };
        let current = s.wird.prayer;
        let rows: Vec<Prayer> = (0..5)
            .map(|p| {
                let a = s.set.adjust[p];
                Prayer {
                    name: names[p].into(),
                    clock: clock(p).into(),
                    part: s.wird.part(p),
                    done: s.marks.done(day, p),
                    current: p == current,
                    adjust: settings::signed(a).into(),
                    less: a > -60,
                    more: a < 60,
                    call: settings::call(s.set.calls[p]).into(),
                    quiet: settings::minutes(s.set.quiet[p].minutes).into(),
                }
            })
            .collect();
        let hijri = words::hijri(hijri::of(
            plan::today(hp_core::cities::find(&s.set.city), now),
            s.set.hijri,
        ));
        let short = hijri.rsplit_once(' ').map_or("", |h| h.0).to_owned();
        let shift = settings::signed(s.set.hijri);
        drop(s);
        self.app(|a| {
            a.set_prayers(list(rows));
            a.set_hijri_day(short.into());
            a.set_hijri_shift(shift.into());
        });
    }

    fn apply_look(&self) {
        let look = self.state().set.look;
        let which = match look {
            Look::Sky => 0,
            Look::Paper => 1,
            Look::Panel => 2,
        };
        if let Some(ui) = self.ui.upgrade() {
            ui.global::<ui::Look>().set_look(which);
            App::get(&ui).set_look(which);
            let light = which != 0 && !ui.global::<ui::Look>().get_dark();
            self.host().bars(light);
        }
    }
}

impl State {
    /// The day whose prayers are on the screen.
    fn day(&self) -> Date {
        self.wird.day.unwrap_or(self.chosen)
    }

    /// The page has changed: the one that was there goes out on the side it
    /// is turned to, and the new one comes in from the other.
    fn leave(&mut self, was: String, way: i32) {
        self.offset = (self.offset - way as f32).clamp(-1.0, 1.0);
        // What goes out forward is before the new one.
        self.leaving = Some((was, -way));
        self.turned = Some(Instant::now());
    }

    /// Everything stands still.
    fn settle(&mut self) {
        self.going.stop();
        self.glide.timer.stop();
        self.finger = None;
        self.leaving = None;
        self.offset = 0.0;
    }
}

/// Finds the size for a page's words, or remembers it.
fn fit(ui: &AppWindow, fits: &mut Fits, id: &str, left: usize, page: &mut ui::Page, long: bool) {
    if page.words.is_empty() {
        return;
    }
    let dial = if long {
        ui.get_room_dial_small()
    } else {
        ui.get_room_dial()
    };
    let closing = if page.kind == 5 { 130.0 } else { 0.0 };
    let room = adhkar::Room {
        wide: ui.get_room_width(),
        tall: ui.get_room_tall() - ui.get_room_top() - dial - closing,
    };
    if room.wide <= 0.0 || room.tall <= 0.0 {
        page.size = 24.0;
        return;
    }
    let key = (
        if page.kind == 5 {
            format!("{id}{left}")
        } else {
            id.to_owned()
        },
        room.wide.to_bits(),
        room.tall.to_bits(),
    );
    let (size, scrolls) = *fits.entry(key).or_insert_with(|| {
        ui.set_ruler(page.clone());
        ui.set_ruler_width(room.wide);
        adhkar::fit(
            page,
            room,
            |size| {
                ui.set_ruler_size(size);
                ui.get_ruler_height()
            },
            |word| {
                ui.set_ruler_word(word.into());
                ui.get_ruler_word_width()
            },
        )
    });
    page.size = size;
    page.scrolls = scrolls;
}
