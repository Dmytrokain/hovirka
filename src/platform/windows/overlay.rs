//! Puts the label on screen. It is always on top, lets clicks through, and never takes focus from the program
//! you're dictating into.

use std::ptr::{null, null_mut};
use std::sync::mpsc::channel;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use super::win::w;
use crate::platform::text::Text;
use crate::label::{Frame, Mask, Place, Screen, position};

const EX_STYLE: u32 = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;

pub struct Overlay {
    hwnd: HWND,
    dc: HDC,
    /// The usable part of the screen being worked on, and its pixels per unit.
    area: RECT,
    scale: f32,
    visible: bool,
    text: Text,
}

impl Overlay {
    pub fn new() -> Result<Overlay, String> {
        // The window has a thread of its own that answers the system's messages while this one sleeps.
        let (tx, rx) = channel();
        std::thread::spawn(move || unsafe {
            let inst = GetModuleHandleW(null());
            let class = w("hovirka-label");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(DefWindowProcW);
            wc.hInstance = inst;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(EX_STYLE, class.as_ptr(), null(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), inst, null());
            _ = tx.send(hwnd as usize);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&msg);
            }
        });
        let hwnd = rx.recv().unwrap_or(0) as HWND;
        if hwnd.is_null() {
            return Err("could not create the window".into());
        }
        Ok(Overlay { hwnd, dc: unsafe { CreateCompatibleDC(null_mut()) }, area: unsafe { std::mem::zeroed() }, scale: 1.0, visible: false, text: Text::new() })
    }

    /// Uses this screen from now on. True if the taskbar is at its top.
    fn use_screen(&mut self, mon: HMONITOR) -> bool {
        unsafe {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(mon, &mut mi);
            self.area = mi.rcWork;
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            self.scale = dpi as f32 / 96.0;
            mi.rcWork.top > mi.rcMonitor.top
        }
    }

    fn found(&self) -> Place {
        Place { scale: self.scale, width: (self.area.right - self.area.left) as f32, glass: true }
    }

    /// Calls `f` with a new picture selected, and its pixels.
    fn with_bitmap(&self, w: usize, h: usize, f: impl FnOnce(&mut [u8])) {
        unsafe {
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (w as i32, -(h as i32));
            (info.bmiHeader.biPlanes, info.bmiHeader.biBitCount) = (1, 32);
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(self.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() {
                return;
            }
            let old = SelectObject(self.dc, bitmap);
            f(std::slice::from_raw_parts_mut(bits.cast(), w * h * 4));
            SelectObject(self.dc, old);
            DeleteObject(bitmap);
        }
    }
}

impl Screen for Overlay {
    const FPS: u32 = 60;

    fn place(&mut self) -> Place {
        self.use_screen(unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) });
        self.found()
    }

    fn tray(&mut self) -> (Place, bool) {
        // The main screen always has this point.
        let top = self.use_screen(unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) });
        (self.found(), top)
    }

    fn width(&mut self, text: &str, scale: f32) -> f32 {
        self.text.width(text, scale)
    }

    fn line(&mut self, text: &str, scale: f32) -> Mask {
        self.text.line(text, scale)
    }

    fn show(&mut self, f: &Frame) {
        let a = &self.area;
        let (x, y) = position([a.left, a.top, a.right - a.left, a.bottom - a.top], f, self.scale);
        let at = POINT { x, y };
        self.with_bitmap(f.w, f.h, |pixels| {
            pixels.copy_from_slice(&f.pixels);
            let size = SIZE { cx: f.w as i32, cy: f.h as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            unsafe {
                GdiFlush();
                UpdateLayeredWindow(self.hwnd, null_mut(), &at, &size, self.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
            }
        });
        if !self.visible {
            self.visible = true;
            unsafe { SetWindowPos(self.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
        }
    }

    fn hide(&mut self) {
        self.visible = false;
        unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }
}
