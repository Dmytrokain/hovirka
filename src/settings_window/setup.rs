//! The first run: the permissions, the languages, the microphone, and a try.

use eframe::egui::{self, Align, Color32, FontId, Layout, RichText, Sense, Stroke, Ui, pos2, vec2};

use super::*;
use crate::langs;
use crate::meter::Heard;
use crate::platform::Access;
use crate::tr::{fill, tr};

impl Window {
    // ---- The setup ----

    pub(super) fn setup(&mut self, ui: &mut Ui) {
        let mut steps = vec![tr("Permissions"), tr("Languages"), tr("Microphone"), tr("Try it")];
        if self.permissions.is_empty() {
            steps.remove(0);
        }
        // Without permissions to ask for, step 0 doesn't exist.
        let first = if self.permissions.is_empty() { 1 } else { 0 };
        self.step = self.step.max(first);
        let shown = self.step - first;
        let (title, subtitle) = match self.step {
            0 => (tr("Two permissions, then you’re ready"), tr("Your system asks you to allow these once. Your voice never leaves this computer.")),
            1 => (tr("Choose your languages"), tr("Each language has its own key. Hold it, speak, release.")),
            // What the check says is the title.
            2 => match self.mic.heard {
                Some(Heard::Well) => (tr("You’re heard well"), tr("You can go on.")),
                Some(Heard::Nothing) => (tr("You can’t be heard"), tr("Say something, or choose another microphone.")),
                _ => (tr("Check the microphone"), tr("Press “Test” and say a few words.")),
            },
            _ => (tr("Try it"), tr("The words appear at the cursor, in any app.")),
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
            let labels: Vec<String> = steps.iter().enumerate().map(|(i, s)| format!("{} · {s}", i + 1)).collect();
            // Room for the bold of the step one is at, so that the pills don't move.
            let wide = |s: &String| ui.painter().layout_no_wrap(s.clone(), FontId::new(12.0, bold()), c.text).size().x;
            let widths: Vec<f32> = labels.iter().map(|s| 24.0 + wide(s)).collect();
            let total = widths.iter().sum::<f32>() + 8.0 * (steps.len() - 1) as f32;
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - total) / 2.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                for (i, s) in labels.iter().enumerate() {
                    let on = i == shown;
                    let (r, _) = ui.allocate_exact_size(vec2(widths[i], 24.0), Sense::hover());
                    ui.painter().rect_filled(r, 12.0, if on { accent(ui) } else { c.line });
                    let font = if on { FontId::new(12.0, bold()) } else { FontId::proportional(12.0) };
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, s, font, if on { Color32::WHITE } else { c.text });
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
            2 => {
                wave(ui, self.mic.heard);
                ui.add_space(8.0);
                card(ui, |ui| {
                    self.mic_row(ui);
                    line(ui);
                    self.mic_check(ui);
                });
                true
            }
            _ => {
                let first = self.s.binds.first().map(|b| (b.key.shown(), tr(langs::name(&b.lang).unwrap_or("?"))));
                if let Some((key, lang)) = first {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // One sentence to translate, with the key in bold where its language puts it.
                        let text = fill("Click in the box, then hold {key} and say something in {lang}.", &[("lang", lang)]);
                        let (before, after) = text.split_once("{key}").unwrap_or((&text, ""));
                        ui.label(before.trim_end());
                        ui.label(RichText::new(key).family(bold()));
                        ui.label(after.trim_start());
                    });
                }
                ui.add_space(4.0);
                ui.add(egui::TextEdit::multiline(&mut self.try_text).desired_rows(4).desired_width(f32::INFINITY).hint_text(tr("Your words appear here")));
                ui.add_space(4.0);
                if self.try_text.trim().is_empty() {
                    quiet(ui, tr("You can change keys and languages later in the settings."));
                } else {
                    ui.label(RichText::new(tr("It works. Hovirka stays in the tray.")).color(c.good));
                }
                true
            }
        };
        // At the bottom of the window.
        ui.add_space((ui.available_height() - 32.0).max(14.0));
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            if self.step > first && ui.button(tr("Back")).clicked() {
                self.step -= 1;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.step < 3 {
                    let mut on = accent_button(ui, tr("Continue"), can_go_on).clicked();
                    // Nobody is held back by a microphone.
                    if self.step == 2 {
                        on |= ui.add(egui::Button::new(RichText::new(tr("Skip")).color(accent_text(ui))).frame(false)).clicked();
                    }
                    if on {
                        self.step += 1;
                        ui.ctx().request_repaint();
                    }
                } else {
                    if accent_button(ui, tr("See what else it can do"), true).clicked() {
                        match open("--tour") {
                            Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => self.problem = Some(e),
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new(tr("Not now")).color(accent_text(ui))).frame(false)).clicked() {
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

/// A picture of what the check has heard: a wave, or a flat line, which is orange once nothing was. It doesn't move, as
/// the bar below shows the voice.
fn wave(ui: &mut Ui, heard: Option<Heard>) {
    const NIGHT: Color32 = Color32::from_rgb(10, 22, 48);
    const BLUE: Color32 = Color32::from_rgb(90, 200, 250);
    const ORANGE: Color32 = Color32::from_rgb(255, 159, 10);
    let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 86.0), Sense::hover());
    ui.painter().rect_filled(all, 8.0, NIGHT);
    let (loud, color) = match heard {
        Some(Heard::Well) => (26.0, BLUE),
        Some(Heard::Nothing) => (0.0, ORANGE),
        _ => (0.0, BLUE),
    };
    let width = all.width() * 0.8;
    let points = (0..=80).map(|k| {
        let x = k as f32 / 80.0;
        let swell = (std::f32::consts::PI * x).sin().max(0.0).powf(1.6);
        pos2(all.center().x + (x - 0.5) * width, all.center().y - loud * swell * (x * 21.0).sin())
    });
    ui.painter().add(egui::Shape::line(points.collect(), Stroke::new(2.0, color)));
}
