//! Finding a setting by a word, with the heading each is under.

use std::ffi::c_char;

use super::{arg, give, js};
use crate::settings_window::search;

#[unsafe(no_mangle)]
pub extern "C" fn tad_find(typed: *const c_char) -> *mut c_char {
    let all: Vec<String> = search::find(&arg(typed))
        .into_iter()
        .filter_map(|e| search::ITEMS.iter().find(|i| i.entry == e))
        .map(|i| format!("{{\"title\":{},\"tab\":{},\"part\":{}}}", js(i.entry.title), js(i.entry.tab), js(i.part)))
        .collect();
    give(format!("[{}]", all.join(",")))
}
