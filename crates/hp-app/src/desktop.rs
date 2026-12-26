//! The app on a computer: it announces the times itself, while it is open.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use hp_core::plan::{self, Event};
use hp_core::settings::{ADHAN, Call, Settings};
use slint::winit_030::{WinitWindowAccessor, winit};
use slint::{ComponentHandle, Timer, TimerMode};

use crate::host::Host;
use crate::update::{self, Updater};

/// A time found this late, after the computer slept, is over.
const LATE: i64 = 2 * 60_000;

struct Computer {
    dir: PathBuf,
    updates: Updater,
    #[cfg(windows)]
    sound: std::sync::mpsc::Sender<Sound>,
}

/// Runs the app until its window is closed. A second copy does nothing: the
/// adhan would sound twice.
pub fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::var_os("HP_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs::data_dir().map(|d| d.join("HYPER-PRAY")))
        .ok_or("no folder to keep the settings in")?;
    std::fs::create_dir_all(&dir)?;
    let one = std::fs::File::create(dir.join("running.lock"))?;
    // After an update the old copy may need a moment to close.
    let again = std::env::args().any(|a| a == update::AGAIN);
    let small = std::env::args().any(|a| a == update::SMALL);
    let mut tries = if again { 50 } else { 1 };
    while one.try_lock().is_err() {
        tries -= 1;
        if tries == 0 {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let host = Rc::new(Computer {
        dir: dir.clone(),
        updates: Updater::start(&dir),
        #[cfg(windows)]
        sound: player(),
    });
    let (ui, screens) = crate::open(dir.clone(), host.clone())?;
    let timer = Timer::default();
    let window = ui.as_weak();
    let whole = ui.as_weak();
    slint::spawn_local(async move {
        if let Some(ui) = whole.upgrade()
            && let Ok(window) = ui.window().winit_window().await
        {
            place(&window);
        }
    })?;
    if small {
        ui.show()?;
        ui.window().set_minimized(true);
    }
    let mut seen = host.now();
    timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let now = host.now();
        for event in due(&dir, seen, now) {
            if let Some(ui) = window.upgrade() {
                ui.window().set_minimized(false);
            }
            crate::announce(event);
        }
        seen = now;
        let away = window
            .upgrade()
            .is_some_and(|ui| ui.window().is_minimized());
        if host.updates.ready() && (away || screens.idle()) {
            let set = Settings::load(&dir);
            if set.update && plan::calm(&set, now) && update::open_again(away) {
                let _ = slint::quit_event_loop();
            }
        }
    });
    ui.run()?;
    Ok(())
}

/// Brings the window to where all of it can be seen: Windows opens it lower
/// each time, and on a small screen its buttons were under the taskbar.
fn place(window: &winit::window::Window) {
    let Some(screen) = window.current_monitor() else {
        return;
    };
    let (outer, inner) = (window.outer_size(), window.inner_size());
    let bar = (TASKBAR * screen.scale_factor()) as u32;
    let (at, tall) = fit(
        (
            screen.size().width,
            screen.size().height.saturating_sub(bar),
        ),
        (outer.width, outer.height),
    );
    if tall < outer.height {
        let frame = outer.height.saturating_sub(inner.height);
        let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(
            inner.width,
            tall.saturating_sub(frame),
        ));
    }
    let from = screen.position();
    window.set_outer_position(winit::dpi::PhysicalPosition::new(
        from.x + at.0 as i32,
        from.y + at.1 as i32,
    ));
}

/// How tall the taskbar is, at most, on a screen that is not enlarged.
const TASKBAR: f64 = 48.0;

/// Where a window of this size goes in this room, and how tall it can be.
fn fit(room: (u32, u32), window: (u32, u32)) -> ((u32, u32), u32) {
    let tall = window.1.min(room.1);
    (
        (room.0.saturating_sub(window.0) / 2, (room.1 - tall) / 2),
        tall,
    )
}

/// What came due after `seen` and up to `now`.
fn due(dir: &Path, seen: i64, now: i64) -> Vec<Event> {
    plan::events(&Settings::load(dir), seen)
        .into_iter()
        .filter(|e| e.at > seen && e.at <= now && now - e.at < LATE)
        .collect()
}

