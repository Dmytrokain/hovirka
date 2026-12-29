//! The running app: its window, the keyboard hook, and what happens when.

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::audio::{self, Cmd};
use crate::keys::{Action, Binds, Keys, LANGS};
use crate::recog::{self, Outcome};
use crate::tray::{self, Choice};
use crate::typing::{self, MAGIC};
use crate::win::{APP, w};
use crate::{overlay, settings, settings_window};

const CLASS: &str = "tinyasr-dictate";

pub const WM_TRAY: u32 = WM_APP + 1;
/// A hotkey went down (wparam: language + 1), or was released or cancelled (wparam: 0, lparam: 1 if released).
const WM_KEYS: u32 = WM_APP + 2;
const WM_DONE: u32 = WM_APP + 3;
const WM_LIVE: u32 = WM_APP + 4;
const WM_SETTINGS: u32 = WM_APP + 5;

const TIMER_SHOW: usize = 1;
const TIMER_HIDE: usize = 2;
const TIMER_HELD: usize = 3;

/// If the release of a hidden hotkey is never seen, stop after this long.
const MAX_HOLD: Duration = Duration::from_secs(300);

/// Everything the window thread owns.
struct Ui {
    hwnd: HWND,
    keys: Keys,
    audio: Sender<Cmd>,
    listening: Option<usize>,
    since: Instant,
    taskbar_created: u32,
}

thread_local!(static UI: RefCell<Option<Ui>> = const { RefCell::new(None) });
static LAST_TEXT: Mutex<String> = Mutex::new(String::new());
static LIVE: Mutex<String> = Mutex::new(String::new());
static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut u| u.as_mut().map(f)))
}

/// Use other hotkeys from now on.
pub fn rebind(binds: Binds) {
    with_ui(|u| u.keys.binds = binds);
}

fn running() -> HWND {
    unsafe { FindWindowW(w(CLASS).as_ptr(), null()) }
}

