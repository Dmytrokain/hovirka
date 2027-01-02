//! Windows: a low-level keyboard hook, `SendInput`, and plain Win32 windows.

mod apps;
mod crash;
mod overlay;
mod record;
mod tray;
mod typing;
pub mod update;
mod win;

pub use apps::open_apps;
pub use crash::{calls, system};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::Input::*;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::{APP, NEWS_TITLE, SETTINGS_TITLE, TALKS_TITLE, TOUR_TITLE};
use crate::controller;
use crate::tr::{self, tr};
use tray::Choice;
pub use tray::{show_recording, show_state, still};
pub use typing::{backspace, mask_alt as hotkey_pressed, type_text};
use win::w;
pub use record::record;

const CLASS: &str = "hovirka";

const WM_TRAY: u32 = WM_APP + 1;
const WM_SETTINGS: u32 = WM_APP + 5;
/// From the panel: open the setup, or pause (wparam 1) or resume (0) dictation.
const WM_SETUP: u32 = WM_APP + 6;
const WM_PAUSE: u32 = WM_APP + 7;
const WM_UPDATE: u32 = WM_APP + 8;
/// The icon's state changed.
const WM_STATE: u32 = WM_APP + 9;

/// Regular and bold, for the settings window.
pub const UI_FONTS: (&str, &str) = (r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\seguisb.ttf");

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

pub fn run(first_run: bool) -> Result<(), String> {
    unsafe {
        CreateMutexW(null(), 0, w("Local\\hovirka").as_ptr()); // not translated
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // Started again: show the settings of the one that's running.
            let hwnd = running();
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(hwnd, WM_SETTINGS, 0, 0);
            return Ok(());
        }
        let inst = GetModuleHandleW(null());
        let class = w(CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = inst;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), w(APP).as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
        if hwnd.is_null() {
            return Err(tr("Could not create the window.").into());
        }
        TASKBAR_CREATED.store(RegisterWindowMessageW(w("TaskbarCreated").as_ptr()), Relaxed); // not translated

        controller::start(first_run);
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), inst, 0);
        if hook.is_null() {
            return Err(tr("Could not listen for the hotkeys.").into());
        }
        watch_mouse(hwnd);
        tray::add(hwnd);
        update::start(hwnd);
        controller::show_news(first_run);
        if first_run {
            controller::open_setup();
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(hook);
        tray::remove(hwnd);
        // Only now, as it may wait for a conversation's last lines, and the hook mustn't wait.
        controller::quit_talk();
        update::stop();
    }
    Ok(())
}

/// Layouts with AltGr send a fake Left Ctrl with this scan code along with Right Alt.
const ALTGR_FAKE_CTRL: (u32, u32) = (0xA2, 0x21D);

/// Sees every key press. Only the hotkeys matter; nothing is stored. Must return fast.
unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(lp as *const KBDLLHOOKSTRUCT);
            if k.dwExtraInfo != typing::MAGIC && (k.vkCode, k.scanCode) != ALTGR_FAKE_CTRL {
                let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN;
                if controller::key_event(k.vkCode, down) {
                    return 1;
                }
            }
        }
        CallNextHookEx(null_mut(), code, wp, lp)
    }
}

/// Asks for the mouse's buttons as `WM_INPUT`, wherever the focus is. A mouse hook would slow the mouse down.
fn watch_mouse(hwnd: HWND) {
    // The mouse, among the generic desktop devices.
    let mouse = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd };
    unsafe { RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32) };
}

/// Whether this input is a button going down; movement and the wheel don't count.
fn is_click(input: HRAWINPUT) -> bool {
    const DOWN: u32 = RI_MOUSE_BUTTON_1_DOWN | RI_MOUSE_BUTTON_2_DOWN | RI_MOUSE_BUTTON_3_DOWN | RI_MOUSE_BUTTON_4_DOWN | RI_MOUSE_BUTTON_5_DOWN;
    unsafe {
        let mut raw: RAWINPUT = std::mem::zeroed();
        let mut size = size_of::<RAWINPUT>() as u32;
        let n = GetRawInputData(input, RID_INPUT, (&mut raw as *mut RAWINPUT).cast(), &mut size, size_of::<RAWINPUTHEADER>() as u32);
        n != u32::MAX && raw.header.dwType == RIM_TYPEMOUSE && raw.data.mouse.Anonymous.Anonymous.usButtonFlags as u32 & DOWN != 0
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_INPUT => {
                if is_click(lp as HRAWINPUT) {
                    controller::clicked();
                }
                return DefWindowProcW(hwnd, msg, wp, lp); // it frees the input
            }
            WM_SETTINGS => controller::open_settings(),
            WM_SETUP => controller::open_setup(),
            WM_UPDATE => update::check(),
            WM_PAUSE => {
                controller::set_paused(wp != 0);
                tray::pause(hwnd, wp != 0);
            }
            WM_TRAY if lp as u32 == WM_LBUTTONUP => controller::toggle_panel(),
            // The taskbar's color, or whether animations are on.
            WM_SETTINGCHANGE | WM_STATE => tray::refresh(hwnd),
            WM_TIMER if wp == tray::TIMER => tray::refresh(hwnd),
            WM_TRAY if lp as u32 == WM_RBUTTONUP => {
                let last = controller::last_text();
                match tray::menu(hwnd, !last.is_empty(), update::available()) {
                    Some(Choice::Settings) => controller::open_settings(),
                    Some(Choice::Update) => update::check(),
                    Some(Choice::Copy) => typing::copy(hwnd, &last),
                    Some(Choice::Talks) => controller::open_talks(),
                    Some(Choice::FinishTalk) => controller::finish_talk(),
                    Some(Choice::Quit) => _ = DestroyWindow(hwnd),
                    None => {}
                }
            }
            // The system shuts down or the user signs out: the process ends as this returns.
            WM_ENDSESSION if wp != 0 => controller::quit_talk(),
            WM_DESTROY => {
                for hwnd in [SETTINGS_TITLE, TOUR_TITLE, NEWS_TITLE, TALKS_TITLE].map(window) {
                    if !hwnd.is_null() {
                        PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    }
                }
                PostQuitMessage(0)
            }
            _ => {
                if msg != 0 && msg == TASKBAR_CREATED.load(Relaxed) {
                    tray::add(hwnd); // Explorer restarted
                }
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
        }
        0
    }
}

