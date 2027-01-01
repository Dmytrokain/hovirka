//! The user's settings, kept in `settings.ini` in the app's settings folder.
//!
//! The settings window is a separate process: it writes the file, and the running app notices the change.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

use crate::cloud::Service;
use crate::keys::{Bind, Hotkey};
use crate::look::Look;
use crate::slang::Chosen;
use crate::talk::store::Keep;
use crate::sounds;
use crate::tr::{self, Ui};
use crate::{langs, platform, words};

/// What a settings file without a value for it means, and the start for new users.
const DEFAULT: Settings = Settings {
    binds: Vec::new(),
    mic: None,
    live: true,
    words: Vec::new(),
    hands_free: false,
    undo_key: None,
    greet: true,
    sounds: sounds::Set::Drops,
    moving: true,
    talk_lang: None,
    talk_remind: true,
    talk_echo: true,
    talk_keep: Keep::Always,
    milestones: true,
    fillers: false,
    commands: false,
    snippets: Vec::new(),
    rules: Vec::new(),
    cloud: false,
    service: Service::Claude,
    server: String::new(),
    model: String::new(),
    name: String::new(),
    heard: Vec::new(),
    seen: String::new(),
    styles: Vec::new(),
    slang: Chosen::NONE,
    look: Look::FIRST,
    ui: None,
    tips: Vec::new(),
};

/// The latest version with something to show in "What's new".
pub const NEWS: &str = "1.3";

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
    /// Takes back the last text.
    pub undo_key: Option<Hotkey>,
    /// Show for a moment, as the app starts, that it's on.
    pub greet: bool,
    /// What is heard as dictation begins and ends.
    pub sounds: sounds::Set,
    /// Whether the icon in the tray moves.
    pub moving: bool,
    /// Tell now and then how much was dictated.
    pub milestones: bool,
    /// Leave out sounds of hesitation.
    pub fillers: bool,
    /// Follow spoken commands such as "new line".
    pub commands: bool,
    /// Longer texts for short phrases: see `text::snippets`.
    pub snippets: Vec<String>,
    /// What is different in some programs: see `text::rules`.
    pub rules: Vec<String>,
    /// Have a text rewritten when the user asks for it in the text: see `text::ask`. The keys are in `platform::secret`.
    pub cloud: bool,
    /// Who rewrites.
    pub service: Service,
    /// The user's own server and the model on it, for `Service::Server`.
    pub server: String,
    pub model: String,
    /// What the user calls the app when asking for something. Empty for its own name, which always works too.
    pub name: String,
    /// How that name is recognized when said, as "uk=Джарвіс".
    pub heard: Vec<String>,
    /// The version whose news were shown last.
    pub seen: String,
    /// The user's own ways of rewriting, as "for customers = Politely and short": see `text::ask`.
    pub styles: Vec<String>,
    /// The ready sets of slang.
    pub slang: Chosen,
    pub look: Look,
    /// The language of the windows; None for the system's.
    pub ui: Option<Ui>,
    /// The tips the user has closed: see `features`.
    pub tips: Vec<String>,
    /// The only language of conversations; None to recognize it phrase by phrase.
    pub talk_lang: Option<String>,
    /// Remind, as a recording begins, to tell the others about it.
    pub talk_remind: bool,
    /// Take the computer's sound out of the microphone.
    pub talk_echo: bool,
    /// How long conversations are kept.
    pub talk_keep: Keep,
}

/// What a hotkey is for: a language, by its place in `binds`, or taking back the last text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slot {
    Lang(usize),
    Undo,
}

