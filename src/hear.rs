//! Learning how the name the user gave the app is recognized: they say it once in each language.
#![allow(dead_code)]

/// Listens for a moment and returns the name as recognized in this language, or what went wrong. Takes seconds.
pub fn once(lang: &str) -> Result<String, String> {
    _ = lang;
    Err("not made yet".into())
}

/// The name in what was recognized; None if that can't be one.
pub fn name(text: &str) -> Option<String> {
    _ = text;
    None
}

/// Remembers it in `settings.heard`, in place of what was heard in that language before.
pub fn remember(heard: &mut Vec<String>, lang: &str, name: &str) {
    _ = (heard, lang, name);
}