/// The program with this process id: its file's name, without the folder and ".exe".
pub fn app_of(pid: u32) -> Option<String> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        let path = PathBuf::from(String::from_utf16_lossy(&path[..len as usize]));
        path.file_stem().map(|s| s.to_string_lossy().into_owned())
    }
}

pub fn active_app() -> Option<String> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    app_of(pid)
}

pub fn focus() -> Option<u64> {
    let hwnd = unsafe { GetForegroundWindow() };
    (!hwnd.is_null()).then_some(hwnd as u64)
}

fn running() -> HWND {
    unsafe { FindWindowW(w(CLASS).as_ptr(), null()) }
}

/// By the title in any language: the window may have been opened in another one than the app speaks now.
fn window(title: &str) -> HWND {
    let translated = tr::entries().filter(|e| e.0 == title).map(|e| e.1);
    let titles = std::iter::once(title.to_string()).chain(translated);
    titles.map(|t| unsafe { FindWindowW(null(), w(&t).as_ptr()) }).find(|h| !h.is_null()).unwrap_or(null_mut())
}

/// Asks the window's program to close, and waits until it's gone.
fn close(hwnd: HWND) {
    unsafe {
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

/// The hook sees every key anyway.
pub fn hotkeys_changed() {}

pub fn quit_running() {
    // Any of them would keep the program's file in use, which an update replaces.
    for title in [SETTINGS_TITLE, TOUR_TITLE, NEWS_TITLE, TALKS_TITLE] {
        close(window(title));
    }
    close(running());
}

/// Passes on what the panel asks; the running app's window gets it.
pub fn tell_running(t: super::Tell) {
    use super::Tell;
    let (msg, wp) = match t {
        Tell::Settings => (WM_SETTINGS, 0),
        Tell::Setup => (WM_SETUP, 0),
        Tell::Pause => (WM_PAUSE, 1),
        Tell::Resume => (WM_PAUSE, 0),
        Tell::Update => (WM_UPDATE, 0),
    };
    unsafe {
        let hwnd = running();
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        // So that the window it opens may come to the front.
        AllowSetForegroundWindow(pid);
        PostMessageW(hwnd, msg, wp, 0);
    }
}

pub fn show_settings_window() {
    show_window(SETTINGS_TITLE);
}

/// Brings the window with this title to the front. False if there is none.
pub fn show_window(title: &str) -> bool {
    unsafe {
        let hwnd = window(title);
        if hwnd.is_null() {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
    true
}

pub fn is_down(code: u32) -> Option<bool> {
    Some(unsafe { GetAsyncKeyState(code as i32) } < 0)
}

pub fn label() -> Result<overlay::Overlay, String> {
    overlay::Overlay::new()
}

pub fn message(text: &str) {
    unsafe { MessageBoxW(null_mut(), w(text).as_ptr(), w(APP).as_ptr(), MB_OK | MB_ICONINFORMATION) };
}

/// Opens a web page. Explorer would take some of its signs for its own.
pub fn open_page(url: &str) -> Result<(), String> {
    let done = unsafe { ShellExecuteW(null_mut(), w("open").as_ptr(), w(url).as_ptr(), null(), null(), SW_SHOWNORMAL) } as usize;
    if done > 32 { Ok(()) } else { Err(format!("ShellExecute {done}")) } // not translated
}

fn folder(var: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(APP)
}

pub fn settings_dir() -> PathBuf {
    folder("APPDATA") // not translated
}

pub fn data_dir() -> PathBuf {
    folder("LOCALAPPDATA") // not translated
}

pub fn locale() -> Option<String> {
    let mut b = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), b.len() as i32) };
    (n > 1).then(|| String::from_utf16_lossy(&b[..n as usize - 1]))
}

/// The language of Windows itself. `locale` says how it writes dates, which may be another one.
pub fn ui_language() -> Option<String> {
    const UKRAINIAN: u16 = 0x22;
    let primary = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    Some(if primary == UKRAINIAN { "uk" } else { "en" }.into())
}

pub fn curl() -> Command {
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())); // not translated
    let mut c = Command::new(system.join("System32").join("curl.exe")); // not translated
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run"; // not translated

pub fn autostart() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, w(RUN_KEY).as_ptr(), w(APP).as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 }
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let r = unsafe {
        if on {
            let v = w(&format!("\"{}\"", std::env::current_exe().unwrap_or_default().display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, w(RUN_KEY).as_ptr(), w(APP).as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, w(RUN_KEY).as_ptr(), w(APP).as_ptr())
        }
    };
    if r == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(r as i32).to_string()) }
}
