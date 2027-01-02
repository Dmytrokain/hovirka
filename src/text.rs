//! What happens to the recognized text before it's typed, step by step. Each step is off or empty until the user
//! sets it up.

pub mod ask;
pub mod commands;
pub mod fillers;
pub mod rules;
pub mod snippets;

use std::ops::Range;

use crate::settings::Settings;
use crate::{slang, words};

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
    let t = heard(text, lang, s);
    match meant(&t, lang, s) {
        Meant::Undo => Typed::Undo,
        Meant::Ask(f) => {
            let said = own(&t[..f.said], lang, s);
            // What is sent has how to write a style, not only its name.
            Typed::Ask { original: last(&said, app, s), said, request: ask::explain(&t[f.request], &s.styles) }
        }
        Meant::Text => Typed::Text(last(&own(&t, lang, s), app, s)),
    }
}

/// As `finish`, for a dictation whose live text ended as `live`: a request that was shown there isn't lost.
pub fn finish_seen(text: &str, live: &str, lang: &str, app: Option<&str>, s: &Settings) -> Typed {
    let typed = finish(text, lang, app, s);
    if !s.cloud || !matches!(typed, Typed::Text(_)) {
        return typed;
    }
    let Some((said, request)) = ask::seen(&heard(text, lang, s), &heard(live, lang, s), lang, &ask::own_names(s, lang), &s.styles) else { return typed };
    let said = own(&said, lang, s);
    Typed::Ask { original: last(&said, app, s), said, request: ask::explain(&request, &s.styles) }
}

/// The text as it is read for commands.
fn heard(text: &str, lang: &str, s: &Settings) -> String {
    // The model's own line breaks could send a half-finished chat message.
    let t = text.replace(['\n', '\r'], " ");
    if s.fillers { fillers::remove(&t, lang) } else { t }
}

enum Meant {
    Undo,
    Ask(ask::Found),
    Text,
}

/// What the whole text is, for `finish` and `commands_in` alike.
fn meant(t: &str, lang: &str, s: &Settings) -> Meant {
    if s.commands && commands::is_undo(t, lang) {
        return Meant::Undo;
    }
    match s.cloud.then(|| ask::find(t, lang, &ask::own_names(s, lang), &s.styles)).flatten() {
        Some(f) => Meant::Ask(f),
        None => Meant::Text,
    }
}

/// The spoken line breaks, the slang and the user's own words.
fn own(text: &str, lang: &str, s: &Settings) -> String {
    let t = if s.commands { commands::apply(text, lang) } else { text.to_string() };
    words::fix(&t, &slang::entries(s, lang))
}

/// The last steps, for a rewritten text too.
pub fn last(text: &str, app: Option<&str>, s: &Settings) -> String {
    rules::apply(&snippets::expand(text, &s.snippets), app, &s.rules)
}

/// What to type of a service's answer.
pub fn rewritten(answer: &str, app: Option<&str>, s: &Settings) -> String {
    last(&rules::safe(answer, app), app, s)
}

/// The parts of the text so far that will be followed, not typed: for the label. Only what `finish` would really do.
pub fn commands_in(text: &str, lang: &str, s: &Settings) -> Vec<Range<usize>> {
    let t = heard(text, lang, s);
    let breaks = |part: &str| if s.commands { commands::breaks(part, lang) } else { Vec::new() };
    let found = match meant(&t, lang, s) {
        Meant::Undo => return vec![text.len() - text.trim_start().len()..text.trim_end().len()],
        Meant::Ask(f) => {
            let mut found = breaks(&t[..f.said]);
            found.push(f.name..f.request.end);
            found
        }
        Meant::Text => breaks(&t),
    };
    if s.fillers && !found.is_empty() { place_back(&found, &t, text, lang) } else { found }
}

/// Moves places in the text without the sounds of hesitation to where they are in the text with them.
fn place_back(found: &[Range<usize>], without: &str, with: &str, lang: &str) -> Vec<Range<usize>> {
    // The words that stay are the same in both, one for one.
    let now = ask::words(without);
    let mut before = Vec::with_capacity(now.len());
    for word in with.split_whitespace().filter(|w| !fillers::remove(w, lang).is_empty()) {
        let at = word.as_ptr() as usize - with.as_ptr() as usize;
        before.extend(ask::words(word).into_iter().map(|w| (at + w.0, at + w.1)));
    }
    let place = |r: &Range<usize>| {
        let first = now.partition_point(|w| w.0 < r.start);
        let end = now.partition_point(|w| w.1 <= r.end);
        Some(before.get(first)?.0..before.get(end.checked_sub(1)?)?.1)
    };
    found.iter().filter_map(place).collect()
}

/// With a capital, for a message that is shown by itself. They are written to follow other words.
pub fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    /// Only when switched on, and never instead of what the final text itself says.
    #[test]
    fn a_request_lost_at_the_end_is_followed() {
        let on = Settings { cloud: true, commands: true, ..settings::get() };
        let (text, live) = ("Звіт завтра, говірка короче.", "Звіт завтра, говірка коротше.");
        let Typed::Ask { said, request, original } = finish_seen(text, live, "uk", None, &on) else { panic!() };
        assert_eq!((said.as_str(), request.as_str(), original.as_str()), ("Звіт завтра", "коротше", "Звіт завтра"));
        assert_eq!(finish_seen("Скасуй.", live, "uk", None, &on), Typed::Undo);
        let off = Settings { cloud: false, ..on };
        assert!(matches!(finish_seen(text, live, "uk", None, &off), Typed::Text(_)));
    }

    /// The marks are places in the text as it was given.
    #[test]
    fn marks_stay_in_place_around_hesitation() {
        let s = Settings { cloud: true, commands: true, fillers: true, ..settings::get() };
        for (t, lang, marked) in [
            ("Um, one. Um, new line. Uh, two. Hovirka, um, make it, er, shorter.", "en", vec!["new line", "Hovirka, um, make it, er, shorter"]),
            ("Ем, молоко,\nновий рядок, хліб", "uk", vec!["новий рядок"]),
            (" Um, undo that. ", "en", vec!["Um, undo that."]),
        ] {
            assert_eq!(commands_in(t, lang, &s).into_iter().map(|r| &t[r]).collect::<Vec<_>>(), marked, "{t}");
        }
    }

    #[test]
    fn hesitation_does_not_hide_a_command() {
        let s = Settings { commands: true, fillers: true, ..settings::get() };
        assert_eq!(finish("Um, undo that.", "en", None, &s), Typed::Undo);
        assert_eq!(finish("One. Um, new line. Two", "en", None, &s), Typed::Text("One.\nTwo".into()));
    }
}
