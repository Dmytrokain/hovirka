//! What happens to the recognized text before it's typed, step by step. Each step is off or empty until the user
//! sets it up.

pub mod ask;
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
    /// To be rewritten by `cloud` as the user asked, and to go through `last` then.
    Ask {
        /// What to rewrite, without the request. The snippets aren't in it: they may hold what nobody said aloud.
        said: String,
        request: String,
        /// What to type if that fails, and what undoing brings back.
        original: String,
    },
}

/// `app` is the program it will be typed into: see `platform::active_app`.
pub fn finish(text: &str, lang: &str, app: Option<&str>, s: &Settings) -> Typed {
    // The model's own line breaks could send a half-finished chat message.
    let mut t = text.replace(['\n', '\r'], " ");
    if s.fillers {
        t = fillers::remove(&t, lang);
    }
    if s.commands && commands::is_undo(&t, lang) {
        return Typed::Undo;
    }
    if let Some((said, request)) = ask::split(&t, lang, &ask::own_names(s, lang)).filter(|_| s.cloud) {
        let said = own(said, lang, s);
        return Typed::Ask { original: last(&said, app, s), said, request: request.to_string() };
    }
    Typed::Text(last(&own(&t, lang, s), app, s))
}

/// The spoken line breaks, and the user's own words.
fn own(text: &str, lang: &str, s: &Settings) -> String {
    let t = if s.commands { commands::apply(text, lang) } else { text.to_string() };
    words::fix(&t, &s.words)
}

/// The last steps, for a rewritten text too.
pub fn last(text: &str, app: Option<&str>, s: &Settings) -> String {
    rules::apply(&snippets::expand(text, &s.snippets), app, &s.rules)
}

/// The parts of the text so far that will be followed, not typed: for the label. Only what `finish` would really do.
#[allow(dead_code)]
pub fn commands_in(text: &str, lang: &str, s: &Settings) -> Vec<std::ops::Range<usize>> {
    _ = (text, lang, s);
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    #[test]
    fn hesitation_does_not_hide_a_command() {
        let s = Settings { commands: true, fillers: true, ..settings::get() };
        assert_eq!(finish("Um, undo that.", "en", None, &s), Typed::Undo);
        assert_eq!(finish("One. Um, new line. Two", "en", None, &s), Typed::Text("One.\nTwo".into()));
    }
}
