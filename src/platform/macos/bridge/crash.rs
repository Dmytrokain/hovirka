//! The window after a crash: see `crate::crash`.

use std::ffi::c_char;
use std::sync::OnceLock;

use super::{give, js};
use crate::crash::{self, Crash, Ended};
use crate::settings;
use crate::tr::fill;

static CRASH: OnceLock<Crash> = OnceLock::new();

pub fn tell_crash(ended: &str) {
    _ = CRASH.set(Crash::new(ended));
    unsafe { super::tad_ui_open_crash() };
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_crash() -> *mut c_char {
    let Some(c) = CRASH.get() else { return give("null".into()) };
    let look = settings::get().look;
    let [r, g, b] = look.theme().button;
    give(format!(
        "{{\"title\":{},\"about\":{},\"text\":{},\"address\":{},\"again\":{},\"button\":\"#{r:02x}{g:02x}{b:02x}\",\"windows\":{}}}",
        js(c.ended.title()),
        js(c.ended.about()),
        js(&c.text),
        js(&c.address),
        c.ended != Ended::Window,
        look.windows as i32,
    ))
}

/// Starts the app again. What went wrong, empty if nothing did.
#[unsafe(no_mangle)]
pub extern "C" fn tad_crash_again() -> *mut c_char {
    give(crash::start_again().err().map_or(String::new(), |e| fill("Can't start: {error}", &[("error", &e)])))
}
