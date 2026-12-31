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
    {
        let _sending = SENDING.lock().unwrap();
        send_text(&spaced(t.clone(), lang), None, platform::focus());
    }
    send(Msg::Typed(t, lang.into()));
}

/// Types into the window `focus`, which is in front, and remembers the text for undoing. `SENDING` must be held.
pub(super) fn send_text(t: &str, original: Option<&str>, focus: Option<u64>) {
    let before = UNDO.lock().unwrap().disturbances();
    platform::type_text(t);
    let after = platform::focus();
    let mut undo = UNDO.lock().unwrap();
    if after != focus {
        undo.disturbed(); // part of the text may have gone elsewhere
    } else if undo.disturbances() == before {
        match original {
            Some(original) => undo.rewritten(t, original, focus),
            None => undo.typed(t, focus),
        }
    }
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
        Ok(a) => (text::last(&a, app.as_deref(), &settings::get()), Some(original.clone()), None),
        Err(e) => (original.clone(), None, Some(fill("Not rewritten: {error}", &[("error", &e)]))),
    };
    let mut typed = false;
    {
        let _sending = SENDING.lock().unwrap();
        if platform::focus() != window {
            why = Some(tr("Not typed, as you switched windows. It's kept as the last text").into());
        } else if !text.is_empty() {
            let undone = undone.map(|o| spaced(o, lang));
            send_text(&spaced(text.clone(), lang), undone.as_deref(), window);
            typed = true;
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
    if platform::focus() == focus {
        send_text(&original, None, focus);
    } else {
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