impl Settings {
    /// The model for each of the chosen languages, in their order: see `langs::models_for`.
    pub fn models(&self) -> Vec<Option<&'static langs::Model>> {
        langs::models_for(&self.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>())
    }

    /// The codes of the chosen languages, each once: two keys may be for one.
    pub fn langs(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for b in &self.binds {
            if !all.contains(&b.lang) {
                all.push(b.lang.clone());
            }
        }
        all
    }

    /// The first of the usual keys that nothing uses yet.
    pub fn free_key(&self) -> Option<Hotkey> {
        Hotkey::firsts().find(|k| self.undo_key != Some(*k) && self.binds.iter().all(|b| b.key != *k))
    }

    pub fn hotkey(&self, slot: Slot) -> Option<Hotkey> {
        match slot {
            Slot::Lang(i) => self.binds.get(i).map(|b| b.key),
            Slot::Undo => self.undo_key,
        }
    }

    /// A hotkey by its name for a language, unless one of them is unknown or the key is taken.
    fn bind(&mut self, key: &str, lang: &str) {
        let (Some(key), Some(_)) = (Hotkey::named(key), langs::name(lang)) else { return };
        if self.binds.iter().all(|b| b.key != key) {
            self.binds.push(Bind { key, lang: lang.to_string() });
        }
    }

    /// Takes the name the user gave the app. Its own always works, so that one counts as none. A new name forgets how the
    /// old one was heard: then this is true. Other capitals are heard the same.
    pub fn rename(&mut self, typed: &str) -> bool {
        let mut name = one_line(typed);
        if name.to_lowercase() == "hovirka" {
            name.clear();
        }
        let renamed = name.to_lowercase() != self.name.to_lowercase();
        if renamed {
            self.heard.clear();
        }
        self.name = name;
        renamed
    }

    /// Who else uses this hotkey.
    pub fn user_of(&self, key: Hotkey, except: Slot) -> Option<Slot> {
        (0..self.binds.len()).map(Slot::Lang).chain([Slot::Undo]).find(|s| *s != except && self.hotkey(*s) == Some(key))
    }

    /// Gives the hotkey to this one. Whoever had it gets the old one, so that no key means two things.
    pub fn give(&mut self, slot: Slot, key: Hotkey) {
        let (old, other) = (self.hotkey(slot), self.user_of(key, slot));
        for (slot, key) in [(Some(slot), Some(key)), (other, old)] {
            match (slot, key) {
                (Some(Slot::Lang(i)), Some(k)) if i < self.binds.len() => self.binds[i].key = k,
                // A language can't be without a key; there was none to swap with only for undoing.
                (Some(Slot::Lang(i)), None) if i < self.binds.len() => {
                    if let Some(k) = self.free_key() {
                        self.binds[i].key = k;
                    }
                }
                (Some(Slot::Undo), k) => self.undo_key = k,
                _ => {}
            }
        }
    }

    /// Whether this version has news the user hasn't seen.
    pub fn has_news(&self, version: &str) -> bool {
        let number = |v: &str| v.split('.').map(|n| n.parse().unwrap_or(0)).take(2).collect::<Vec<u32>>();
        number(version) >= number(NEWS) && number(&self.seen) < number(NEWS)
    }
}

static CURRENT: Mutex<Settings> = Mutex::new(DEFAULT);

/// English, and the system's language if it's another one.
fn first() -> Settings {
    let mut codes = vec!["en"];
    codes.extend(platform::locale().and_then(|l| langs::from_locale(&l)).filter(|l| *l != "en"));
    let binds = codes.iter().enumerate().filter_map(|(n, lang)| Some(Bind { key: Hotkey::first(n)?, lang: lang.to_string() })).collect();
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

/// For a window, a process of its own: reads what another one saved since `seen`, when the file it knows was written.
/// Whether there was anything new.
pub fn reload(seen: &mut Option<SystemTime>) -> bool {
    let at = std::fs::metadata(path()).and_then(|m| m.modified()).ok();
    if at.is_none() || at == *seen {
        return false;
    }
    let was = get();
    if !load() {
        use_for_now(was); // it couldn't be read just now
        return false;
    }
    *seen = at;
    true
}

/// Uses the settings without saving them.
pub fn use_for_now(s: Settings) {
    // The tests choose theirs themselves.
    if !cfg!(test) {
        tr::set(Ui::choose(s.ui, platform::ui_language().as_deref()));
    }
    *CURRENT.lock().unwrap() = s;
}

/// Uses the settings from now on, and saves them.
pub fn set(s: Settings) -> Result<(), String> {
    let text = format(&s);
    use_for_now(s);
    let (p, new) = (path(), path().with_extension("new"));
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    // In one step, so the running app never reads half a file.
    write_private(&new, &text).and_then(|_| std::fs::rename(&new, &p)).map_err(|e| e.to_string())
}

/// For this user only: snippets can have an address or a phone number in them.
fn write_private(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        // One left behind by an older version would keep its permissions.
        _ = std::fs::remove_file(path);
        std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    }
    std::io::Write::write_all(&mut open.open(path)?, text.as_bytes())
}

