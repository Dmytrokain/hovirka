//! The icon in the system tray and its menu.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::keys::{HOTKEYS, LANGS};
use crate::win::{APP, w};
use crate::{app, settings};

pub enum Choice {
    Settings,
    Copy,
    Quit,
}

pub fn add(hwnd: HWND) {
    unsafe {
        let mut n = data(hwnd);
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        n.uCallbackMessage = app::WM_TRAY;
        n.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as _);
        for (d, s) in n.szTip.iter_mut().zip(w(APP)) {
            *d = s;
        }
        Shell_NotifyIconW(NIM_ADD, &n);
    }
}

pub fn remove(hwnd: HWND) {
    unsafe { Shell_NotifyIconW(NIM_DELETE, &data(hwnd)) };
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n
}

/// Shows the menu at the mouse and waits for a choice.
pub fn menu(hwnd: HWND, can_copy: bool) -> Option<Choice> {
    unsafe {
        let m = CreatePopupMenu();
        for (lang, bind) in LANGS.iter().zip(settings::get().binds) {
            let how = bind.map_or("off".to_string(), |k| format!("hold {}", HOTKEYS[k].name));
            AppendMenuW(m, MF_STRING | MF_GRAYED, 0, w(&format!("{}: {how}", lang.name)).as_ptr());
        }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, 1, w("Settings…").as_ptr());
        AppendMenuW(m, if can_copy { MF_STRING } else { MF_GRAYED }, 2, w("Copy last text").as_ptr());
        AppendMenuW(m, MF_STRING, 3, w("Quit").as_ptr());
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd); // so the menu closes when you click elsewhere
        let id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, hwnd, null_mut());
        DestroyMenu(m);
        match id {
            1 => Some(Choice::Settings),
            2 => Some(Choice::Copy),
            3 => Some(Choice::Quit),
            _ => None,
        }
    }
}