impl Host for Computer {
    fn announce(&self, event: &Event) {
        let own = self.dir.join(ADHAN);
        let own = (event.call == Call::Adhan && own.exists()).then_some(own);
        #[cfg(windows)]
        if matches!(event.call, Call::Adhan | Call::Tone) {
            let _ = self.sound.send(Sound::Play {
                own,
                adhan: event.call == Call::Adhan,
            });
        }
        #[cfg(not(windows))]
        let _ = own;
    }

    fn update(&self) {
        self.updates.look();
    }

    fn hush(&self) {
        #[cfg(windows)]
        let _ = self.sound.send(Sound::Stop);
    }

    fn choose_adhan(&self) {
        #[cfg(windows)]
        {
            let dir = self.dir.clone();
            std::thread::spawn(move || {
                let Some(file) = rfd::FileDialog::new()
                    .add_filter("Audio", &["mp3", "m4a", "ogg", "wav"])
                    .pick_file()
                else {
                    return;
                };
                let part = dir.join("adhan.part");
                let kept = std::fs::copy(&file, &part)
                    .and_then(|_| std::fs::rename(&part, dir.join(ADHAN)));
                if kept.is_ok() {
                    let name = file.file_stem().unwrap_or_default().to_string_lossy();
                    crate::adhan_chosen(name.into_owned());
                }
            });
        }
    }
}

/// The adhan and the tone that come with the app.
#[cfg(windows)]
static AZAN: &[u8] = include_bytes!("../../../android/app/src/main/res/raw/adhan.ogg");
#[cfg(windows)]
static TONE: &[u8] = include_bytes!("../../../android/app/src/main/res/raw/tone.wav");

#[cfg(windows)]
enum Sound {
    Play { own: Option<PathBuf>, adhan: bool },
    Stop,
}

/// Plays on a thread of its own. The loudspeaker is only held while there is
/// something to play, and is looked up each time: it may have changed.
#[cfg(windows)]
fn player() -> std::sync::mpsc::Sender<Sound> {
    use rodio::{Decoder, OutputStreamBuilder, Sink};
    use std::io::Cursor;
    use std::sync::mpsc::RecvTimeoutError;

    let (send, hear) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut playing: Option<(rodio::OutputStream, Sink)> = None;
        loop {
            match hear.recv_timeout(Duration::from_millis(500)) {
                Ok(Sound::Stop) => playing = None,
                Ok(Sound::Play { own, adhan }) => {
                    playing = None;
                    let Ok(stream) = OutputStreamBuilder::open_default_stream() else {
                        continue;
                    };
                    let sink = Sink::connect_new(stream.mixer());
                    let own = own
                        .and_then(|f| std::fs::File::open(f).ok())
                        .and_then(|f| Decoder::try_from(f).ok());
                    if let Some(own) = own {
                        sink.append(own);
                    } else if let Ok(sound) =
                        Decoder::try_from(Cursor::new(if adhan { AZAN } else { TONE }))
                    {
                        sink.append(sound);
                    }
                    playing = Some((stream, sink));
                }
                Err(RecvTimeoutError::Timeout) => {
                    if playing.as_ref().is_some_and(|(_, sink)| sink.empty()) {
                        playing = None;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    send
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn the_sounds_that_come_with_the_app_can_be_played() {
        use rodio::{Decoder, Source};
        let seconds = |sound: &'static [u8]| {
            let sound = Decoder::try_from(std::io::Cursor::new(sound)).unwrap();
            let rate = sound.sample_rate() as usize * usize::from(sound.channels());
            sound.count() / rate
        };
        assert_eq!(seconds(AZAN), 183);
        assert!(seconds(TONE) > 0);
    }

    #[test]
    fn the_whole_window_is_on_the_screen() {
        assert_eq!(fit((1024, 720), (416, 679)), ((304, 20), 679));
        // Taller than the room: it starts at the top and is made shorter.
        assert_eq!(fit((800, 552), (416, 679)), ((192, 0), 552));
        assert_eq!(fit((300, 720), (416, 679)), ((0, 20), 679));
    }

    #[test]
    fn a_time_is_announced_once_and_not_after_a_long_sleep() {
        let dir = Path::new("/nowhere");
        let next = plan::prayers(&Settings::default(), 1_798_194_000_000).1.at;
        assert_eq!(due(dir, next - 2000, next - 1000), []);
        assert_eq!(due(dir, next - 1000, next).len(), 1);
        assert_eq!(due(dir, next, next + 1000), []);
        assert_eq!(due(dir, next - 1000, next + 3_600_000), []);
    }
}