pub fn path() -> PathBuf {
    platform::settings_dir().join("settings.ini")
}

/// So that nothing typed or pasted becomes another setting.
pub fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn format(s: &Settings) -> String {
    let mut out = String::new();
    for b in &s.binds {
        out += &format!("hold={}|{}\n", b.key.name(), b.lang);
    }
    out += &format!("microphone={}\nlive_text={}\n", one_line(s.mic.as_deref().unwrap_or("")), s.live as u8);
    out += &format!("hands_free={}\nfillers={}\ncommands={}\ncloud={}\n", s.hands_free as u8, s.fillers as u8, s.commands as u8, s.cloud as u8);
    out += &format!("service={}\nserver={}\nmodel={}\nname={}\nseen={}\n", s.service.id(), one_line(&s.server), one_line(&s.model), one_line(&s.name), s.seen);
    out += &format!("greet={}\nsounds={}\nmoving_icon={}\nmilestones={}\n", s.greet as u8, s.sounds.id(), s.moving as u8, s.milestones as u8);
    out += &format!("talk_lang={}\ntalk_remind={}\ntalk_echo={}\ntalk_keep={}\n", s.talk_lang.as_deref().unwrap_or(""), s.talk_remind as u8, s.talk_echo as u8, s.talk_keep.id());
    if let Some(k) = s.undo_key {
        out += &format!("undo_key={}\n", k.name());
    }
    if let Some(ui) = s.ui {
        out += &format!("windows_language={}\n", ui.code());
    }
    out += &s.look.save();
    out += &s.slang.save();
    for (name, list) in [("word", &s.words), ("snippet", &s.snippets), ("rule", &s.rules), ("heard", &s.heard), ("style", &s.styles), ("tip", &s.tips)] {
        for e in list {
            out += &format!("{name}={}\n", e.replace(['\n', '\r'], " "));
        }
    }
    out
}

