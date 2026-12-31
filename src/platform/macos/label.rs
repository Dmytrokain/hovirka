//! The words on screen, in a panel above everything else.

use std::cell::OnceCell;
use std::ptr::null;
use std::sync::mpsc::channel;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_core_foundation::{CFData, CFRetained};
use objc2_core_graphics::*;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::CATransaction;

use super::on_main;
use crate::label::{Frame, Mask, Place, Screen, position};
use crate::platform::text::Text;

struct Ui {
    panel: Retained<NSPanel>,
}

thread_local!(static UI: OnceCell<Ui> = const { OnceCell::new() });

/// Makes the panel, on the main thread.
pub(super) fn start(mtm: MainThreadMarker) {
    UI.with(|u| _ = u.set(Ui::new(mtm)));
}

impl Ui {
    fn new(mtm: MainThreadMarker) -> Ui {
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(100.0, 40.0));
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm), frame, style, NSBackingStoreType::Buffered, false);
        panel.setLevel(NSStatusWindowLevel);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setIgnoresMouseEvents(true);
        panel.setHidesOnDeactivate(false);
        panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary);

        if let Some(view) = panel.contentView() {
            view.setWantsLayer(true);
        }

        Ui { panel }
    }

    /// Shows a picture with `scale` pixels per point.
    fn show(&self, mtm: MainThreadMarker, f: &Frame, scale: f64) {
        let Some(screen) = NSScreen::mainScreen(mtm) else { return };
        let area = screen.visibleFrame();
        let (w, h) = (f.w as f64 / scale, f.h as f64 / scale);
        // In pixels from the top left; macOS counts from the bottom.
        let whole = [0, 0, (area.size.width * scale) as i32, (area.size.height * scale) as i32];
        let (x, y) = position(whole, f, scale as f32);
        let at = NSPoint::new(area.origin.x + x as f64 / scale, area.origin.y + area.size.height - y as f64 / scale - h);
        let Some(layer) = self.panel.contentView().and_then(|v| v.layer()) else { return };
        let Some(image) = image(f) else { return };
        // Without this, macOS would fade from each picture to the next.
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        self.panel.setFrame_display(NSRect::new(at, NSSize::new(w, h)), false);
        layer.setContentsScale(scale);
        unsafe { layer.setContents(Some(image.as_ref())) };
        CATransaction::commit();
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
        }
    }
}

fn image(f: &Frame) -> Option<CFRetained<CGImage>> {
    let data = CFData::from_bytes(&f.pixels);
    let provider = CGDataProvider::with_cf_data(Some(&data))?;
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGBitmapInfo(CGImageAlphaInfo::PremultipliedFirst.0 | CGBitmapInfo::ByteOrder32Little.0);
    unsafe { CGImage::new(f.w, f.h, 8, 32, f.w * 4, Some(&space), info, Some(&provider), null(), false, CGColorRenderingIntent::RenderingIntentDefault) }
}

/// Puts the label on screen, by way of the main thread.
pub struct Label {
    text: Text,
    /// Pixels per point.
    scale: f64,
}

pub fn label() -> Result<Label, String> {
    Ok(Label { text: Text::new(), scale: 1.0 })
}

impl Screen for Label {
    const FPS: u32 = 60;

    fn place(&mut self) -> Place {
        let (tx, rx) = channel();
        on_main(move |mtm| _ = tx.send(NSScreen::mainScreen(mtm).map(|s| (s.backingScaleFactor(), s.visibleFrame().size.width))));
        let (scale, width) = rx.recv().ok().flatten().unwrap_or((1.0, 1000.0));
        self.scale = scale;
        Place { scale: scale as f32, width: (width * scale) as f32, glass: true }
    }

    fn tray(&mut self) -> (Place, bool) {
        (self.place(), true)
    }

    fn width(&mut self, text: &str, scale: f32) -> f32 {
        self.text.width(text, scale)
    }

    fn line(&mut self, text: &str, scale: f32) -> Mask {
        self.text.line(text, scale)
    }

    fn show(&mut self, f: &Frame) {
        let f = Frame { pixels: f.pixels.clone(), ..*f };
        let scale = self.scale;
        // Waits, so that pictures can't pile up when the main thread is busy.
        let (tx, rx) = channel();
        on_main(move |mtm| {
            UI.with(|u| _ = u.get().map(|u| u.show(mtm, &f, scale)));
            _ = tx.send(());
        });
        _ = rx.recv();
    }

    fn hide(&mut self) {
        on_main(|_| UI.with(|u| _ = u.get().map(|u| u.panel.orderOut(None))));
    }
}
