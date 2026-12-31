//! What the label shows beside its wave.

use crate::keys::Bind;

/// The language as shown beside the wave: its first part, in capitals.
pub fn tag(lang: &str) -> String {
    lang.split('-').next().unwrap_or(lang).to_uppercase()
}

/// The key held for this language, as short as it can be said.
pub fn key_tag(binds: &[Bind], lang: &str) -> String {
    let Some(b) = binds.iter().find(|b| b.lang == lang) else { return String::new() };
    let name = b.key.name();
    if b.key.with != 0 {
        return b.key.shown(); // all of a combination has to be said
    }
    // not translated: names of keys
    let short = if cfg!(target_os = "macos") {
        [("Option", "⌥"), ("Command", "⌘"), ("Control", "⌃")].iter().find(|(n, _)| name.contains(n)).map(|(_, k)| *k)
    } else {
        [("Alt", "Alt"), ("Ctrl", "Ctrl"), ("Menu", "Menu")].iter().find(|(n, _)| name.contains(n)).map(|(_, k)| *k)
    };
    short.map_or_else(|| b.key.shown(), String::from)
}
