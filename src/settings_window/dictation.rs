//! The Dictation tab: how dictating goes, the microphone, what the system must allow, and the downloads to delete.

use eframe::egui::{Align, ComboBox, Layout, RichText, Ui};

use super::*;
use crate::langs::Model;
use crate::models;
use crate::platform::{self, Access};

impl Window {
    pub(super) fn dictation_tab(&mut self, ui: &mut Ui) {
        section(ui, "Dictation");
        card(ui, |ui| {
            option_row(ui, &mut self.s.hands_free, "Hands-free", "Tap a language's key twice quickly, then speak without holding it. Press it once more to finish.");
            line(ui);
            option_row(ui, &mut self.s.commands, "Spoken commands", "Say \"new line\" or \"new paragraph\" with a short pause around it, or only \"undo that\". Ukrainian, English, Russian, Polish, German, Spanish and French.");
            line(ui);
            option_row(ui, &mut self.s.fillers, "Leave out \"um\"", "Sounds of hesitation aren't typed: \"Um, yes\" becomes \"Yes\".");
        });

        section(ui, "Options");
        card(ui, |ui| {
            self.microphone(ui);
            line(ui);
            switch_row(ui, &mut self.s.live, "Show live words while speaking");
            line(ui);
            let mut on = self.autostart;
            if switch_row(ui, &mut on, "Start when you sign in") && self.real {
                match platform::set_autostart(on) {
                    Ok(()) => self.autostart = on,
                    Err(e) => self.problem = Some(format!("Can't change the startup setting: {e}")),
                }
            }
            line(ui);
            switch_row(ui, &mut self.s.greet, "Show that it’s on when it starts");
        });

        if !self.permissions.is_empty() {
            section(ui, "Permissions");
            self.permission_rows(ui);
        }

        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        let unused = models::unused(&used);
        if !unused.is_empty() {
            section(ui, "Storage");
            card(ui, |ui| {
                row(ui, |ui| {
                    ui.label("Languages you no longer use");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(format!("Delete {} download{}", unused.len(), if unused.len() == 1 { "" } else { "s" })).clicked() && self.real {
                            for m in unused {
                                if let Err(e) = models::delete(m) {
                                    self.problem = Some(format!("Can't delete a model: {e}"));
                                }
                            }
                        }
                    });
                });
            });
        }
    }

    fn microphone(&mut self, ui: &mut Ui) {
        const DEFAULT: &str = "System default";
        let name = match &self.s.mic {
            None => DEFAULT,
            Some(id) => self.mics.iter().find(|m| m.0 == *id).map_or("Chosen microphone (not connected)", |m| &m.1),
        };
        row(ui, |ui| {
            ui.label("Microphone");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("microphone").width(280.0).truncate().selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.mic, None, DEFAULT);
                    for (id, name) in &self.mics {
                        ui.selectable_value(&mut self.s.mic, Some(id.clone()), name);
                    }
                });
            });
        });
    }

    pub(super) fn permission_rows(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        card(ui, |ui| {
            for (i, p) in self.permissions.iter().enumerate() {
                if i > 0 {
                    line(ui);
                }
                row(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add_space(5.0);
                        ui.label(p.name);
                        quiet(ui, p.why);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if p.access == Access::Granted {
                            ui.label(RichText::new("Allowed").size(12.5).color(c.quiet));
                            dot(ui, c.good);
                        } else if accent_button(ui, if p.access == Access::NotAsked { "Allow" } else { "Open settings" }, true).clicked() && self.real {
                            platform::ask_permission(p.need);
                        }
                    });
                });
            }
        });
    }
}
