//! What happens to the recognized text before it's typed, step by step. Each step is off or empty until the user
//! sets it up.

pub mod commands;
pub mod fillers;
pub mod rules;
pub mod snippets;

use crate::settings::Settings;
use crate::words;

#[derive(Clone, Debug, PartialEq)]
pub enum Typed {
    /// To be typed. Its line breaks are ones the user asked for.
    Text(String),
    /// The user said to take back the last dictation.
    Undo,
}

/// `app` is the program it will be typed into: see `platform::active_app`.
pub fn finish(text: &str, lang: &str, app: Option<&str>, s: &Settings) -> Typed {
    // The model's own line breaks could send a half-finished chat message.
    let mut t = text.replace(['\n', '\r'], " ");
    if s.commands && commands::is_undo(&t, lang) {
        return Typed::Undo;
    }
    if s.fillers {
        t = fillers::remove(&t, lang);
    }
    if s.commands {
        t = commands::apply(&t, lang);
    }
    t = words::fix(&t, &s.words);
    t = snippets::expand(&t, &s.snippets);
    Typed::Text(rules::apply(&t, app, &s.rules))
}
