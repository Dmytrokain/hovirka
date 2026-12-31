//! Says when a newer version of the app is out. Installing it is up to the user: a package or an archive.

use std::time::Duration;

use super::{APP, curl, data_dir, message};
use crate::tr::fill;

const LATEST: &str = "https://api.github.com/repos/Dmytrokain/hovirka/releases/latest";
const PAGE: &str = "https://github.com/Dmytrokain/hovirka/releases/latest";

/// Looks once a day, and tells of each version once. Runs forever.
pub fn watch() {
    let told = data_dir().join("newest-version");
    std::thread::sleep(Duration::from_secs(90)); // not while the program is still starting
    loop {
        if let Some(v) = latest().filter(|v| newer(v, env!("CARGO_PKG_VERSION"))) { // not translated
            if std::fs::read_to_string(&told).unwrap_or_default().trim() != v {
                _ = std::fs::create_dir_all(data_dir());
                _ = std::fs::write(&told, &v);
                message(&fill("{app} {version} is out. Get it from {page}", &[("app", APP), ("version", &v), ("page", PAGE)]));
            }
        }
        std::thread::sleep(Duration::from_secs(24 * 60 * 60));
    }
}

fn latest() -> Option<String> {
    let mut curl = curl();
    curl.args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--connect-timeout", "20"]);
    curl.args(["--header", "Accept: application/vnd.github+json", "--header", "X-GitHub-Api-Version: 2022-11-28", LATEST]); // not translated
    let out = curl.stdin(std::process::Stdio::null()).output().ok().filter(|o| o.status.success())?;
    tag(&String::from_utf8_lossy(&out.stdout))
}

/// The version in GitHub's answer; only digits and dots, since it is shown.
fn tag(json: &str) -> Option<String> {
    let v = json.split_once("\"tag_name\"")?.1.split('"').nth(1)?.trim_start_matches('v');
    (!v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).then(|| v.to_string())
}

fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|p| p.parse().unwrap_or(0)).collect::<Vec<u32>>();
    parts(a) > parts(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_newer_version() {
        assert_eq!(tag(r#"{"url": "x", "tag_name": "v2.10.0", "name": "y"}"#).as_deref(), Some("2.10.0"));
        assert_eq!(tag(r#"{"tag_name": "v2<b>"}"#), None);
        assert_eq!(tag(r#"{"message": "Not Found"}"#), None);
        assert!(newer("2.10.0", "2.9.1") && newer("3.0.0", "2.9.9"));
        assert!(!newer("2.1.0", "2.1.0") && !newer("2.0.9", "2.1.0"));
    }
}
