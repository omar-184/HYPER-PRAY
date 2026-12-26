//! Marks shared with the person's other devices over the home network. Off
//! until two devices are paired: before that nothing listens and nothing is
//! sent.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Instant;

use hp_core::words::digits;
use hp_sync::Server;

use crate::{Screens, with_screens};

/// How often the other devices are asked while the app is open.
const EVERY: u64 = 60;

#[derive(Default)]
pub(crate) struct Sync {
    server: Option<Server>,
    asked: Option<Instant>,
    busy: bool,
    /// A mark changed while the devices were talking.
    again: bool,
}

const ALONE: &str = "محفوظ على هذا الجهاز";
const WAIT: &str = "جارٍ التزامن…";
const DONE: &str = "متزامن بين أجهزتك";
const LATE: &str = "لم يُعثر على الجهاز الآخر الآن. السجل محفوظ هنا، ويتزامن عندما يكون التطبيق مفتوحًا على الجهازين وعلى الشبكة نفسها.";

impl Screens {
    fn sync_note(&self, text: &str) {
        self.app(|a| a.set_sync_note(text.into()));
    }

    /// The app is in front: listens if there is anyone to listen to.
    pub(crate) fn sync_wake(&self) {
        let dir = self.state().dir.clone();
        let paired = hp_sync::is_paired(&dir);
        self.app(|a| a.set_paired(paired));
        if !paired {
            self.sync_note(ALONE);
            return;
        }
        self.listen();
        self.sync_soon();
    }

    /// Whether this device can be found on the network.
    fn listen(&self) -> bool {
        let mut s = self.state();
        if s.sync.server.is_none() {
            let at = SocketAddr::from((Ipv4Addr::UNSPECIFIED, hp_sync::PORT));
            s.sync.server = Server::start(&s.dir, at).ok();
        }
        s.sync.server.is_some()
    }

    /// The app is put aside: stops listening, unless a code is waiting to be
    /// typed on the other device.
    pub(crate) fn sync_rest(&self) {
        let mut s = self.state();
        if !s.sync.server.as_ref().is_some_and(Server::inviting) {
            s.sync.server = None;
        }
    }

    pub(crate) fn sync_tick(&self) {
        let (due, waiting) = {
            let s = self.state();
            let due = s.sync.asked.is_some_and(|t| t.elapsed().as_secs() >= EVERY);
            (due, s.sync.server.as_ref().is_some_and(Server::inviting))
        };
        let mut shown = false;
        self.app(|a| shown = !a.get_code().is_empty());
        if shown && !waiting {
            // The code was used, or its time is over.
            let paired = hp_sync::is_paired(&self.state().dir);
            self.app(|a| {
                a.set_code("".into());
                a.set_paired(paired);
            });
            self.sync_note(if paired {
                DONE
            } else {
                "انتهى وقت الرمز. أظهر رمزًا جديدًا."
            });
            if paired {
                self.sync_soon();
            }
        }
        if due {
            self.sync_soon();
        }
    }

    /// Exchanges the marks with every paired device that can be reached.
    pub(crate) fn sync_soon(&self) {
        let dir = {
            let mut s = self.state();
            if s.sync.busy {
                s.sync.again = true;
                return;
            }
            if !hp_sync::is_paired(&s.dir) {
                return;
            }
            s.sync.busy = true;
            s.sync.asked = Some(Instant::now());
            s.dir.clone()
        };
        self.sync_note(WAIT);
        std::thread::spawn(move || {
            let met = hp_sync::sync(&dir).unwrap_or(0);
            with_screens(move |s| {
                let again = {
                    let mut s = s.state();
                    s.sync.busy = false;
                    std::mem::take(&mut s.sync.again)
                };
                s.sync_note(if met > 0 { DONE } else { LATE });
                s.marks_from_outside();
                if again {
                    s.sync_soon();
                }
            });
        });
    }

    pub(crate) fn sync_do(&self, what: &str) {
        match what {
            "invite" => {
                let code = self.listen().then(|| {
                    let s = self.state();
                    s.sync.server.as_ref().and_then(|s| s.invite().ok())
                });
                match code.flatten() {
                    Some(code) => {
                        let code = digits(&format!("{} {}", &code[..4], &code[4..]));
                        self.app(|a| a.set_code(code.into()));
                        self.sync_note(
                            "اكتب هذا الرمز على الجهاز الآخر خلال خمس دقائق، وأبقِ هذه الصفحة مفتوحة.",
                        );
                    }
                    None => self
                        .sync_note("تعذّر الاتصال بشبكة المنزل. تأكد من الواي فاي ثم أعد المحاولة."),
                }
            }
            "now" => self.sync_soon(),
            "unpair" => {
                {
                    let mut s = self.state();
                    s.sync.server = None;
                    s.sync.asked = None;
                }
                let done = hp_sync::unpair(&self.state().dir).is_ok();
                self.app(|a| a.set_paired(!done));
                self.sync_note(if done {
                    ALONE
                } else {
                    "تعذّر إلغاء الربط."
                });
            }
            _ => {}
        }
    }

    pub(crate) fn pair(&self, code: &str) {
        let code = code.to_owned();
        let dir = self.state().dir.clone();
        self.sync_note("جارٍ البحث عن الجهاز الآخر…");
        std::thread::spawn(move || {
            let paired = hp_sync::pair(&dir, &code).is_ok();
            with_screens(move |s| {
                if paired {
                    s.app(|a| a.set_paired(true));
                    s.sync_wake();
                } else {
                    s.sync_note("لم يتم الربط. تأكد من الرمز، ومن أن الجهازين على الشبكة نفسها والرمز ظاهر على الجهاز الآخر.");
                }
            });
        });
    }
}
