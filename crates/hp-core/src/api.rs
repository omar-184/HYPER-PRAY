//! One question in, one answer out, both JSON: how Android's side asks.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::settings::Settings;
use crate::{home, plan, release};

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
enum Ask {
    /// What to announce and when to be silent.
    Plan { dir: String, now: i64 },
    /// What to show.
    Home { dir: String, now: i64 },
    /// What stays in the notifications.
    Bar { dir: String, now: i64 },
    /// The settings.
    Settings { dir: String },
    /// Whether the app may stop for a moment now.
    Calm { dir: String, now: i64 },
    /// The file to fetch, if GitHub's answer holds a newer version.
    Release { reply: String, end: String },
}

/// Answers a question. A question that cannot be answered gets
/// `{"error": …}`.
pub fn answer(question: &str) -> String {
    let answer = match serde_json::from_str(question) {
        Ok(ask) => reply(ask),
        Err(e) => json!({ "error": e.to_string() }),
    };
    answer.to_string()
}

fn reply(ask: Ask) -> Value {
    match ask {
        Ask::Plan { dir, now } => {
            let settings = Settings::load(Path::new(&dir));
            json!({
                "events": plan::events(&settings, now),
                "silences": plan::silences(&settings, now),
                "vibrate": settings.quiet_vibrate,
                "adhan": settings.adhan,
                "bar": settings.bar,
                "change": home::at(&settings, now).until,
            })
        }
        Ask::Home { dir, now } => json!(home::at(&Settings::load(Path::new(&dir)), now)),
        Ask::Bar { dir, now } => json!(home::bar(&Settings::load(Path::new(&dir)), now)),
        Ask::Calm { dir, now } => json!({
            "calm": plan::calm(&Settings::load(Path::new(&dir)), now)
        }),
        Ask::Release { reply, end } => json!({ "file": release::newer(&reply, &end) }),
        Ask::Settings { dir } => json!(Settings::load(Path::new(&dir))),
    }
}
