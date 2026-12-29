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
use crate::pill::{Frame, Mask, Place, Screen};

const EX_STYLE: u32 = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;

pub struct Overlay {
    hwnd: HWND,
    dc: HDC,
    /// The usable part of the screen being worked on, and its pixels per unit.
    area: RECT,
    scale: f32,
    visible: bool,
}

impl Overlay {
    pub fn new() -> Result<Overlay, String> {
        // The window has a thread of its own that answers the system's messages while this one sleeps.
        let (tx, rx) = channel();
        std::thread::spawn(move || unsafe {
            let inst = GetModuleHandleW(null());
            let class = w("tinyasr-dictate-label");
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
        Ok(Overlay { hwnd, dc: unsafe { CreateCompatibleDC(null_mut()) }, area: unsafe { std::mem::zeroed() }, scale: 1.0, visible: false })
    }

    /// Calls `f` with the font selected.
    fn with_font<R>(&self, scale: f32, f: impl FnOnce(HDC) -> R) -> R {
        unsafe {
            let font = CreateFontW(-(18.5 * scale) as i32, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, ANTIALIASED_QUALITY as u32, 0, w("Segoe UI").as_ptr());
            let old = SelectObject(self.dc, font);
            let r = f(self.dc);
            SelectObject(self.dc, old);
            DeleteObject(font);
            r
        }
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

/// The text's size when wrapped to `width`.
fn measure(dc: HDC, text: &str, width: f32) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: width as i32, bottom: 0 };
    unsafe { DrawTextW(dc, w(text).as_ptr(), -1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL) };
    (r.right, r.bottom)
}

impl Screen for Overlay {
    const FPS: u32 = 60;

    fn place(&mut self) -> Place {
        unsafe {
            let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(mon, &mut mi);
            self.area = mi.rcWork;
            let (mut dpi, mut same) = (96, 96);
            GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
            self.scale = dpi as f32 / 96.0;
        }
        Place { scale: self.scale, width: (self.area.right - self.area.left) as f32, glass: true }
    }

    fn lines(&mut self, text: &str, width: f32, scale: f32) -> usize {
        self.with_font(scale, |dc| (measure(dc, text, width).1 / measure(dc, "X", width).1.max(1)) as usize)
    }

    fn text(&mut self, text: &str, width: f32, scale: f32) -> Mask {
        self.with_font(scale, |dc| {
            let (tw, th) = measure(dc, text, width);
            let mut mask = Mask { w: tw.max(1) as usize, h: th.max(1) as usize, alpha: Vec::new() };
            self.with_bitmap(mask.w, mask.h, |pixels| {
                pixels.fill(0);
                unsafe {
                    SetBkMode(dc, TRANSPARENT as i32);
                    SetTextColor(dc, 0x00FF_FFFF);
                    let mut r = RECT { left: 0, top: 0, right: tw, bottom: th };
                    DrawTextW(dc, w(text).as_ptr(), -1, &mut r, DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
                    GdiFlush();
                }
                mask.alpha = pixels.chunks_exact(4).map(|p| p[1]).collect();
            });
            mask.alpha.resize(mask.w * mask.h, 0);
            mask
        })
    }

    fn show(&mut self, f: &Frame) {
        let a = &self.area;
        let at = POINT { x: (a.left + a.right - f.w as i32) / 2, y: a.bottom - (44.0 * self.scale) as i32 - (f.h - f.margin) as i32 - f.lift };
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
