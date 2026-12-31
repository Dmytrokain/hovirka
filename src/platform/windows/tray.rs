//! The icon in the system tray and its menu.

use std::ptr::{null, null_mut};

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::win::w;
use crate::platform::APP;
use super::WM_TRAY;
use crate::controller;
use crate::settings::NEWS;

pub enum Choice {
    News,
    Tour,
    Settings,
    Update,
    Copy,
    Quit,
}

static PAUSED: AtomicBool = AtomicBool::new(false);

/// Whether the taskbar is light, which Windows 10 and 11 let the user choose.
fn light_taskbar() -> bool {
    let mut v: u32 = 0;
    let mut size = 4u32;
    let key = w(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), w("SystemUsesLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut v as *mut u32).cast(), &mut size) };
    r == 0 && v != 0
}

/// The icon for the taskbar's color, crossed out while paused, at the size of the tray.
fn icon() -> HICON {
    let id = 2 + light_taskbar() as usize + 2 * PAUSED.load(Relaxed) as usize;
    unsafe {
        let (cx, cy) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
        LoadImageW(GetModuleHandleW(null()), id as _, IMAGE_ICON, cx, cy, LR_DEFAULTCOLOR) as HICON
    }
}

/// Another icon: the taskbar's color changed, or dictation was paused or resumed.
pub fn update(hwnd: HWND, paused: bool) {
    PAUSED.store(paused, Relaxed);
    unsafe {
        let mut n = data(hwnd);
        n.uFlags = NIF_ICON;
        n.hIcon = icon();
        Shell_NotifyIconW(NIM_MODIFY, &n);
    }
}

pub fn add(hwnd: HWND) {
    unsafe {
        let mut n = data(hwnd);
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        n.uCallbackMessage = WM_TRAY;
        n.hIcon = icon();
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
pub fn menu(hwnd: HWND, can_copy: bool, can_update: bool) -> Option<Choice> {
    unsafe {
        let m = CreatePopupMenu();
        for line in controller::summary() {
            AppendMenuW(m, MF_STRING | MF_GRAYED, 0, w(&line).as_ptr());
        }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, 5, w(&format!("What’s new in {NEWS}")).as_ptr());
        AppendMenuW(m, MF_STRING, 6, w("Take the tour").as_ptr());
        AppendMenuW(m, MF_STRING, 1, w("Settings…").as_ptr());
        AppendMenuW(m, if can_copy { MF_STRING } else { MF_GRAYED }, 2, w("Copy last text").as_ptr());
        if can_update {
            AppendMenuW(m, MF_STRING, 4, w("Check for updates…").as_ptr());
        }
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
            4 => Some(Choice::Update),
            5 => Some(Choice::News),
            6 => Some(Choice::Tour),
            _ => None,
        }
    }
}
