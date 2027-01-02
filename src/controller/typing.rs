//! What is typed into the program in front, and taken back again: dictations, and texts rewritten by a service.

use std::sync::Mutex;

use super::{Msg, send};
use crate::cloud::{self, Target};
use crate::recent::Recent;
use crate::text;
use crate::tr::{fill, tr};
use crate::undo::Undo;
use crate::{langs, platform, settings};

pub(super) static UNDO: Mutex<Undo> = Mutex::new(Undo::new());

static RECENT: Mutex<Recent> = Mutex::new(Recent::new());

/// Held while keystrokes are sent: typing and deleting at the same time would garble the text.
pub(super) static SENDING: Mutex<()> = Mutex::new(());

/// What follows a text, so that the next one doesn't stick to it.
pub(super) fn spaced(mut t: String, lang: &str) -> String {
    if langs::has_spaces(lang) && !t.ends_with('\n') {
        t.push(' ');
    }
    t
}

pub(super) fn type_text(t: String, lang: &str) {
    if t.is_empty() {
        return; // it was only sounds of hesitation
    }
    RECENT.lock().unwrap().add(&t);
    let all = {
        let _sending = SENDING.lock().unwrap();
        send_text(&spaced(t.clone(), lang), None, platform::focus())
    };
    send(Msg::Typed(t, lang.into()));
    if !all {
        RECENT.lock().unwrap().not_typed();
        send(Msg::Notice(tr("Your words weren't typed, as you switched windows. They're kept as the last text").into()));
    }
}

/// A text longer than this takes seconds to type, so it's typed in parts of this many characters.
const PART: usize = 1000;

/// Hands the text to `write` in parts, as long as `here` holds before each one after the first. Returns whether all of it went.
fn in_parts(t: &str, here: impl Fn() -> bool, mut write: impl FnMut(&str)) -> bool {
    let mut rest = t;
    loop {
        let (part, more) = rest.split_at(rest.char_indices().nth(PART).map_or(rest.len(), |(i, _)| i));
        write(part);
        rest = more;
        if rest.is_empty() {
            return true;
        }
        if !here() {
            return false;
        }
    }
}

/// Types into the window `focus`, which is in front, and remembers the text for undoing. `SENDING` must be held.
/// Returns false if the user went to another window before the end of a long text: the rest isn't typed there.
pub(super) fn send_text(t: &str, original: Option<&str>, focus: Option<u64>) -> bool {
    let before = UNDO.lock().unwrap().disturbances();
    let all = in_parts(t, || platform::focus() == focus, platform::type_text);
    let after = platform::focus();
    let mut undo = UNDO.lock().unwrap();
    if !all || after != focus {
        undo.disturbed(); // part of the text may have gone elsewhere
    } else if undo.disturbances() == before {
        match original {
            Some(original) => undo.rewritten(t, original, focus),
            None => undo.typed(t, focus),
        }
    }
    all
}

/// Has the chosen service rewrite what was said, and types that, or what was said if it can't. Takes seconds, and no lock is held
/// meanwhile: keys and undoing go on.
pub(super) fn rewrite(said: &str, request: &str, original: String, lang: &str) {
    // Where the user was when they asked.
    let (window, app) = (platform::focus(), platform::active_app());
    // Once, so that the label names the service that is called, even if the settings change meanwhile.
    let to = Target::of(&settings::get());
    // Kept from now on: the service may take long, or never answer.
    {
        let mut recent = RECENT.lock().unwrap();
        recent.add(&original);
        recent.not_typed();
    }
    send(Msg::Rewriting(to.service));
    let answer = cloud::ask(&to, said, request);
    let (text, undone, mut why) = match answer {
        Ok(a) => (text::rewritten(&a, app.as_deref(), &settings::get()), Some(original.clone()), None),
        Err(e) => (original.clone(), None, Some(fill("Not rewritten: {error}", &[("error", &e)]))),
    };
    let mut typed = false;
    {
        let _sending = SENDING.lock().unwrap();
        let mut here = platform::focus() == window;
        if here && !text.is_empty() {
            let undone = undone.map(|o| spaced(o, lang));
            here = send_text(&spaced(text.clone(), lang), undone.as_deref(), window);
            typed = here;
        }
        if !here {
            why = Some(tr("Not typed, as you switched windows. It's kept as the last text").into());
        }
        RECENT.lock().unwrap().rewritten(&original, &text, typed);
    }
    send(Msg::Rewritten(typed.then(|| (text, lang.into())), why));
}

/// Takes back the last text, if nothing else has happened since. In place of a rewritten one comes what was said.
/// `spoken`: whoever said so is told if it can't be done, as nothing would show that they were heard.
pub(super) fn undo(spoken: bool) {
    // Over both steps, so that nothing else is typed in between.
    let _sending = SENDING.lock().unwrap();
    let focus = platform::focus(); // before the lock, which the keyboard hook waits for
    let (n, original) = UNDO.lock().unwrap().take_back(focus);
    if n == 0 {
        if spoken {
            send(Msg::Notice(tr("Nothing to take back: something was pressed or clicked since then").into()));
        }
        return;
    }
    if !platform::backspace(n) {
        return;
    }
    let Some(original) = original else { return };
    RECENT.lock().unwrap().replace(original.trim_end_matches(' '));
    if platform::focus() != focus || !send_text(&original, None, focus) {
        RECENT.lock().unwrap().not_typed();
        send(Msg::Notice(tr("Your words weren't typed, as you switched windows. They're kept as the last text").into()));
    }
}

pub fn last_text() -> String {
    recent().into_iter().next().unwrap_or_default()
}

/// The last texts, the newest first.
pub fn recent() -> Vec<String> {
    RECENT.lock().unwrap().all()
}

/// The user did something else, so the last text can't be taken back anymore. Must be quick.
pub(super) fn disturbed() {
    UNDO.lock().unwrap().disturbed();
}

/// Types the last text once more, for the menu.
#[cfg(target_os = "linux")]
pub fn type_last_again() {
    let _sending = SENDING.lock().unwrap();
    platform::type_text(&last_text());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(t: &str, parts_here: usize) -> (bool, String, usize) {
        let (mut out, mut n) = (String::new(), 0);
        let checks = std::cell::Cell::new(0);
        let all = in_parts(t, || checks.replace(checks.get() + 1) < parts_here, |p| {
            out.push_str(p);
            n += 1;
        });
        (all, out, n)
    }

    #[test]
    fn a_long_text_stops_when_the_window_changes() {
        let long = "ї🙂".repeat(1250); // 2500 characters
        assert_eq!(typed(&long, 9), (true, long.clone(), 3));
        let (all, out, n) = typed(&long, 1);
        assert_eq!((all, out.chars().count(), n), (false, 2000, 2));
        // An ordinary text goes at once, without a look at the window.
        assert_eq!(typed("коротко", 0), (true, "коротко".into(), 1));
        assert_eq!(typed(&"a".repeat(PART), 0).2, 1);
    }
}
