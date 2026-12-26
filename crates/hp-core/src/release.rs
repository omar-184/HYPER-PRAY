//! New versions of the app: reading GitHub's answer about the latest
//! release. Fetching is left to each system.
//!
//! The SHA-256 GitHub gives finds a file that arrived broken. It does not
//! guard against someone who can change the releases; on Android the
//! signature does.

use serde::Serialize;
use serde_json::Value;

/// The question that [`newer`] reads the answer to.
pub const LATEST: &str = "https://api.github.com/repos/omar-184/HYPER-PRAY/releases/latest";

/// Where every file of a release is.
const FILES: &str = "https://github.com/omar-184/HYPER-PRAY/releases/download/";

/// No file of this app is near this size.
const LARGEST: u64 = 200 << 20;

/// This version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A file that brings a newer version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct File {
    /// The version.
    pub version: String,
    /// Where it is.
    pub url: String,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256, in small letters.
    pub sha256: String,
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim_start_matches('v').split('.');
    let all = [parts.next()?, parts.next()?, parts.next()?].map(|p| p.parse().ok());
    match (all, parts.next()) {
        ([Some(a), Some(b), Some(c)], None) => Some([a, b, c]),
        _ => None,
    }
}

/// The file whose name ends in `end`, if `reply` tells of a version newer
/// than this one that has it.
pub fn newer(reply: &str, end: &str) -> Option<File> {
    newer_than(VERSION, reply, end)
}

fn newer_than(this: &str, reply: &str, end: &str) -> Option<File> {
    let reply: Value = serde_json::from_str(reply).ok()?;
    let tag = reply["tag_name"].as_str()?;
    let test = |key: &str| reply[key].as_bool().unwrap_or(false);
    if numbers(tag)? <= numbers(this)? || test("draft") || test("prerelease") {
        return None;
    }
    reply["assets"].as_array()?.iter().find_map(|a| {
        let url = a["browser_download_url"].as_str()?;
        let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?;
        let size = a["size"].as_u64()?;
        let sound = url.starts_with(&format!("{FILES}{tag}/"))
            && url.ends_with(end)
            && a["state"].as_str() == Some("uploaded")
            && sha256.len() == 64
            && sha256.chars().all(|c| c.is_ascii_hexdigit())
            && (1..=LARGEST).contains(&size);
        sound.then(|| File {
            version: tag.trim_start_matches('v').to_owned(),
            url: url.to_owned(),
            size,
            sha256: sha256.to_ascii_lowercase(),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn reply(tag: &str, url: &str) -> String {
        json!({
            "tag_name": tag, "draft": false, "prerelease": false,
            "assets": [{
                "browser_download_url": url, "state": "uploaded", "size": 28_000_000,
                "digest": format!("sha256:{}", "Ab".repeat(32)),
            }],
        })
        .to_string()
    }

    #[test]
    fn only_a_newer_version_from_this_repository_is_taken() {
        let end = "-android-arm64.apk";
        let good = |tag: &str| format!("{FILES}{tag}/HYPER-PRAY-{end}");
        let found = newer_than("0.9.0", &reply("v0.10.0", &good("v0.10.0")), end).unwrap();
        assert_eq!(found.version, "0.10.0");
        assert_eq!(found.sha256, "ab".repeat(32));
        for (tag, url) in [
            ("v0.9.0", good("v0.9.0")),
            ("v0.8.9", good("v0.8.9")),
            ("nightly", good("nightly")),
            (
                "v1.0.0",
                "https://example.com/a-android-arm64.apk".to_owned(),
            ),
            ("v1.0.0", good("v0.1.0")),
            ("v1.0.0", format!("{FILES}v1.0.0/HYPER-PRAY.exe")),
        ] {
            assert_eq!(
                newer_than("0.9.0", &reply(tag, &url), end),
                None,
                "{tag} {url}"
            );
        }
        assert_eq!(newer_than("0.9.0", "<html>", end), None);
    }
}
