//! The user's settings, kept in `settings.ini` in the app's settings folder.
//!
//! The settings window is a separate process: it writes the file, and the running app notices the change.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::keys::{Bind, HOTKEYS};
use crate::{langs, platform, words};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub binds: Vec<Bind>,
    /// A microphone's id; None for the system's default.
    pub mic: Option<String>,
    /// Show the words while speaking.
    pub live: bool,
    /// The user's own words: see `words`.
    pub words: Vec<String>,
}

static CURRENT: Mutex<Settings> = Mutex::new(Settings { binds: Vec::new(), mic: None, live: true, words: Vec::new() });

/// English, and the system's language if it's another one.
fn first() -> Settings {
    let mut codes = vec!["en"];
    codes.extend(platform::locale().and_then(|l| langs::from_locale(&l)).filter(|l| *l != "en"));
    let binds = codes.iter().enumerate().map(|(key, lang)| Bind { key, lang: lang.to_string() }).collect();
    Settings { binds, mic: None, live: true, words: Vec::new() }
}

pub fn get() -> Settings {
    CURRENT.lock().unwrap().clone()
}

/// Reads the settings file. False if there is none yet: the first run.
pub fn load() -> bool {
    let text = std::fs::read_to_string(path());
    let found = text.is_ok();
    use_for_now(text.map_or_else(|_| first(), |t| parse(&t)));
    found
}

/// Uses the settings without saving them.
pub fn use_for_now(s: Settings) {
    *CURRENT.lock().unwrap() = s;
}

/// Uses the settings from now on, and saves them.
pub fn set(s: Settings) -> Result<(), String> {
    let text = format(&s);
    use_for_now(s);
    let (p, new) = (path(), path().with_extension("new"));
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    // In one step, so the running app never reads half a file.
    std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, &p)).map_err(|e| e.to_string())
}

pub fn path() -> PathBuf {
    platform::settings_dir().join("settings.ini")
}

fn format(s: &Settings) -> String {
    let mut out = String::new();
    for b in &s.binds {
        out += &format!("hold={}|{}\n", HOTKEYS[b.key].name, b.lang);
    }
    out += &format!("microphone={}\nlive_text={}\n", s.mic.as_deref().unwrap_or(""), s.live as u8);
    for w in &s.words {
        out += &format!("word={w}\n");
    }
    out
}

/// Leaves out what it doesn't know.
fn parse(text: &str) -> Settings {
    let mut s = Settings { binds: Vec::new(), mic: None, live: true, words: Vec::new() };
    for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let value = value.trim();
        let bind = match name.trim() {
            "microphone" => {
                s.mic = (!value.is_empty()).then(|| value.to_string());
                continue;
            }
            "live_text" => {
                s.live = value != "0";
                continue;
            }
            "word" => {
                s.words.extend(words::lines(value));
                continue;
            }
            "hold" => value.split_once('|'),
            // Version 1.
            "key_en" => Some((value, "en")),
            "key_uk" => Some((value, "uk")),
            _ => None,
        };
        let Some((key, lang)) = bind else { continue };
        if let (Some(key), Some(_)) = (HOTKEYS.iter().position(|h| h.name == key), langs::name(lang)) {
            if s.binds.iter().all(|b| b.key != key) {
                s.binds.push(Bind { key, lang: lang.to_string() });
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(key: usize, lang: &str) -> Bind {
        Bind { key, lang: lang.into() }
    }

    #[test]
    fn survives_saving() {
        for s in [
            Settings { binds: vec![bind(0, "en"), bind(1, "no-Bokmål"), bind(5, "zh-Hant")], mic: None, live: true, words: Vec::new() },
            Settings { binds: vec![], mic: Some("wasapi:{0.0.1}.{a=b}".into()), live: false, words: vec!["GitHub".into(), "a = b=c".into()] },
        ] {
            assert_eq!(parse(&format(&s)), s);
        }
    }

    #[test]
    fn leaves_out_nonsense_and_keys_used_twice() {
        let k = HOTKEYS[0].name;
        assert_eq!(parse(&format!("junk\nhold=Nope|en\nhold={k}|xx\nhold={k}|de\nhold={k}|fr\n")).binds, [bind(0, "de")]);
    }

    #[cfg(windows)]
    #[test]
    fn reads_version_1() {
        let s = parse("key_en=Off\nkey_uk=Right Alt\nmicrophone=\nlive_text=0\n");
        assert_eq!((s.binds, s.live), (vec![bind(1, "uk")], false));
    }
}
