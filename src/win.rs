//! Small helpers for calling Windows.

use std::ptr::null_mut;

use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const APP: &str = "TinyASR Dictate";

/// Null-terminated UTF-16.
pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn message(text: &str) {
    unsafe { MessageBoxW(null_mut(), w(text).as_ptr(), w(APP).as_ptr(), MB_OK | MB_ICONINFORMATION) };
}
