//! The program in front.

use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType};
use objc2_core_graphics::*;

fn front() -> Option<Retained<NSRunningApplication>> {
    NSWorkspace::sharedWorkspace().frontmostApplication()
}

pub fn active_app() -> Option<String> {
    // Threads of our own have nothing else that frees what AppKit leaves behind.
    autoreleasepool(|_| front()?.localizedName().map(|n| n.to_string()))
}

/// The number of the front window, or of the process if it has none.
pub fn focus() -> Option<u64> {
    autoreleasepool(|_| {
        let pid = front()?.processIdentifier();
        Some(window_of(pid).unwrap_or(pid as u64))
    })
}

/// The process's front window. The list of windows needs no permission; only their names would.
fn window_of(pid: i32) -> Option<u64> {
    let option = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let list = CGWindowListCopyWindowInfo(option, kCGNullWindowID)?;
    // Dictionaries that describe the windows, the front one first.
    let windows = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let (owner, layer, number) = unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowNumber) };
    windows.iter().find_map(|w| {
        let get = |key: &CFString| -> Option<i64> { w.get(key)?.downcast_ref::<CFNumber>()?.as_i64() };
        // Layer 0 has the ordinary windows, not menus and the like.
        (get(owner) == Some(pid as i64) && get(layer) == Some(0)).then(|| get(number))?.map(|n| n as u64)
    })
}