/// Closes the running app, if any, and waits until it's gone.
pub fn quit_running() {
    unsafe {
        let hwnd = running();
        if hwnd.is_null() {
            return;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
        if !process.is_null() {
            WaitForSingleObject(process, 5000);
            CloseHandle(process);
        }
    }
}

pub fn run() -> Result<(), String> {
    unsafe {
        CreateMutexW(null(), 0, w("Local\\tinyasr-dictate").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Started again: show the settings of the one that's running.
            let hwnd = running();
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(hwnd, WM_SETTINGS, 0, 0);
            return Ok(());
        }
        let first_run = !settings::load();
        let models = recog::load()?;

        let inst = GetModuleHandleW(null());
        let class = w(CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(overlay::EX_STYLE, class.as_ptr(), w(APP).as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
        if hwnd.is_null() {
            return Err("Could not create the window.".into());
        }
        SetLayeredWindowAttributes(hwnd, 0, 235, LWA_ALPHA);

        let (audio_tx, audio_rx) = channel();
        let (job_tx, job_rx) = channel();
        std::thread::spawn(move || audio::run(audio_rx, job_tx));
        let target = hwnd as usize;
        std::thread::spawn(move || recog::run(&models, job_rx, |o| recognized(target as HWND, o)));

        UI.set(Some(Ui {
            hwnd,
            keys: Keys::new(settings::get().binds),
            audio: audio_tx,
            listening: None,
            since: Instant::now(),
            taskbar_created: RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),
        }));
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), inst, 0);
        if hook.is_null() {
            return Err("Could not listen for the hotkeys.".into());
        }
        tray::add(hwnd);
        if first_run {
            _ = settings::set(settings::get()); // so that the window opens by itself only once
            settings_window::open();
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !settings_window::handles(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        UnhookWindowsHookEx(hook);
        tray::remove(hwnd);
    }
    Ok(())
}

/// Called on the recognition thread.
fn recognized(hwnd: HWND, o: Outcome) {
    let msg = if let Outcome::Live(t) = o {
        *LIVE.lock().unwrap() = t;
        WM_LIVE
    } else {
        LIVE.lock().unwrap().clear();
        match o {
            Outcome::Text(t) => {
                *LAST_TEXT.lock().unwrap() = t.clone();
                typing::type_text(&(t + " "));
            }
            Outcome::Problem(e) => *PROBLEM.lock().unwrap() = Some(e),
            Outcome::Live(_) | Outcome::Cancelled => {}
        }
        WM_DONE
    };
    unsafe { PostMessageW(hwnd, msg, 0, 0) };
}

/// Sees every key press. Only the hotkeys matter; nothing is stored. Must return fast.
unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(lp as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != MAGIC {
                let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN;
                if key_event(k.vkCode, k.scanCode, down) {
                    return 1;
                }
            }
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}

/// Returns whether to hide the event from other programs.
fn key_event(vk: u32, scan: u32, down: bool) -> bool {
    with_ui(|u| {
        let (action, hide) = u.keys.event(vk, scan, down);
        let now = Instant::now();
        let (cmd, wp, lp) = match action {
            Action::Start(lang) => {
                u.since = now;
                (Cmd::Start(lang, now), lang + 1, 0)
            }
            Action::Stop => (Cmd::Stop(now), 0, 1),
            Action::Cancel => (Cmd::Cancel, 0, 0),
            Action::None => return hide,
        };
        _ = u.audio.send(cmd);
        unsafe { PostMessageW(u.hwnd, WM_KEYS, wp, lp) };
        hide
    })
    .unwrap_or(false)
}

/// If the release was missed (screen locked, admin window in front), don't keep recording.
fn check_still_held() {
    let Some((Some(key), since)) = with_ui(|u| (u.keys.held(), u.since)) else { return };
    // Windows doesn't know the state of a hidden key.
    let released = if key.modifier { unsafe { GetAsyncKeyState(key.vk as i32) >= 0 } } else { since.elapsed() > MAX_HOLD };
    if released {
        key_event(key.vk, 0, false);
    }
}

/// While a key is held: the live text, or which language is listening until there is some.
fn show_listening(hwnd: HWND) {
    let Some(lang) = with_ui(|u| u.listening).flatten() else { return };
    let live = LIVE.lock().unwrap().clone();
    unsafe { KillTimer(hwnd, TIMER_HIDE) };
    if live.is_empty() {
        overlay::show(hwnd, &format!("●  Listening: {}", LANGS[lang].name));
    } else {
        overlay::show(hwnd, &format!("●  {live}"));
    }
}

fn open_menu(hwnd: HWND) {
    let last = LAST_TEXT.lock().unwrap().clone();
    match tray::menu(hwnd, !last.is_empty()) {
        Some(Choice::Settings) => settings_window::open(),
        Some(Choice::Copy) => typing::copy(hwnd, &last),
        Some(Choice::Quit) => _ = unsafe { DestroyWindow(hwnd) },
        None => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let visible = || IsWindowVisible(hwnd) != 0;
        match msg {
            WM_KEYS if wp > 0 => {
                typing::mask_alt();
                with_ui(|u| u.listening = Some(wp - 1));
                SetTimer(hwnd, TIMER_SHOW, 200, None); // no flash for ordinary shortcuts
                SetTimer(hwnd, TIMER_HELD, 250, None);
            }
            WM_KEYS => {
                KillTimer(hwnd, TIMER_SHOW);
                KillTimer(hwnd, TIMER_HELD);
                with_ui(|u| u.listening = None);
                if lp == 0 || !visible() {
                    ShowWindow(hwnd, SW_HIDE);
                } else if LIVE.lock().unwrap().is_empty() {
                    overlay::show(hwnd, "Transcribing…");
                } // else leave the live text up until the final text is typed
            }
            WM_LIVE => {
                if visible() {
                    show_listening(hwnd);
                }
            }
            WM_DONE => {
                let problem = PROBLEM.lock().unwrap().take();
                if let Some(p) = problem {
                    KillTimer(hwnd, TIMER_SHOW);
                    overlay::show(hwnd, &p);
                    SetTimer(hwnd, TIMER_HIDE, 2500, None);
                } else if with_ui(|u| u.listening.is_none()).unwrap_or(true) {
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
            WM_TIMER => match wp {
                TIMER_SHOW => {
                    KillTimer(hwnd, TIMER_SHOW);
                    show_listening(hwnd);
                }
                TIMER_HIDE => {
                    KillTimer(hwnd, TIMER_HIDE);
                    ShowWindow(hwnd, SW_HIDE);
                }
                TIMER_HELD => check_still_held(),
                _ => {}
            },
            WM_SETTINGS => settings_window::open(),
            WM_TRAY if lp as u32 == WM_LBUTTONUP => settings_window::open(),
            WM_TRAY if lp as u32 == WM_RBUTTONUP => open_menu(hwnd),
            WM_PAINT => overlay::paint(hwnd),
            WM_DESTROY => PostQuitMessage(0),
            _ => {
                if msg != 0 && with_ui(|u| u.taskbar_created) == Some(msg) {
                    tray::add(hwnd); // Explorer restarted
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
        }
        0
    }
}
