//! Choosing a hotkey: a keyboard hook of its own. The one installed last gets the keys first, so the running app, in
//! another process, doesn't see them.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::mpsc::channel;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::super::{Recorded, Recording};
use super::{ALTGR_FAKE_CTRL, typing};
use crate::tr::tr;

// Windows calls a hook on the thread that installed it.
thread_local!(static RECORDED: RefCell<Option<Recorded>> = const { RefCell::new(None) });

pub fn record(mut on_key: impl FnMut(u32, bool) + Send + 'static) -> Result<Recording, String> {
    give_up_raw_keys();
    // The fake Left Ctrl is hidden with AltGr, but says nothing about what was pressed.
    let (recorded, recording) = Recorded::new(move |code, down| {
        if code != FAKE {
            on_key(code, down);
        }
    });
    let (ready, installed) = channel();
    std::thread::spawn(move || unsafe {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), GetModuleHandleW(null()), 0);
        _ = ready.send(!hook.is_null());
        if hook.is_null() {
            return;
        }
        RECORDED.set(Some(recorded));
        // So that the loop wakes up to see that it's over.
        let timer = SetTimer(null_mut(), 0, 50, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if RECORDED.with_borrow_mut(|r| r.as_mut().is_none_or(Recorded::finished)) {
                break;
            }
        }
        KillTimer(null_mut(), timer);
        UnhookWindowsHookEx(hook);
    });
    match installed.recv() {
        Ok(true) => Ok(recording),
        _ => Err(tr("Could not listen to the keyboard.").into()),
    }
}

/// The window's library asks for the keyboard's raw input. While a process has that, Windows may not call its low-level
/// hook when one of its windows is in front, which is where a key is chosen. Nothing here reads raw input.
fn give_up_raw_keys() {
    let keyboard = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_REMOVE, hwndTarget: null_mut() };
    unsafe { RegisterRawInputDevices(&keyboard, 1, size_of::<RAWINPUTDEVICE>() as u32) };
}

/// The code under which the fake Left Ctrl of AltGr is taken; no real key has it.
const FAKE: u32 = 0x1_0000;

unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(lp as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != typing::MAGIC {
                let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN;
                let fake = (k.vkCode, k.scanCode) == ALTGR_FAKE_CTRL;
                // The state is still the one before this event.
                let before = GetAsyncKeyState(k.vkCode as i32) < 0;
                let code = if fake { FAKE } else { k.vkCode };
                if RECORDED.with_borrow_mut(|r| r.as_mut().is_some_and(|r| r.event(code, down, before))) {
                    return 1;
                }
            }
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}
