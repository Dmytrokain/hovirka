//! The snippets and the app rules as rows. An entry of the settings that isn't understood is neither shown nor lost.

use std::ffi::c_char;

use super::{arg, change, js};
use crate::settings::Settings;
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
    format!("\"snippets\":[{}],\"rules\":[{}]", phrases.join(","), apps.join(","))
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
