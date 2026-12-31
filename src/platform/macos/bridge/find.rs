//! Finding a setting by a word: what `search` finds on Windows and Linux, with the heading each is under.

use std::ffi::c_char;

use super::{arg, give, js};

/// The same file again, so that there is no second list: `ITEMS`, with the headings, is private to the other windows.
#[path = "../../../settings_window/search.rs"]
#[allow(dead_code)]
mod list;

#[unsafe(no_mangle)]
pub extern "C" fn tad_find(typed: *const c_char) -> *mut c_char {
    let all: Vec<String> = list::find(&arg(typed))
        .into_iter()
        .filter_map(|e| list::ITEMS.iter().find(|i| i.entry == e))
        .map(|i| format!("{{\"title\":{},\"tab\":{},\"part\":{}}}", js(i.entry.title), js(i.entry.tab), js(i.part)))
        .collect();
    give(format!("[{}]", all.join(",")))
}
