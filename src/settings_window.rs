//! The settings window. The dialog itself is in `res/app.rc`. Every change applies and is saved at once.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::keys::{HOTKEYS, LANGS};
use crate::settings::{self, Settings};
use crate::win::{message, w};
use crate::{app, audio};

const DIALOG: usize = 100;
const KEY: i32 = 101; // and one more for each further language
const MIC: i32 = 103;
const LIVE: i32 = 104;
const AUTOSTART: i32 = 105;

thread_local! {
    static WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    /// The microphone ids in the order listed, after the Windows default.
    static MICS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn open() {
    unsafe {
        if WINDOW.get().is_null() {
            WINDOW.set(CreateDialogParamW(GetModuleHandleW(null()), DIALOG as _, null_mut(), Some(proc), 0));
        }
        ShowWindow(WINDOW.get(), SW_SHOWNORMAL);
        SetForegroundWindow(WINDOW.get());
    }
}

/// Handles Tab, Esc and the like. True if the message was for this window.
pub fn handles(msg: &MSG) -> bool {
    !WINDOW.get().is_null() && unsafe { IsDialogMessageW(WINDOW.get(), msg) } != 0
}

fn combo(dlg: HWND, id: i32, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    unsafe { SendDlgItemMessageW(dlg, id, msg, wp, lp) }
}

fn add_item(dlg: HWND, id: i32, text: &str) {
    combo(dlg, id, CB_ADDSTRING, 0, w(text).as_ptr() as LPARAM);
}

fn show_binds(dlg: HWND, s: &Settings) {
    for (i, bind) in s.binds.iter().enumerate() {
        combo(dlg, KEY + i as i32, CB_SETCURSEL, bind.map_or(0, |k| k + 1), 0);
    }
}

fn fill(dlg: HWND) {
    let s = settings::get();
    for i in 0..LANGS.len() as i32 {
        add_item(dlg, KEY + i, "Off");
        for h in &HOTKEYS {
            add_item(dlg, KEY + i, h.name);
        }
    }
    show_binds(dlg, &s);

    let mut mics = audio::microphones();
    if let Some(id) = &s.mic {
        if !mics.iter().any(|(m, _)| m == id) {
            mics.push((id.clone(), "Chosen microphone (not connected)".into()));
        }
    }
    add_item(dlg, MIC, "Windows default");
    for (_, name) in &mics {
        add_item(dlg, MIC, name);
    }
    let sel = s.mic.and_then(|id| mics.iter().position(|(m, _)| *m == id)).map_or(0, |i| i + 1);
    combo(dlg, MIC, CB_SETCURSEL, sel, 0);
    MICS.set(mics.into_iter().map(|(id, _)| id).collect());

    unsafe {
        CheckDlgButton(dlg, LIVE, if s.live { BST_CHECKED } else { BST_UNCHECKED });
        CheckDlgButton(dlg, AUTOSTART, if settings::autostart() { BST_CHECKED } else { BST_UNCHECKED });
    }
}

fn changed(dlg: HWND, id: i32) {
    let checked = |id| unsafe { IsDlgButtonChecked(dlg, id) } == BST_CHECKED;
    if id == AUTOSTART {
        if !settings::set_autostart(checked(id)) {
            message("Could not change the startup setting.");
        }
        return;
    }
    let mut s = settings::get();
    let sel = (combo(dlg, id, CB_GETCURSEL, 0, 0).max(0) as usize).checked_sub(1); // None: the first item
    match id {
        MIC => s.mic = sel.and_then(|i| MICS.with_borrow(|m| m.get(i).cloned())),
        LIVE => s.live = checked(id),
        _ => {
            // One key can't mean two languages: the other one loses it.
            if sel.is_some() {
                s.binds.iter_mut().filter(|b| **b == sel).for_each(|b| *b = None);
            }
            s.binds[(id - KEY) as usize] = sel;
            show_binds(dlg, &s);
            app::rebind(s.binds);
        }
    }
    if let Err(e) = settings::set(s) {
        message(&format!("Could not save the settings: {e}"));
    }
}

unsafe extern "system" fn proc(dlg: HWND, msg: u32, wp: WPARAM, _lp: LPARAM) -> isize {
    unsafe {
        match msg {
            WM_INITDIALOG => {
                let icon = LoadIconW(GetModuleHandleW(null()), 1 as _);
                SendMessageW(dlg, WM_SETICON, ICON_BIG as WPARAM, icon as LPARAM);
                SendMessageW(dlg, WM_SETICON, ICON_SMALL as WPARAM, icon as LPARAM);
                fill(dlg);
                1
            }
            WM_COMMAND => {
                let (id, code) = ((wp & 0xFFFF) as i32, (wp >> 16) as u32);
                match id {
                    IDCANCEL => _ = DestroyWindow(dlg),
                    KEY..=MIC if code == CBN_SELCHANGE => changed(dlg, id),
                    LIVE | AUTOSTART if code == BN_CLICKED => changed(dlg, id),
                    _ => return 0,
                }
                1
            }
            WM_DESTROY => {
                WINDOW.set(null_mut());
                0
            }
            _ => 0,
        }
    }
}
