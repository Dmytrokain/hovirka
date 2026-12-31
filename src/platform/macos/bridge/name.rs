//! What the user calls the app, and how that is heard in each language.

use std::ffi::c_char;
use std::sync::Mutex;

use super::{arg, change};
use crate::{hear, settings};

pub(super) struct Hearing {
    /// The language being listened to, and the name it's for.
    pub(super) now: Option<(String, String)>,
    result: Option<Result<String, String>>,
    /// The language that failed last, and why.
    pub(super) problem: Option<(String, String)>,
}

pub(super) static HEARING: Mutex<Hearing> = Mutex::new(Hearing { now: None, result: None, problem: None });

/// Takes what was heard, on the main thread like every other change of the settings.
pub(super) fn keep_heard() {
    let (lang, name, result) = {
        let mut h = HEARING.lock().unwrap();
        let Some(result) = h.result.take() else { return };
        let Some((lang, name)) = h.now.take() else { return };
        (lang, name, result)
    };
    // A name chosen meanwhile has nothing to do with it.
    if settings::get().name.to_lowercase() != name.to_lowercase() {
        return;
    }
    match result {
        Ok(heard) => change(|s| hear::remember(&mut s.heard, &lang, &heard)),
        Err(e) => HEARING.lock().unwrap().problem = Some((lang, e)),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_name(name: *const c_char) {
    let name = arg(name);
    change(|s| {
        if s.rename(&name) {
            HEARING.lock().unwrap().problem = None;
        }
    });
}

/// Listens for the name in this language, one at a time.
#[unsafe(no_mangle)]
pub extern "C" fn tad_say_name(lang: *const c_char) {
    let lang = arg(lang);
    {
        let mut h = HEARING.lock().unwrap();
        if h.now.is_some() {
            return;
        }
        (h.now, h.problem) = (Some((lang.clone(), settings::get().name)), None);
    }
    std::thread::spawn(move || {
        let r = hear::once(&lang);
        HEARING.lock().unwrap().result = Some(r);
    });
}
