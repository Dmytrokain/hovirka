//! Updates of the app itself, with WinSparkle.dll next to the program. It's loaded while the app runs, so
//! a build without it (`cargo run`) simply has no updates.

use std::ffi::{CStr, c_char, c_int};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

use super::win::w;

/// The feed of the latest release on GitHub.
const FEED: &CStr = c"https://github.com/Dmytrokain/hovirka/releases/latest/download/appcast-windows.xml";
/// Checks that an update was made by us; the same key as on macOS.
const KEY: &CStr = c"q+ghG8GzZZuSWIMWqquyp2xakMcELSS2O4Mn2c5uIbQ=";
const DAY: c_int = 24 * 60 * 60;

struct Sparkle {
    check: unsafe extern "C" fn(),
    cleanup: unsafe extern "C" fn(),
}

static SPARKLE: OnceLock<Sparkle> = OnceLock::new();
/// The app's window, which is asked to close when an update is about to be installed.
static WINDOW: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(std::ptr::null_mut());

unsafe extern "C" fn can_shutdown() -> c_int {
    1
}

unsafe extern "C" fn shutdown() {
    unsafe { PostMessageW(WINDOW.load(Relaxed), WM_CLOSE, 0, 0) };
}

/// WinSparkle's functions.
struct Library {
    set_url: unsafe extern "C" fn(*const c_char),
    set_key: unsafe extern "C" fn(*const c_char) -> c_int,
    set_details: unsafe extern "C" fn(*const u16, *const u16, *const u16),
    set_auto: unsafe extern "C" fn(c_int),
    set_interval: unsafe extern "C" fn(c_int),
    set_can_shutdown: unsafe extern "C" fn(unsafe extern "C" fn() -> c_int),
    set_shutdown: unsafe extern "C" fn(unsafe extern "C" fn()),
    init: unsafe extern "C" fn(),
    check: unsafe extern "C" fn(),
    cleanup: unsafe extern "C" fn(),
}

fn load() -> Option<Library> {
    unsafe {
        // These folders are also where the libraries that it needs are looked for, and those are in System32.
        let folders = LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
        let dll = LoadLibraryExW(w("WinSparkle.dll").as_ptr(), std::ptr::null_mut(), folders); // not translated
        if dll.is_null() {
            return None;
        }
        macro_rules! get {
            ($name:literal) => {
                std::mem::transmute(GetProcAddress(dll, concat!("win_sparkle_", $name, "\0").as_ptr())?)
            };
        }
        Some(Library {
            set_url: get!("set_appcast_url"),
            set_key: get!("set_eddsa_public_key"),
            set_details: get!("set_app_details"),
            set_auto: get!("set_automatic_check_for_updates"),
            set_interval: get!("set_update_check_interval"),
            set_can_shutdown: get!("set_can_shutdown_callback"),
            set_shutdown: get!("set_shutdown_request_callback"),
            init: get!("init"),
            check: get!("check_update_with_ui"),
            cleanup: get!("cleanup"),
        })
    }
}

/// Starts checking once a day; WinSparkle asks before it installs anything.
pub fn start(window: HWND) {
    WINDOW.store(window, Relaxed);
    let Some(l) = load() else { return };
    unsafe {
        (l.set_url)(FEED.as_ptr());
        if (l.set_key)(KEY.as_ptr()) == 0 {
            return;
        }
        (l.set_details)(w("Dmytrokain").as_ptr(), w(super::APP).as_ptr(), w(env!("CARGO_PKG_VERSION")).as_ptr()); // not translated
        (l.set_auto)(1);
        (l.set_interval)(DAY);
        (l.set_can_shutdown)(can_shutdown);
        (l.set_shutdown)(shutdown);
        (l.init)();
    }
    _ = SPARKLE.set(Sparkle { check: l.check, cleanup: l.cleanup });
}

pub fn available() -> bool {
    SPARKLE.get().is_some()
}

/// Looks for an update now, and says so if there is none.
pub fn check() {
    if let Some(s) = SPARKLE.get() {
        unsafe { (s.check)() }
    }
}

pub fn stop() {
    if let Some(s) = SPARKLE.get() {
        unsafe { (s.cleanup)() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without it the app runs, but silently has no updates.
    #[test]
    #[ignore = "needs WinSparkle.dll, which packaging/windows/build.ps1 downloads"]
    fn winsparkle_loads() {
        let next_to_us = std::env::current_exe().unwrap().with_file_name("WinSparkle.dll");
        std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/target/winsparkle-0.9.4/WinSparkle.dll"), next_to_us).unwrap();
        let l = load().expect("WinSparkle.dll and everything it needs");
        assert_eq!(unsafe { (l.set_key)(KEY.as_ptr()) }, 1);
    }
}
