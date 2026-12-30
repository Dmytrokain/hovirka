//! The user's settings, kept in `settings.ini` in the app's settings folder.
//!
//! The settings window is a separate process: it writes the file, and the running app notices the change.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::keys::{Bind, HOTKEYS};
use crate::{langs, platform, words};

/// What a settings file without a value for it means, and the start for new users.
const DEFAULT: Settings = Settings {
    binds: Vec::new(),
    mic: None,
    live: true,
    words: Vec::new(),
    hands_free: false,
    undo_key: None,
    fillers: false,
    commands: false,
    snippets: Vec::new(),
    rules: Vec::new(),
    cloud: false,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub binds: Vec<Bind>,
    /// A microphone's id; None for the system's default.
    pub mic: Option<String>,
    /// Show the words while speaking.
    pub live: bool,
    /// The user's own words: see `words`.
    pub words: Vec<String>,
    /// Two quick taps on a hotkey dictate until the next press.
    pub hands_free: bool,
    /// The place in `HOTKEYS` of the key that takes back the last text.
    pub undo_key: Option<usize>,
    /// Leave out sounds of hesitation.
    pub fillers: bool,
    /// Follow spoken commands such as "new line".
    pub commands: bool,
    /// Longer texts for short phrases: see `text::snippets`.
    pub snippets: Vec<String>,
    /// What is different in some programs: see `text::rules`.
    pub rules: Vec<String>,
    /// Send a text to Claude when the user asks for a rewrite in it: see `text::ask`. The key is in `platform::secret`.
    pub cloud: bool,
}

static CURRENT: Mutex<Settings> = Mutex::new(DEFAULT);

/// English, and the system's language if it's another one.
fn first() -> Settings {
    let mut codes = vec!["en"];
    codes.extend(platform::locale().and_then(|l| langs::from_locale(&l)).filter(|l| *l != "en"));
    let binds = codes.iter().enumerate().map(|(key, lang)| Bind { key, lang: lang.to_string() }).collect();
    Settings { binds, ..DEFAULT }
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
    out += &format!("hands_free={}\nfillers={}\ncommands={}\ncloud={}\n", s.hands_free as u8, s.fillers as u8, s.commands as u8, s.cloud as u8);
    if let Some(k) = s.undo_key {
        out += &format!("undo_key={}\n", HOTKEYS[k].name);
    }
    for (name, list) in [("word", &s.words), ("snippet", &s.snippets), ("rule", &s.rules)] {
        for e in list {
            out += &format!("{name}={e}\n");
        }
    }
    out
}

/// Leaves out what it doesn't know.
fn parse(text: &str) -> Settings {
    let mut s = DEFAULT;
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
            "snippet" => {
                s.snippets.extend(words::lines(value));
                continue;
            }
            "rule" => {
                s.rules.extend(words::lines(value));
                continue;
            }
            "hands_free" => {
                s.hands_free = value == "1";
                continue;
            }
            "fillers" => {
                s.fillers = value == "1";
                continue;
            }
            "commands" => {
                s.commands = value == "1";
                continue;
            }
            "cloud" => {
                s.cloud = value == "1";
                continue;
            }
            "undo_key" => {
                s.undo_key = HOTKEYS.iter().position(|h| h.name == value);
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
            Settings { binds: vec![bind(0, "en"), bind(1, "no-Bokmål"), bind(5, "zh-Hant")], ..DEFAULT },
            Settings { mic: Some("wasapi:{0.0.1}.{a=b}".into()), live: false, words: vec!["GitHub".into(), "a = b=c".into()], ..DEFAULT },
            Settings { hands_free: true, undo_key: Some(3), fillers: true, commands: true, snippets: vec![r"sig = A,\nB".into()], rules: vec!["telegram = no-period".into()], cloud: true, ..DEFAULT },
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
