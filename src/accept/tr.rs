use std::collections::HashMap;
use std::path::Path;

use crate::tr::{self, Ui};

#[test]
fn speaks_the_systems_language_until_told_otherwise() {
    for uk in ["uk", "uk-UA", "uk_UA.UTF-8", "UK-ua"] {
        assert_eq!(Ui::choose(None, Some(uk)), Ui::Ukrainian);
        assert_eq!(Ui::choose(Some(Ui::English), Some(uk)), Ui::English);
    }
    for other in [None, Some("en-GB"), Some("de"), Some("C"), Some("")] {
        assert_eq!(Ui::choose(None, other), Ui::English);
    }
}

#[test]
fn fills_places_in_a_text() {
    assert_eq!(tr::fill("Hold {key} for {what}, {no}", &[("key", "{what}"), ("what", "it")]), "Hold {what} for it, {no}");
    tr::set(Ui::Ukrainian);
    assert_eq!(tr::tr("No speech heard"), "Мови не чутно");
    assert_eq!(tr::tr("Not in the tables"), "Not in the tables");
}

fn places(text: &str) -> Vec<&str> {
    let mut all: Vec<&str> = text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).collect();
    all.sort();
    all
}

#[test]
fn the_tables_are_sound() {
    let mut seen: HashMap<String, String> = HashMap::new();
    for (en, uk) in tr::entries() {
        assert!(!en.trim().is_empty() && !uk.trim().is_empty(), "{en:?}");
        assert_eq!(places(&en), places(&uk), "{en:?}");
        // The same text means the same in every part of the app.
        if let Some(before) = seen.insert(en.clone(), uk.clone()) {
            assert_eq!(before, uk, "{en:?} is translated in two ways");
        }
        for wrong in ["ы", "э", "ъ", "ё"] {
            assert!(!uk.to_lowercase().contains(wrong), "{uk:?}");
        }
    }
}

/// The texts in double quotes of a source file that look like something for the user: they begin with a capital.
/// Left out: comments, tests, and lines after "// not translated:" until an empty one, or that end with "// not translated".
fn texts(file: &Path) -> Vec<(usize, String)> {
    let all = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
    let mut out = Vec::new();
    let mut skip = false;
    for (n, line) in all.split("#[cfg(test)]\nmod tests").next().unwrap().lines().enumerate() {
        let t = line.trim();
        skip = (skip && !t.is_empty()) || t.starts_with("// not translated:");
        if skip || t.starts_with("//") || t.ends_with("// not translated") {
            continue;
        }
        let mut rest = line;
        while let Some((_, after)) = rest.split_once('"') {
            let mut end = 0;
            let mut escaped = false;
            for c in after.chars() {
                if c == '"' && !escaped {
                    break;
                }
                escaped = c == '\\' && !escaped;
                end += c.len_utf8();
            }
            let text = after[..end].replace("\\n", "\n").replace("\\\"", "\"");
            rest = after.get(end + 1..).unwrap_or("");
            let mut c = text.chars();
            if c.next().is_some_and(|c| c.is_ascii_uppercase() || c == '“') && c.next().is_some_and(char::is_alphabetic) {
                out.push((n + 1, text));
            }
        }
    }
    out
}

fn files(at: &str, out: &mut Vec<std::path::PathBuf>) {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(at);
    if p.is_dir() {
        for f in std::fs::read_dir(p).unwrap() {
            files(f.unwrap().path().to_str().unwrap(), out);
        }
    } else {
        out.push(p);
    }
}

/// Every text for the user in these files has a translation.
fn translated(at: &[&str]) {
    let known: HashMap<String, String> = tr::entries().collect();
    let mut all = Vec::new();
    at.iter().for_each(|f| files(f, &mut all));
    let missing: Vec<String> = all.iter().flat_map(|f| texts(f).into_iter().filter(|t| !known.contains_key(&t.1)).map(move |(n, t)| format!("{}:{n} {t:?}", f.file_name().unwrap().display()))).collect();
    assert!(missing.is_empty(), "{} without a translation:\n{}", missing.len(), missing[..missing.len().min(40)].join("\n"));
}

#[test]
fn messages_and_menus() {
    translated(&["src/keys.rs", "src/controller.rs", "src/cloud.rs", "src/models.rs", "src/audio.rs", "src/hear.rs", "src/recog.rs", "src/api_key.rs", "src/main.rs", "src/crash.rs", "src/crash_window.rs", "src/look.rs", "src/slang.rs", "src/platform/windows", "src/platform/linux", "src/platform/macos/mod.rs", "src/platform/macos/permissions.rs", "src/platform/macos/places.rs", "src/platform/macos/secret.rs"]);
}

#[test]
fn languages_have_names() {
    let known: HashMap<String, String> = tr::entries().collect();
    let missing: Vec<&str> = crate::langs::MODELS.iter().flat_map(|m| m.langs).map(|l| l.1).filter(|n| !known.contains_key(*n)).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn the_stage_and_the_list() {
    translated(&["src/features.rs", "src/demo.rs", "src/demo"]);
}

#[test]
fn the_tour_and_the_news() {
    translated(&["src/tour_window.rs", "src/settings_window.rs", "src/settings_window/news.rs", "src/settings_window/help.rs", "src/settings_window/panel.rs", "src/settings_window/lists.rs", "src/settings_window/guide.rs"]);
}

#[test]
fn the_settings() {
    let all = ["ai", "choose", "dictation", "languages", "look_tab", "preview", "setup", "slang", "styles", "tabs", "widgets"].map(|f| format!("src/settings_window/{f}.rs"));
    translated(&all.each_ref().map(|f| f.as_str()));
}

#[test]
fn the_windows_of_macos() {
    translated(&["src/platform/macos/ui", "src/platform/macos/bridge"]);
}

#[test]
fn the_presence() {
    translated(&["src/presence.rs", "src/clock.rs", "src/recent.rs", "src/sounds.rs", "src/meter.rs"]);
}

/// All of them, also new files.
#[test]
fn the_new_windows() {
    translated(&["src/settings_window.rs", "src/settings_window"]);
}
