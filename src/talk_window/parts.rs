//! What the conversations' window and the panel's card both show.

use eframe::egui::{Color32, Sense, Ui, vec2};

use crate::settings_window::{accent, accent_text, colors};
use crate::talk::Who;

pub(crate) const RED: Color32 = Color32::from_rgb(0xFF, 0x5C, 0x5C);
const BARS: usize = 14;

/// The color of a side's name.
pub(crate) fn side(ui: &Ui, who: Who) -> Color32 {
    match who {
        Who::Me => accent_text(ui),
        // Beside a warm color of the theme's the usual orange would look the same.
        Who::Others if accent(ui).r() > accent(ui).b() => {
            if ui.visuals().dark_mode { Color32::from_rgb(0x8C, 0xC8, 0xFF) } else { Color32::from_rgb(0x1F, 0x5F, 0xA8) }
        }
        Who::Others => orange(ui),
    }
}

/// For what AI makes, and for warnings.
pub(crate) fn orange(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(0xFF, 0xB0, 0x66) } else { Color32::from_rgb(0xB2, 0x50, 0x00) }
}

/// How loud a side is, 0 to 1, as a row of small bars.
pub(crate) fn bars(ui: &mut Ui, level: f32) {
    let c = colors(ui);
    let (r, _) = ui.allocate_exact_size(vec2(BARS as f32 * 8.0 - 3.0, 14.0), Sense::hover());
    for i in 0..BARS {
        let bar = eframe::egui::Rect::from_min_size(r.min + vec2(i as f32 * 8.0, 0.0), vec2(5.0, 14.0));
        let on = level * BARS as f32 > i as f32 + 0.5;
        ui.painter().rect_filled(bar, 2.0, if on { c.good } else { c.line });
    }
}

/// The red dot: it's recording.
pub(crate) fn recording(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(r.center(), 5.0, RED);
}
