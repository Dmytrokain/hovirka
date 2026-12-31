//! Typing into the program in front.

use std::time::Duration;

use objc2_core_graphics::*;

use super::keys::MAGIC;

const RETURN: u16 = 36;
const BACKSPACE: u16 = 51;
const SHIFT: u16 = 56;

/// With Command or Control still down, letters would act as shortcuts, and Backspace would take whole words.
fn wait_for_modifiers() {
    let held = CGEventFlags::MaskCommand | CGEventFlags::MaskControl | CGEventFlags::MaskAlternate | CGEventFlags::MaskShift;
    let since = std::time::Instant::now();
    // Not forever: a stuck key mustn't keep the words.
    while CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).intersects(held) && since.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn pause() {
    std::thread::sleep(Duration::from_millis(8)); // some programs drop text that comes all at once
}

/// A real key's press or release, marked as ours.
fn press(code: u16, down: bool, flags: CGEventFlags) {
    let e = CGEvent::new_keyboard_event(None, code, down);
    let e = e.as_deref();
    CGEvent::set_flags(e, flags);
    CGEvent::set_integer_value_field(e, CGEventField::EventSourceUserData, MAGIC);
    CGEvent::post(CGEventTapLocation::HIDEventTap, e);
}

pub fn type_text(text: &str) {
    wait_for_modifiers();
    for (i, line) in text.replace("\r\n", "\n").split(['\n', '\r']).enumerate() {
        // Enter alone could send a half-finished chat message.
        if i > 0 {
            press(SHIFT, true, CGEventFlags::MaskShift);
            press(RETURN, true, CGEventFlags::MaskShift);
            press(RETURN, false, CGEventFlags::MaskShift);
            press(SHIFT, false, CGEventFlags(0));
            pause();
        }
        // An event holds at most 20 UTF-16 units; characters must not be split.
        let mut part: Vec<u16> = Vec::new();
        for c in line.chars() {
            if part.len() + c.len_utf16() > 20 {
                type_part(&part);
                part.clear();
            }
            part.extend_from_slice(c.encode_utf16(&mut [0; 2]));
        }
        type_part(&part);
    }
}

/// Presses Backspace that many times.
pub fn backspace(characters: usize) -> bool {
    wait_for_modifiers();
    for _ in 0..characters {
        press(BACKSPACE, true, CGEventFlags(0));
        press(BACKSPACE, false, CGEventFlags(0));
        pause();
    }
    true // each press says itself that no modifier is down
}

fn type_part(units: &[u16]) {
    if units.is_empty() {
        return;
    }
    for down in [true, false] {
        let e = CGEvent::new_keyboard_event(None, 0, down);
        let e = e.as_deref();
        unsafe { CGEvent::keyboard_set_unicode_string(e, units.len() as _, units.as_ptr()) };
        CGEvent::set_flags(e, CGEventFlags(0));
        CGEvent::set_integer_value_field(e, CGEventField::EventSourceUserData, MAGIC);
        CGEvent::post(CGEventTapLocation::HIDEventTap, e);
    }
    pause();
}
