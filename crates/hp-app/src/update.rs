//! New versions on a computer: once a day the app asks GitHub, fetches a
//! newer program, and puts it in its own place. It runs from the next start,
//! which the app does by itself when nobody is at it and no prayer is near.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use hp_core::settings::Settings;

use crate::Update;

/// Started by the version before it, which may still be closing.
pub const AGAIN: &str = "--again";
/// The window was put away, and stays so.
pub const SMALL: &str = "--small";

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Looks for new versions on a thread of its own.
pub struct Updater {
    ask: Sender<()>,
    ready: Arc<AtomicBool>,
}

impl Updater {
    /// Starts it. The first look is a minute from now, then one each day.
    pub fn start(dir: &Path) -> Updater {
        let (ask, asked) = mpsc::channel();
        let ready = Arc::new(AtomicBool::new(false));
        let (done, dir) = (ready.clone(), dir.to_owned());
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::remove_file(beside(&exe, "old"));
        }
        std::thread::spawn(move || {
            let mut wait = Duration::from_secs(60);
            loop {
                let person = match asked.recv_timeout(wait) {
                    Ok(()) => true,
                    Err(RecvTimeoutError::Timeout) => false,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                wait = DAY;
                if !person && !Settings::load(&dir).update {
                    continue;
                }
                let how = if done.load(Ordering::Relaxed) {
                    Update::Ready
                } else {
                    look(person)
                };
                done.store(how == Update::Ready, Ordering::Relaxed);
                if person {
                    crate::update_told(how);
                }
            }
        });
        Updater { ask, ready }
    }

    /// Looks now: the person asked.
    pub fn look(&self) {
        let _ = self.ask.send(());
    }

    /// A new version is in place and waits for the next start.
    pub fn ready(&self) -> bool {
        self.ready.load(Ordering::Relaxed)
    }
}

/// Starts the program that is in place now. True when this one should close.
pub fn open_again(small: bool) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let mut new = std::process::Command::new(exe);
    new.arg(AGAIN);
    if small {
        new.arg(SMALL);
    }
    new.spawn().is_ok()
}

fn beside(exe: &Path, what: &str) -> PathBuf {
    exe.with_extension(format!("{what}.exe"))
}

/// Puts `new` where the running program is. Windows lets a running program
/// be renamed, though not written over. If it fails, the old one is back.
fn swap(exe: &Path, new: &Path) -> io::Result<()> {
    let old = beside(exe, "old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old)?;
    std::fs::rename(new, exe).inspect_err(|_| {
        let _ = std::fs::rename(&old, exe);
    })
}

/// Only the published program replaces itself, not one a developer built.
#[cfg(any(not(windows), debug_assertions))]
fn look(_person: bool) -> Update {
    let _ = swap;
    Update::Newest
}

#[cfg(all(windows, not(debug_assertions)))]
fn look(person: bool) -> Update {
    use hp_core::release;
    use sha2::{Digest, Sha256};
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

    let web = ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(600)))
        // Nothing about the person or the computer.
        .user_agent("HYPER-PRAY")
        .build()
        .new_agent();
    let Ok(reply) = web
        .get(release::LATEST)
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
    else {
        return Update::Offline;
    };
    let Some(file) = release::newer(&reply, "-windows-x64.exe") else {
        return Update::Newest;
    };
    if person {
        crate::update_told(Update::Fetching);
    }
    let Ok(bytes) = web.get(&file.url).call().and_then(|mut r| {
        r.body_mut()
            .with_config()
            .limit(file.size + 1)
            .read_to_vec()
    }) else {
        return Update::Offline;
    };
    let sum: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if bytes.len() as u64 != file.size || sum != file.sha256 {
        return Update::Failed;
    }
    let placed = std::env::current_exe().and_then(|exe| {
        let new = beside(&exe, "new");
        std::fs::write(&new, &bytes)?;
        swap(&exe, &new)
    });
    match placed {
        Ok(()) => Update::Ready,
        Err(_) => Update::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_program_takes_the_place_of_the_old_one() {
        let dir = std::env::temp_dir().join(format!("hp-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("hyper-pray.exe");
        std::fs::write(&exe, "old").unwrap();
        // Nothing to put there: the old one stays.
        assert!(swap(&exe, &beside(&exe, "new")).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "old");
        std::fs::write(beside(&exe, "new"), "new").unwrap();
        swap(&exe, &beside(&exe, "new")).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(beside(&exe, "old")).unwrap(), "old");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
