//! The user's settings, kept in `%APPDATA%\TinyASR Dictate\settings.ini`, and starting with Windows.

use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::Mutex;

use windows_sys::Win32::System::Registry::*;

use crate::keys::{Binds, HOTKEYS, LANGS};
use crate::win::{APP, w};

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub binds: Binds,
    /// A microphone's id; None for the Windows default.
    pub mic: Option<String>,
    /// Show the words while speaking.
    pub live: bool,
}

const DEFAULT: Settings = Settings { binds: [Some(0), Some(1)], mic: None, live: true };

static CURRENT: Mutex<Settings> = Mutex::new(DEFAULT);

pub fn get() -> Settings {
    CURRENT.lock().unwrap().clone()
}

/// Reads the settings file. False if there is none yet: the first run.
pub fn load() -> bool {
    let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) else { return false };
    *CURRENT.lock().unwrap() = parse(&text);
    true
}

/// Uses the settings without saving them.
pub fn use_for_now(s: Settings) {
    *CURRENT.lock().unwrap() = s;
}

/// Uses the settings from now on, and saves them.
pub fn set(s: Settings) -> Result<(), String> {
    let text = format(&s);
    use_for_now(s);
    let p = path().ok_or("no application data folder")?;
    std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(p, text)).map_err(|e| e.to_string())
}

fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(APP).join("settings.ini"))
}

fn format(s: &Settings) -> String {
    let mut out = String::new();
    for (lang, bind) in LANGS.iter().zip(s.binds) {
        out += &format!("key_{}={}\n", lang.code, bind.map_or("Off", |k| HOTKEYS[k].name));
    }
    out + &format!("microphone={}\nlive_text={}\n", s.mic.as_deref().unwrap_or(""), s.live as u8)
}

/// Anything missing or unknown keeps its default.
fn parse(text: &str) -> Settings {
    let mut s = DEFAULT;
    for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let value = value.trim();
        match name.trim() {
            "microphone" => s.mic = (!value.is_empty()).then(|| value.to_string()),
            "live_text" => s.live = value != "0",
            name => {
                if let Some(i) = LANGS.iter().position(|l| name.strip_prefix("key_") == Some(l.code)) {
                    if value == "Off" {
                        s.binds[i] = None;
                    } else if let Some(k) = HOTKEYS.iter().position(|h| h.name == value) {
                        s.binds[i] = Some(k);
                    }
                }
            }
        }
    }
    s
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

pub fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w(RUN_KEY).as_ptr(), w(APP).as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}

pub fn set_autostart(on: bool) -> bool {
    unsafe {
        if on {
            let v = w(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, w(RUN_KEY).as_ptr(), w(APP).as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) == 0
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, w(RUN_KEY).as_ptr(), w(APP).as_ptr()) == 0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving() {
        for s in [DEFAULT, Settings { binds: [None, Some(6)], mic: Some("wasapi:{0.0.1}.{a=b}".into()), live: false }] {
            assert_eq!(parse(&format(&s)), s);
        }
    }

    #[test]
    fn bad_values_keep_defaults() {
        assert_eq!(parse("junk\nkey_en=Nonsense\nkey_xx=F9\nother=1\n"), DEFAULT);
    }
}
