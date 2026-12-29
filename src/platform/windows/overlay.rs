//! The label near the bottom of the screen: what is being heard, and problems.
//!
//! It is always on top, lets clicks through, and never takes focus from the program you're dictating into.

use std::cell::RefCell;
use std::ptr::null;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::win::w;

pub const EX_STYLE: u32 = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
/// Long text shows at most this many lines: the latest ones.
const MAX_LINES: i32 = 3;

thread_local!(static LABEL: RefCell<String> = const { RefCell::new(String::new()) });

unsafe fn font(dpi: i32) -> HFONT {
    unsafe { CreateFontW(-14 * dpi / 72, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, w("Segoe UI").as_ptr()) }
}

/// The text's size when wrapped to `width`.
unsafe fn measure(dc: HDC, text: &str, width: i32) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: width, bottom: 0 };
    unsafe { DrawTextW(dc, w(text).as_ptr(), -1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX) };
    (r.right, r.bottom)
}

/// Shows the pill near the bottom of the monitor you're working on. Long text loses its beginning.
pub fn show(hwnd: HWND, text: &str) {
    unsafe {
        let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(mon, &mut mi);
        let r = mi.rcWork;
        // Move there first, so the window takes that monitor's scaling.
        SetWindowPos(hwnd, HWND_TOPMOST, (r.left + r.right) / 2, r.bottom - 100, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        let dpi = GetDpiForWindow(hwnd) as i32;
        let dc = GetDC(hwnd);
        let f = font(dpi);
        let old = SelectObject(dc, f);
        let (pad_x, pad_y) = (20 * dpi / 96, 9 * dpi / 96);
        let width = (760 * dpi / 96).min(r.right - r.left - 4 * pad_x);
        let line = measure(dc, "X", width).1;
        let mut label = text.to_string();
        let mut size = measure(dc, &label, width);
        let words: Vec<&str> = text.split_whitespace().collect();
        let mut skip = 1;
        while size.1 > line * MAX_LINES && skip + 1 < words.len() {
            skip += 1;
            label = format!("●  …{}", words[skip..].join(" "));
            size = measure(dc, &label, width);
        }
        LABEL.set(label);
        SelectObject(dc, old);
        DeleteObject(f);
        ReleaseDC(hwnd, dc);
        let (cx, cy) = (size.0 + 2 * pad_x, size.1 + 2 * pad_y);
        let round = line + 2 * pad_y;
        SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, cx + 1, cy + 1, round, round), 1);
        SetWindowPos(hwnd, HWND_TOPMOST, (r.left + r.right - cx) / 2, r.bottom - cy - 48 * dpi / 96, cx, cy, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        InvalidateRect(hwnd, null(), 1);
    }
}

pub fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(hwnd, &mut ps);
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut r);
        let bg = CreateSolidBrush(0x0028_2020);
        FillRect(dc, &r, bg);
        DeleteObject(bg);
        let dpi = GetDpiForWindow(hwnd) as i32;
        r = RECT { left: 20 * dpi / 96, top: 9 * dpi / 96, right: r.right - 20 * dpi / 96, bottom: r.bottom };
        let f = font(dpi);
        let old = SelectObject(dc, f);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00FF_FFFF);
        let t = w(&LABEL.with_borrow(String::clone)); // null-terminated: DrawTextW reads it even when empty
        DrawTextW(dc, t.as_ptr(), -1, &mut r, DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(dc, old);
        DeleteObject(f);
        EndPaint(hwnd, &ps);
    }
}
