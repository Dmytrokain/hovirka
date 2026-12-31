//! Putting text into other programs.

use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

use super::win::w;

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

/// A real key's press or release, with its scan code, which some programs look at.
fn press(vk: u16, flags: u32) -> INPUT {
    key(vk, unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16, flags)
}

/// With Ctrl or Alt still down, letters would act as shortcuts, and Backspace would take whole words. Not forever: the
/// system may be wrong about a key. Returns whether they are up.
fn wait_for_modifiers() -> bool {
    let held = || [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|&k| unsafe { GetAsyncKeyState(k as i32) } < 0);
    let since = Instant::now();
    while held() {
        if since.elapsed() > Duration::from_secs(10) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

fn send_slowly(k: &[INPUT]) {
    send(k);
    std::thread::sleep(Duration::from_millis(5)); // some programs drop characters sent all at once
}

/// Types text into the focused program, leaving the clipboard alone.
pub fn type_text(text: &str) {
    // Characters are sent as such, not as keys, so if a key is stuck they still arrive.
    wait_for_modifiers();
    for (i, line) in text.replace("\r\n", "\n").split(['\n', '\r']).enumerate() {
        // Enter alone could send a half-finished chat message.
        if i > 0 {
            send_slowly(&[press(VK_SHIFT, 0), press(VK_RETURN, 0), press(VK_RETURN, KEYEVENTF_KEYUP), press(VK_SHIFT, KEYEVENTF_KEYUP)]);
        }
        let units: Vec<u16> = line.encode_utf16().collect();
        for part in units.chunks(16) {
            let ev: Vec<INPUT> = part.iter().flat_map(|&c| [key(0, c, KEYEVENTF_UNICODE), key(0, c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)]).collect();
            send_slowly(&ev);
        }
    }
}

/// Presses Backspace that many times. False if that would have deleted something else.
pub fn backspace(characters: usize) -> bool {
    if !wait_for_modifiers() {
        return false;
    }
    let one = [press(VK_BACK, 0), press(VK_BACK, KEYEVENTF_KEYUP)];
    for start in (0..characters).step_by(16) {
        send_slowly(&one.repeat((characters - start).min(16)));
    }
    true
}

pub fn copy(hwnd: HWND, text: &str) {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let t = w(text);
        let mem = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2);
        let to = if mem.is_null() { std::ptr::null_mut() } else { GlobalLock(mem) as *mut u16 };
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(t.as_ptr(), to, t.len());
            GlobalUnlock(mem);
            SetClipboardData(13, mem); // CF_UNICODETEXT
        }
        CloseClipboard();
    }
}
