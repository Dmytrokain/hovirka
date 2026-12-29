//! Putting text into other programs.

use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

use crate::win::w;

/// Marks our own simulated key presses, so the keyboard hook ignores them.
pub const MAGIC: usize = 0x7A5D_1C7A;
const VK_UNASSIGNED: u16 = 0xE8;

fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: MAGIC } } }
}

fn send(k: &[INPUT]) {
    unsafe { SendInput(k.len() as u32, k.as_ptr(), size_of::<INPUT>() as i32) };
}

/// Pressing and releasing Alt alone opens a program's menu; a meaningless key in between prevents it.
pub fn mask_alt() {
    send(&[key(VK_UNASSIGNED, 0, 0), key(VK_UNASSIGNED, 0, KEYEVENTF_KEYUP)]);
}

/// Types text into the focused program, leaving the clipboard alone.
pub fn type_text(text: &str) {
    // With Ctrl or Alt still down, letters would act as shortcuts.
    let held = || [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|&k| unsafe { GetAsyncKeyState(k as i32) } < 0);
    while held() {
        std::thread::sleep(Duration::from_millis(10));
    }
    // A line break could send a half-finished chat message.
    let units: Vec<u16> = text.replace(['\n', '\r'], " ").encode_utf16().collect();
    for part in units.chunks(16) {
        let ev: Vec<INPUT> = part.iter().flat_map(|&c| [key(0, c, KEYEVENTF_UNICODE), key(0, c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect();
        send(&ev);
        std::thread::sleep(Duration::from_millis(5)); // some programs drop characters sent all at once
    }
}

pub fn copy(hwnd: HWND, text: &str) {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let t = w(text);
        let mem = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
        if !mem.is_null() {
            std::ptr::copy_nonoverlapping(t.as_ptr(), GlobalLock(mem) as *mut u16, t.len());
            GlobalUnlock(mem);
            SetClipboardData(13, mem); // CF_UNICODETEXT
        }
        CloseClipboard();
    }
}