/// Leaves out what it doesn't know.
pub fn parse(text: &str) -> Settings {
    let mut s = DEFAULT;
    for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let (name, value) = (name.trim(), value.trim());
        match name {
            "microphone" => s.mic = (!value.is_empty()).then(|| value.to_string()),
            "live_text" => s.live = value != "0",
            "hands_free" => s.hands_free = value == "1",
            "greet" => s.greet = value != "0",
            "sounds" => s.sounds = sounds::Set::ALL.into_iter().find(|v| v.id() == value).unwrap_or(s.sounds),
            "moving_icon" => s.moving = value != "0",
            "milestones" => s.milestones = value != "0",
            "fillers" => s.fillers = value == "1",
            "commands" => s.commands = value == "1",
            "cloud" => s.cloud = value == "1",
            "service" => s.service = Service::ALL.into_iter().find(|v| v.id() == value).unwrap_or(Service::Claude),
            "server" => s.server = value.into(),
            "model" => s.model = value.into(),
            "name" => s.name = value.into(),
            "seen" => s.seen = value.into(),
            "talk_lang" => s.talk_lang = langs::name(value).map(|_| value.to_string()),
            "talk_remind" => s.talk_remind = value != "0",
            "talk_echo" => s.talk_echo = value != "0",
            "talk_keep" => s.talk_keep = Keep::ALL.into_iter().find(|v| v.id() == value).unwrap_or_default(),
            "undo_key" => s.undo_key = Hotkey::named(value),
            "word" => s.words.extend(words::lines(value)),
            "snippet" => s.snippets.extend(words::lines(value)),
            "rule" => s.rules.extend(words::lines(value)),
            "style" => s.styles.extend(words::lines(value)),
            "heard" => s.heard.push(value.into()),
            "tip" => s.tips.push(value.into()),
            "windows_language" => s.ui = Ui::named(value),
            "hold" => {
                if let Some((key, lang)) = value.split_once('|') {
                    s.bind(key, lang);
                }
            }
            // Version 1.
            "key_en" => s.bind(value, "en"),
            "key_uk" => s.bind(value, "uk"),
            _ => _ = s.slang.read(name, value) || s.look.read(name, value),
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bind(key: usize, lang: &str) -> Bind {
        Bind { key: Hotkey::first(key).unwrap(), lang: lang.into() }
    }

    #[test]
    fn survives_saving() {
        for s in [
            Settings { binds: vec![bind(0, "en"), bind(1, "no-Bokmål"), bind(5, "zh-Hant")], ..DEFAULT },
            Settings { mic: Some("wasapi:{0.0.1}.{a=b}".into()), live: false, greet: false, words: vec!["GitHub".into(), "a = b=c".into()], ..DEFAULT },
            Settings { hands_free: true, undo_key: Hotkey::named("Space").map(|k| Hotkey { with: 3, ..k }), fillers: true, commands: true, snippets: vec![r"sig = A,\nB".into()], rules: vec!["telegram = no-period".into()], cloud: true, ..DEFAULT },
            Settings { service: Service::Server, server: "http://localhost:11434/v1".into(), model: "llama3.2".into(), name: "Джарвіс".into(), heard: vec!["en=Jarvis".into()], seen: "1.1".into(), ..DEFAULT },
            Settings { sounds: sounds::Set::Off, moving: false, milestones: false, ..DEFAULT },
            Settings { ui: Some(Ui::Ukrainian), tips: vec!["slang".into()], ..DEFAULT },
            Settings { styles: vec!["для клієнтів = Ввічливо, a = b.".into()], ..DEFAULT },
        ] {
            assert_eq!(parse(&format(&s)), s);
        }
    }

    #[test]
    fn no_key_means_two_things() {
        let key = |n| Hotkey::first(n).unwrap();
        let mut s = Settings { binds: vec![bind(0, "en"), bind(1, "uk")], undo_key: None, ..DEFAULT };
        s.give(Slot::Lang(0), key(5));
        assert_eq!(s.binds, [bind(5, "en"), bind(1, "uk")]);
        assert_eq!(s.user_of(key(1), Slot::Lang(0)), Some(Slot::Lang(1)));
        s.give(Slot::Lang(0), key(1));
        assert_eq!(s.binds, [bind(1, "en"), bind(5, "uk")]);
        // The undo key had nothing to give in return.
        s.give(Slot::Undo, key(1));
        assert_eq!((s.binds.clone(), s.undo_key), (vec![bind(0, "en"), bind(5, "uk")], Some(key(1))));
        s.give(Slot::Undo, key(5));
        assert_eq!((s.binds.clone(), s.undo_key), (vec![bind(0, "en"), bind(1, "uk")], Some(key(5))));
        assert_eq!(s.user_of(key(5), Slot::Undo), None);
    }

    #[test]
    fn news_are_shown_once() {
        let seen = |v: &str| Settings { seen: v.into(), ..DEFAULT };
        assert!(seen("").has_news("1.3.0") && seen("1.2").has_news("1.3.3") && seen("1.2").has_news("1.10.0"));
        assert!(!seen("1.3").has_news("1.3.1") && !seen("").has_news("1.2.0") && !seen("2.0").has_news("2.0.0"));
    }

    #[test]
    fn leaves_out_nonsense_and_keys_used_twice() {
        let k = Hotkey::first(0).unwrap().name();
        assert_eq!(parse(&format!("junk\nhold=Nope|en\nhold={k}|xx\nhold={k}|de\nhold={k}|fr\n")).binds, [bind(0, "de")]);
    }

    #[cfg(windows)]
    #[test]
    fn reads_version_1() {
        let s = parse("key_en=Off\nkey_uk=Right Alt\nmicrophone=\nlive_text=0\n");
        assert_eq!((s.binds, s.live), (vec![bind(1, "uk")], false));
    }
}
