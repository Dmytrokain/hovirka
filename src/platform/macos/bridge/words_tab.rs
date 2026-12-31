//! The words as chips, the snippets and the app rules as rows. An entry of the settings that isn't understood is neither shown nor lost.

use std::ffi::c_char;

use super::{arg, change, give, js};
use crate::settings::{self, Settings};
use crate::settings_window::lists::{add_word, word_parts};
use crate::{learn, platform, words};
use crate::text::{rules, snippets};

pub(super) fn state(s: &Settings) -> String {
    let phrases: Vec<String> = s
        .snippets
        .iter()
        .filter_map(|e| snippets::pair(e).map(|(phrase, text)| format!("{{\"entry\":{},\"phrase\":{},\"text\":{}}}", js(e), js(&phrase), js(&text))))
        .collect();
    let apps: Vec<String> = rules::list(&s.rules)
        .iter()
        .map(|(name, on)| format!("{{\"name\":{},\"on\":[{},{},{}]}}", js(name), on[0], on[1], on[2]))
        .collect();
    let words: Vec<String> = s
        .words
        .iter()
        .map(|e| {
            let (word, sounds) = word_parts(e);
            format!("{{\"entry\":{},\"word\":{},\"sounds\":{}}}", js(e), js(&word), js(&sounds.unwrap_or_default()))
        })
        .collect();
    format!("\"words\":[{}],\"snippets\":[{}],\"rules\":[{}]", words.join(","), phrases.join(","), apps.join(","))
}

/// Adds a finished word, and how it sounds if that is given. False if there is nothing to add, or it is there already.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_word(word: *const c_char, sounds: *const c_char) -> bool {
    let (word, sounds) = (arg(word), arg(sounds));
    let mut added = false;
    // Nothing is saved for nothing.
    if add_word(&mut settings::get().words, &word, &sounds) {
        change(|s| added = add_word(&mut s.words, &word, &sounds));
    }
    added
}

/// A pasted list, added whole. False if it's one line, which stays in its box.
#[unsafe(no_mangle)]
pub extern "C" fn tad_paste_words(text: *const c_char) -> bool {
    let all = words::lines(&arg(text).replace('\r', "\n"));
    if all.len() < 2 {
        return false;
    }
    change(|s| {
        for (word, sounds) in all.iter().map(|l| word_parts(l)) {
            add_word(&mut s.words, &word, sounds.as_deref().unwrap_or(""));
        }
    });
    true
}

/// Its place, to bring it back to; -1 if it wasn't there.
#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_word(entry: *const c_char) -> i32 {
    let entry = arg(entry);
    let mut at = -1;
    change(|s| {
        if let Some(i) = s.words.iter().position(|e| *e == entry) {
            s.words.remove(i);
            at = i as i32;
        }
    });
    at
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_restore_word(entry: *const c_char, at: i32) {
    let entry = arg(entry);
    change(|s| {
        if !s.words.contains(&entry) {
            s.words.insert((at.max(0) as usize).min(s.words.len()), entry);
        }
    });
}

/// The open programs that have no rules yet. May take a while, so not for the main thread.
#[unsafe(no_mangle)]
pub extern "C" fn tad_open_apps() -> *mut c_char {
    let has = settings::get().rules;
    let all: Vec<String> = platform::open_apps().iter().filter(|name| rules::add(&mut has.clone(), name)).map(|name| js(name)).collect();
    give(format!("[{}]", all.join(",")))
}

/// Adds the user's own snippet. False if it can't be one.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_snippet(phrase: *const c_char, text: *const c_char) -> bool {
    let Some(entry) = snippets::entry(&arg(phrase), &arg(text)) else { return false };
    change(|s| s.snippets.push(entry));
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_snippet(entry: *const c_char) {
    let entry = arg(entry);
    change(|s| s.snippets.retain(|e| *e != entry));
}

/// Adds a program, without its full stop to begin with. False if it's there already, or can't be a name.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_rule(app: *const c_char) -> bool {
    let app = arg(app);
    let mut added = false;
    change(|s| {
        added = rules::add(&mut s.rules, &app);
        if added {
            rules::switch(&mut s.rules, &app, 0, true);
        }
    });
    added
}

/// Rules are those of `rules::RULES`.
#[unsafe(no_mangle)]
pub extern "C" fn tad_switch_rule(app: *const c_char, rule: i32, on: bool) {
    let app = arg(app);
    if let Ok(rule) = usize::try_from(rule)
        && rule < rules::RULES.len()
    {
        change(|s| rules::switch(&mut s.rules, &app, rule, on));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_rule(app: *const c_char) {
    let app = arg(app);
    change(|s| rules::remove(&mut s.rules, &app));
}

/// What can be remembered from a correction of the last text, three at most: the entry, whether it's among the words
/// already, and the other cases that aren't.
#[unsafe(no_mangle)]
pub extern "C" fn tad_suggest(typed: *const c_char, corrected: *const c_char) -> *mut c_char {
    let s = settings::get();
    let all: Vec<String> = learn::suggest(&arg(typed), &arg(corrected))
        .into_iter()
        .take(3)
        .map(|e| {
            let cases: Vec<String> = learn::forms(&e).iter().filter(|c| !s.words.contains(c)).map(|c| js(c)).collect();
            format!("{{\"entry\":{},\"known\":{},\"cases\":[{}]}}", js(&e), s.words.contains(&e), cases.join(","))
        })
        .collect();
    give(format!("[{}]", all.join(",")))
}

/// Adds these to the user's words, one in each line.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_words(text: *const c_char) {
    let text = arg(text);
    change(|s| s.words.extend(words::lines(&text)));
}
