//! Updates of the app itself, with WinSparkle.dll next to the program. It's loaded while the app runs, so
//! a build without it (`cargo run`) simply has no updates.

use std::ffi::{CStr, c_char, c_int};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_APPLICATION_DIR, LoadLibraryExW};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

use super::win::w;

/// The feed of the latest release on GitHub.
const FEED: &CStr = c"https://github.com/Dmytrokain/tinyasr-dictate/releases/latest/download/appcast-windows.xml";
/// Checks that an update was made by us; the same key as on macOS.
const KEY: &CStr = c"hNB+q1NOg34dR0b0y3m1OR0opfaEYulG1HzzkV6Wz0I=";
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

/// Starts checking once a day; WinSparkle asks before it installs anything.
pub fn start(window: HWND) {
    WINDOW.store(window, Relaxed);
    unsafe {
        let dll = LoadLibraryExW(w("WinSparkle.dll").as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_APPLICATION_DIR);
        if dll.is_null() {
            return;
        }
        macro_rules! get {
            ($name:literal, $t:ty) => {
                match GetProcAddress(dll, concat!($name, "\0").as_ptr()) {
                    Some(f) => std::mem::transmute::<_, $t>(f),
                    None => return,
                }
            };
        }
        let set_url = get!("win_sparkle_set_appcast_url", unsafe extern "C" fn(*const c_char));
        let set_key = get!("win_sparkle_set_eddsa_public_key", unsafe extern "C" fn(*const c_char) -> c_int);
        let set_details = get!("win_sparkle_set_app_details", unsafe extern "C" fn(*const u16, *const u16, *const u16));
        let set_auto = get!("win_sparkle_set_automatic_check_for_updates", unsafe extern "C" fn(c_int));
        let set_interval = get!("win_sparkle_set_update_check_interval", unsafe extern "C" fn(c_int));
        let set_can_shutdown = get!("win_sparkle_set_can_shutdown_callback", unsafe extern "C" fn(unsafe extern "C" fn() -> c_int));
        let set_shutdown = get!("win_sparkle_set_shutdown_request_callback", unsafe extern "C" fn(unsafe extern "C" fn()));
        let init = get!("win_sparkle_init", unsafe extern "C" fn());
        let check = get!("win_sparkle_check_update_with_ui", unsafe extern "C" fn());
        let cleanup = get!("win_sparkle_cleanup", unsafe extern "C" fn());

        set_url(FEED.as_ptr());
        if set_key(KEY.as_ptr()) == 0 {
            return;
        }
        set_details(w("Dmytrokain").as_ptr(), w(super::APP).as_ptr(), w(env!("CARGO_PKG_VERSION")).as_ptr());
        set_auto(1);
        set_interval(DAY);
        set_can_shutdown(can_shutdown);
        set_shutdown(shutdown);
        init();
        _ = SPARKLE.set(Sparkle { check, cleanup });
    }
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
