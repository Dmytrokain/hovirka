//! The keys and the clicks, seen by an event tap.

use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

use objc2_core_foundation::{CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes};
use objc2_core_graphics::*;

use super::{APP, Recorded, Recording, trusted};
use crate::controller;
use crate::tr::fill;

/// Marks our own simulated key presses, so the event tap ignores them.
pub(super) const MAGIC: i64 = 0x7A5D_1C7A;

static TAP: AtomicPtr<CFMachPort> = AtomicPtr::new(null_mut());
/// Set while a hotkey is being chosen.
static RECORDED: Mutex<Option<Recorded>> = Mutex::new(None);

/// Whether the keys are seen.
pub fn listening() -> bool {
    !TAP.load(Relaxed).is_null()
}

pub(super) fn listen() -> bool {
    if !TAP.load(Relaxed).is_null() {
        return true;
    }
    if !trusted(false) {
        return false;
    }
    let keys = [CGEventType::KeyDown, CGEventType::KeyUp, CGEventType::FlagsChanged];
    let clicks = [CGEventType::LeftMouseDown, CGEventType::RightMouseDown, CGEventType::OtherMouseDown];
    let mask = keys.iter().chain(&clicks).fold(0, |m, t| m | 1u64 << t.0);
    unsafe {
        let tap = CGEvent::tap_create(CGEventTapLocation::SessionEventTap, CGEventTapPlacement::HeadInsertEventTap, CGEventTapOptions::Default, mask, Some(on_event), null_mut());
        let Some(tap) = tap else { return false };
        let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0);
        CFRunLoop::main().unwrap().add_source(source.as_deref(), kCFRunLoopCommonModes);
        CGEvent::tap_enable(&tap, true);
        TAP.store(CFRetained::into_raw(tap).as_ptr(), Relaxed);
    }
    true
}

/// The bit that says this very modifier key is down (NX_DEVICE...KEYMASK); the usual flags don't tell left from right.
fn modifier_bit(code: u32) -> Option<u64> {
    match code {
        59 => Some(0x1),
        56 => Some(0x2),
        60 => Some(0x4),
        55 => Some(0x8),
        54 => Some(0x10),
        58 => Some(0x20),
        61 => Some(0x40),
        62 => Some(0x2000),
        _ => None,
    }
}

/// Takes the keys for the caller: see `platform`.
pub fn record(on_key: impl FnMut(u32, bool) + Send + 'static) -> Result<Recording, String> {
    if !listening() {
        return Err(fill("Allow {app} under Accessibility in System Settings first.", &[("app", APP)]));
    }
    let (recorded, recording) = Recorded::new(on_key);
    *RECORDED.lock().unwrap() = Some(recorded);
    Ok(recording)
}

/// Whether the recording takes this event, and whether to hide it then. None if there's no recording.
fn recorded(code: u32, down: bool, repeat: bool) -> Option<bool> {
    // Taken out while it runs, so that what it calls may start another recording.
    let mut r = RECORDED.lock().unwrap().take()?;
    if r.finished() {
        return None;
    }
    // A repeat of a key that wasn't taken: it's held since before.
    let hide = r.event(code, down, repeat);
    RECORDED.lock().unwrap().get_or_insert(r);
    Some(hide)
}

/// Sees every key press and click. Of the keys only the hotkeys matter; nothing is stored. Must return fast.
unsafe extern "C-unwind" fn on_event(_: CGEventTapProxy, kind: CGEventType, event: NonNull<CGEvent>, _: *mut c_void) -> *mut CGEvent {
    let pass = event.as_ptr();
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        if let Some(tap) = unsafe { TAP.load(Relaxed).as_ref() } {
            CGEvent::tap_enable(tap, true);
        }
        return pass;
    }
    if matches!(kind, CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown) {
        controller::clicked();
        return pass;
    }
    let e = Some(unsafe { event.as_ref() });
    if CGEvent::integer_value_field(e, CGEventField::EventSourceUserData) == MAGIC {
        return pass;
    }
    let code = CGEvent::integer_value_field(e, CGEventField::KeyboardEventKeycode) as u32;
    let down = match kind {
        CGEventType::KeyDown => true,
        CGEventType::KeyUp => false,
        // Another modifier changing counts as a key press if any flag of it is on; that is close enough to cancel.
        _ => modifier_bit(code).map_or(true, |b| CGEvent::flags(e).0 & b != 0),
    };
    let repeat = CGEvent::integer_value_field(e, CGEventField::KeyboardEventAutorepeat) != 0;
    if let Some(hide) = recorded(code, down, repeat) {
        return if hide { null_mut() } else { pass };
    }
    if controller::key_event(code, down) && kind != CGEventType::FlagsChanged { null_mut() } else { pass }
}

/// The event tap sees all keys anyway.
pub fn hotkeys_changed() {}

pub fn hotkey_pressed() {}

pub fn is_down(code: u32) -> Option<bool> {
    // The key state is always "up" for the right-hand modifiers; their flag isn't. It's the same for both sides, which
    // is enough: in a combination either counts.
    let flag = match code {
        54 | 55 => Some(CGEventFlags::MaskCommand),
        58 | 61 => Some(CGEventFlags::MaskAlternate),
        59 | 62 => Some(CGEventFlags::MaskControl),
        56 | 60 => Some(CGEventFlags::MaskShift),
        _ => None,
    };
    Some(match flag {
        Some(f) => CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).contains(f),
        None => CGEventSource::key_state(CGEventSourceStateID::CombinedSessionState, code as u16),
    })
}
