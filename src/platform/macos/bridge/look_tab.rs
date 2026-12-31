//! How the words on screen look.

use std::ffi::c_char;

use super::{arg, change, give, js};
use crate::look::{self, Look, Rgb};

pub(super) fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// What the Look tab offers, which doesn't change.
#[unsafe(no_mangle)]
pub extern "C" fn tad_looks() -> *mut c_char {
    let themes: Vec<String> = look::THEMES
        .iter()
        .map(|t| {
            format!(
                "{{\"id\":{},\"name\":{},\"back\":{},\"text\":{},\"pale\":{},\"accent\":{},\"button\":{}}}",
                js(t.id), js(t.name), js(&hex(t.back)), js(&hex(t.text)), js(&hex(t.pale)), js(&hex(t.accent)), js(&hex(t.button))
            )
        })
        .collect();
    let swatches: Vec<String> = look::SWATCHES.iter().map(|(name, c)| format!("{{\"name\":{},\"color\":{}}}", js(name), js(&hex(*c)))).collect();
    let places: Vec<String> = look::PLACES.iter().map(|p| js(p)).collect();
    let sizes: Vec<String> = look::SIZES.iter().map(|z| z.to_string()).collect();
    give(format!("{{\"themes\":[{}],\"swatches\":[{}],\"places\":[{}],\"sizes\":[{}]}}", themes.join(","), swatches.join(","), places.join(","), sizes.join(",")))
}

pub(super) fn state(l: &Look) -> String {
    format!(
        "{{\"theme\":{},\"color\":{},\"accent\":{},\"button\":{},\"size\":{},\"lines\":{},\"solid\":{},\"place\":{},\"wave\":{},\"tags\":{},\"windows\":{}}}",
        l.theme,
        js(&hex(l.color.unwrap_or(l.theme().accent))),
        js(&hex(l.accent())),
        js(&hex(l.theme().button)),
        l.size,
        l.lines,
        l.solid,
        l.place,
        l.wave,
        l.tags,
        l.windows as i32
    )
}

/// One setting of the look, named and written as in the settings file.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_look(name: *const c_char, value: *const c_char) {
    let (name, value) = (arg(name), arg(value));
    change(|s| {
        s.look.read(&name, &value);
        // A theme comes with its own color.
        if name == "theme" {
            s.look.color = None;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_reset_look() {
    change(|s| s.look = Look::FIRST);
}
