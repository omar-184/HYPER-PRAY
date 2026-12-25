//! The app on a computer: it announces the times itself, while it is open.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use hp_core::plan::{self, Event};
use hp_core::settings::{ADHAN, Call, Settings};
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
    fn a_time_is_announced_once_and_not_after_a_long_sleep() {
        let dir = Path::new("/nowhere");
        let next = plan::prayers(&Settings::default(), 1_798_194_000_000).1.at;
        assert_eq!(due(dir, next - 2000, next - 1000), []);
        assert_eq!(due(dir, next - 1000, next).len(), 1);
        assert_eq!(due(dir, next, next + 1000), []);
        assert_eq!(due(dir, next - 1000, next + 3_600_000), []);
    }
}
