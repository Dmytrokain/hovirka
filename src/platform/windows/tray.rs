//! The icon in the system tray and its menu.

use std::ptr::{null, null_mut};

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::Relaxed};
use std::time::Instant;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::win::w;
use crate::platform::APP;
use super::{WM_STATE, WM_TRAY};
use crate::{controller, settings};
use crate::icon::{self, State};
use crate::tr::tr;

pub enum Choice {
    Settings,
    Talks,
    FinishTalk,
    Update,
    Copy,
    Quit,
}

static PAUSED: AtomicBool = AtomicBool::new(false);
/// Whether a conversation's microphone is open.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// What is going on, and since when.
static STATE: Mutex<(State, Option<Instant>)> = Mutex::new((State::Idle, None));
/// The window of the icon; null in a process without one.
static WINDOW: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
/// Whether the timer that moves the icon runs.
static MOVING: AtomicBool = AtomicBool::new(false);
/// The id of that timer, and how long between two pictures, in milliseconds.
pub const TIMER: usize = 1;
const EVERY: u32 = 100;

/// Whether the taskbar is light, which Windows 10 and 11 let the user choose.
fn light_taskbar() -> bool {
    let mut v: u32 = 0;
    let mut size = 4u32;
    let key = w(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"); // not translated
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), w("SystemUsesLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), (&mut v as *mut u32).cast(), &mut size) }; // not translated
    r == 0 && v != 0
}

/// May be called from any thread, often and again: it only hands the state to the window's thread.
pub fn show_state(state: State) {
    let mut now = STATE.lock().unwrap();
    if now.0 == state {
        return;
    }
    *now = (state, Some(Instant::now()));
    drop(now);
    redraw();
}

/// May be called from any thread too.
pub fn show_recording(on: bool) {
    RECORDING.store(on, Relaxed);
    redraw();
}

fn redraw() {
    let hwnd = WINDOW.load(Relaxed);
    if !hwnd.is_null() {
        unsafe { PostMessageW(hwnd, WM_STATE, 0, 0) };
    }
}

/// Whether Windows' animations are on, which the user may switch off.
fn animations() -> bool {
    let mut on = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut on as *mut i32).cast(), 0) };
    on != 0
}

/// Whether nothing should move.
pub fn still() -> bool {
    !animations()
}

/// Starts or stops the timer as the state asks, and draws the picture of this moment at the size of the tray, for the
/// taskbar's color. The icon is the caller's to destroy.
fn icon(hwnd: HWND) -> HICON {
    let (mut state, since) = *STATE.lock().unwrap();
    if PAUSED.load(Relaxed) {
        state = State::Paused;
    }
    let moving = state.moves() && settings::get().moving && animations();
    // Only on a change: setting a running timer again would put off its next tick.
    if MOVING.swap(moving, Relaxed) != moving {
        unsafe {
            if moving {
                SetTimer(hwnd, TIMER, EVERY, None);
            } else {
                KillTimer(hwnd, TIMER);
            }
        }
    }
    let time = since.filter(|_| moving).map_or(0.0, |t| t.elapsed().as_secs_f32());
    let ink = if light_taskbar() { [0x1A; 3] } else { [255; 3] };
    unsafe {
        // Windows' icons are square.
        let size = GetSystemMetrics(SM_CXSMICON).max(1);
        let mut pixels = icon::draw(size as usize, state, time, ink);
        if RECORDING.load(Relaxed) {
            icon::dot(&mut pixels, size as usize);
        }
        pixels.chunks_exact_mut(4).for_each(|p| p.swap(0, 2)); // blue first
        // The alpha says what shows, so the mask of one bit a pixel, in rows of whole words, is empty.
        let mask = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
        CreateIcon(GetModuleHandleW(null()), size, size, 1, 32, mask.as_ptr(), pixels.as_ptr())
    }
}

/// Puts the current picture on the icon, or adds the icon with it.
fn notify(hwnd: HWND, message: u32, mut n: NOTIFYICONDATAW) {
    n.uFlags |= NIF_ICON | NIF_TIP;
    n.hIcon = icon(hwnd);
    let tip = if RECORDING.load(Relaxed) { tr("Hovirka is recording a conversation") } else { APP };
    // One short of the field, which stays ended by a zero.
    let last = n.szTip.len() - 1;
    n.szTip.fill(0);
    for (d, s) in n.szTip[..last].iter_mut().zip(w(tip)) {
        *d = s;
    }
    unsafe {
        Shell_NotifyIconW(message, &n);
        // The taskbar keeps a copy of its own.
        DestroyIcon(n.hIcon);
    }
}

/// Another picture: the state or the taskbar's color changed, or it's time for the next one.
pub fn refresh(hwnd: HWND) {
    notify(hwnd, NIM_MODIFY, data(hwnd));
}

/// Dictation was paused or resumed.
pub fn pause(hwnd: HWND, paused: bool) {
    PAUSED.store(paused, Relaxed);
    let mut now = STATE.lock().unwrap();
    if !paused && now.0 == State::Paused {
        *now = (State::Idle, None);
    }
    drop(now);
    refresh(hwnd);
}

pub fn add(hwnd: HWND) {
    WINDOW.store(hwnd, Relaxed);
    let mut n = data(hwnd);
    n.uFlags = NIF_MESSAGE;
    n.uCallbackMessage = WM_TRAY;
    notify(hwnd, NIM_ADD, n);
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
        AppendMenuW(m, MF_STRING, 1, w(tr("Settings…")).as_ptr());
        AppendMenuW(m, if can_copy { MF_STRING } else { MF_GRAYED }, 2, w(tr("Copy last text")).as_ptr());
        AppendMenuW(m, MF_STRING, 5, w(tr("Conversations…")).as_ptr());
        if controller::recording_talk() {
            AppendMenuW(m, MF_STRING, 6, w(tr("Finish recording the conversation")).as_ptr());
        }
        if can_update {
            AppendMenuW(m, MF_STRING, 4, w(tr("Check for updates…")).as_ptr());
        }
        AppendMenuW(m, MF_STRING, 3, w(tr("Quit")).as_ptr());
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
            5 => Some(Choice::Talks),
            6 => Some(Choice::FinishTalk),
            _ => None,
        }
    }
}
