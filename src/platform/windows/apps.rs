//! The programs the user has open, to choose one for a rule.

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GWL_EXSTYLE, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW};
use windows_sys::core::BOOL;

/// Their names as `active_app` gives them, each once, in alphabetical order, without this one. Empty if the system
/// can't tell. May take a while: not for a window's frame.
#[allow(dead_code)]
pub fn open_apps() -> Vec<String> {
    let mut pids: Vec<u32> = Vec::new();
    unsafe { EnumWindows(Some(of_window), &mut pids as *mut Vec<u32> as LPARAM) };
    pids.sort();
    pids.dedup();
    let mut apps: Vec<String> = pids.into_iter().filter_map(super::app_of).filter(|a| wanted(a)).collect();
    apps.sort_by_key(|a| a.to_lowercase());
    apps.dedup_by_key(|a| a.to_lowercase());
    apps
}

/// Notes the process of an ordinary window: one the user can see, with a title.
unsafe extern "system" fn of_window(hwnd: HWND, pids: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(hwnd) != 0 && GetWindowTextLengthW(hwnd) > 0 && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != GetCurrentProcessId() {
                (*(pids as *mut Vec<u32>)).push(pid);
            }
        }
    }
    1
}

/// Not Hovirka, and not the system's own hosts of windows, which nobody would call a program.
fn wanted(app: &str) -> bool {
    let app = app.to_lowercase();
    !app.trim().is_empty() && !app.starts_with("hovirka") && app != "applicationframehost" && app != "textinputhost" // not translated
}
