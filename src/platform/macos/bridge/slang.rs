//! The ready sets of slang. The state has only what the list of them shows; an opened one is asked for by itself.

use std::ffi::c_char;

use super::stage::SLANG;
use super::{arg, change, give, js};
use crate::settings::{self, Settings};
use crate::slang::{Chosen, SETS, Set};
use crate::langs;
use crate::tr::tr;

/// The sets of the user's languages, in the order of those.
pub(super) fn state(s: &Settings) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut sets = Vec::new();
    for b in &s.binds {
        if seen.contains(&b.lang.as_str()) {
            continue;
        }
        seen.push(&b.lang);
        for set in SETS.iter().filter(|set| set.lang == b.lang) {
            sets.push(format!(
                "{{\"id\":{},\"name\":{},\"lang\":{},\"demo\":{},\"langName\":{},\"on\":{},\"few\":{},\"own\":{},\"missing\":{}}}",
                js(set.id),
                js(set.name),
                js(set.lang),
                SLANG + SETS.iter().position(|o| o.id == set.id).unwrap_or(0),
                js(tr(langs::name(set.lang).unwrap_or("?"))),
                s.slang.is_on(set),
                js(&set.few(&s.slang)),
                s.slang.own(set).count(),
                s.slang.missing(set)
            ));
        }
    }
    format!("\"slang\":[{}]", sets.join(","))
}

/// The first of the user's languages that has sets.
pub(super) fn first_lang(s: &Settings) -> Option<&str> {
    s.binds.iter().map(|b| b.lang.as_str()).find(|l| SETS.iter().any(|set| set.lang == *l))
}

fn with(id: *const c_char, f: impl FnOnce(&mut Chosen, &Set)) {
    if let Some(set) = Set::named(&arg(id)) {
        change(|s| f(&mut s.slang, set));
    }
}

/// One set with its words; null if there is none with this id.
#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_set(id: *const c_char) -> *mut c_char {
    let Some(set) = Set::named(&arg(id)) else { return std::ptr::null_mut() };
    let chosen = settings::get().slang;
    let latin = chosen.in_latin(set);
    let example: Vec<String> = set.example(&chosen).iter().map(|(text, slang)| format!("{{\"text\":{},\"slang\":{slang}}}", js(text))).collect();
    let ways: Vec<String> = set.both_ways().iter().flatten().map(|w| js(w)).collect();
    let own: Vec<String> = chosen
        .own(set)
        .rev()
        .map(|e| format!("{{\"entry\":{},\"cases\":{}}}", js(e), !set.cases(e).is_empty()))
        .collect();
    let words: Vec<String> = set
        .words()
        .iter()
        .map(|w| {
            let shown = w.shown(latin);
            let other = if shown == w.word { w.latin } else { w.word };
            format!("{{\"word\":{},\"shown\":{},\"other\":{},\"meaning\":{},\"on\":{}}}", js(w.word), js(shown), js(other), js(w.meaning), !chosen.left_out(set, w.word))
        })
        .collect();
    give(format!("{{\"example\":[{}],\"ways\":[{}],\"latin\":{latin},\"own\":[{}],\"words\":[{}]}}", example.join(","), ways.join(","), own.join(","), words.join(",")))
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_switch(id: *const c_char, on: bool) {
    with(id, |c, set| c.switch(set, on));
}

/// Whether its borrowed words are written in Latin letters.
#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_latin(id: *const c_char, on: bool) {
    with(id, |c, set| c.write_latin(set, on));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_leave_out(id: *const c_char, word: *const c_char, out: bool) {
    let word = arg(word);
    with(id, |c, set| c.leave_out(set, &word, out));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_all_back(id: *const c_char) {
    with(id, |c, set| c.all_back(set));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_can_add(id: *const c_char, typed: *const c_char) -> bool {
    Set::named(&arg(id)).is_some_and(|set| settings::get().slang.can_add(set, &arg(typed)))
}

/// Adds the user's own entry to the set, if it can be added.
#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_add(id: *const c_char, typed: *const c_char) {
    let typed = arg(typed);
    with(id, |c, set| _ = c.add(set, &typed));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_slang_remove(id: *const c_char, entry: *const c_char) {
    let entry = arg(entry);
    with(id, |c, set| c.remove(set, &entry));
}
