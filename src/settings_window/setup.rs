//! The first run: the permissions, the languages, and a try.

use eframe::egui::{self, Align, Color32, FontId, Layout, RichText, Sense, Ui, vec2};

use super::*;
use crate::langs;
use crate::platform::Access;

impl Window {
    // ---- The setup ----

    pub(super) fn setup(&mut self, ui: &mut Ui) {
        let steps: Vec<&str> = if self.permissions.is_empty() { vec!["Languages", "Try it"] } else { vec!["Permissions", "Languages", "Try it"] };
        // Without permissions to ask for, step 0 doesn't exist.
        let first = if self.permissions.is_empty() { 1 } else { 0 };
        self.step = self.step.max(first);
        let shown = self.step - first;
        let (title, subtitle) = match self.step {
            0 => ("Two permissions, then you’re ready", "Your system asks you to allow these once. Your voice never leaves this computer."),
            1 => ("Choose your languages", "Each language has its own key. Hold it, speak, release."),
            _ => ("Try it", "The words appear at the cursor, in any app."),
        };
        let c = colors(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(8.0);
            mark(ui, 60.0);
            ui.add_space(10.0);
            ui.label(RichText::new(title).font(FontId::new(22.0, bold())));
            quiet(ui, subtitle);
            ui.add_space(6.0);
            // The steps, as pills.
            let widths: Vec<f32> = steps.iter().map(|s| 34.0 + s.len() as f32 * 7.2).collect();
            let total = widths.iter().sum::<f32>() + 8.0 * (steps.len() - 1) as f32;
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - total) / 2.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                for (i, s) in steps.iter().enumerate() {
                    let on = i == shown;
                    let (r, _) = ui.allocate_exact_size(vec2(widths[i], 24.0), Sense::hover());
                    ui.painter().rect_filled(r, 12.0, if on { accent(ui) } else { c.line });
                    let font = if on { FontId::new(12.0, bold()) } else { FontId::proportional(12.0) };
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{} · {s}", i + 1), font, if on { Color32::WHITE } else { c.text });
                }
            });
        });
        ui.add_space(12.0);
        let can_go_on = match self.step {
            0 => {
                self.permission_rows(ui);
                self.permissions.iter().all(|p| p.access == Access::Granted)
            }
            1 => {
                self.languages(ui);
                self.all_ready()
            }
            _ => {
                let first = self.s.binds.first().map(|b| (b.key.name(), langs::name(&b.lang).unwrap_or("?")));
                if let Some((key, lang)) = first {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label("Click in the box, then hold");
                        ui.label(RichText::new(key).family(bold()));
                        ui.label(format!("and say something in {lang}."));
                    });
                }
                ui.add_space(4.0);
                ui.add(egui::TextEdit::multiline(&mut self.try_text).desired_rows(4).desired_width(f32::INFINITY).hint_text("Your words appear here"));
                ui.add_space(4.0);
                if self.try_text.trim().is_empty() {
                    quiet(ui, "You can change keys and languages later in the settings.");
                } else {
                    ui.label(RichText::new("It works. Hovirka stays in the tray.").color(c.good));
                }
                true
            }
        };
        // At the bottom of the window.
        ui.add_space((ui.available_height() - 32.0).max(14.0));
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            if self.step > first && ui.button("Back").clicked() {
                self.step -= 1;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.step < 2 {
                    if accent_button(ui, "Continue", can_go_on).clicked() {
                        self.step += 1;
                    }
                } else {
                    if accent_button(ui, "See what else it can do", true).clicked() {
                        match open("--tour") {
                            Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => self.problem = Some(e),
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new("Not now").color(accent_text(ui))).frame(false)).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
        });
        if let Some(p) = &self.problem {
            ui.colored_label(c.bad, p);
        }
    }
}
