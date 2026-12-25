//! One question in, one answer out, both JSON: how Android's side asks.

use std::path::Path;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::settings::Settings;
use crate::{cities, home, plan};

#[derive(Deserialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
enum Ask {
    /// What to announce and when to be silent.
    Plan { dir: String, now: i64 },
    /// What to show.
    Home { dir: String, now: i64 },
    /// Every city to choose from.
    Cities,
    /// The settings.
    Settings { dir: String },
    /// Keep these settings.
    Save { dir: String, settings: Settings },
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
                "change": home::at(&settings, now).until,
            })
        }
        Ask::Home { dir, now } => json!(home::at(&Settings::load(Path::new(&dir)), now)),
        Ask::Cities => json!({
            "cities": cities::all()
                .iter()
                .map(|c| json!({ "id": c.id, "name": c.name }))
                .collect::<Vec<_>>(),
        }),
        Ask::Settings { dir } => json!(Settings::load(Path::new(&dir))),
        Ask::Save { dir, settings } => match settings.tidy().save(Path::new(&dir)) {
            Ok(()) => json!({ "ok": true }),
            Err(e) => json!({ "error": e.to_string() }),
        },
    }
}
