//! The Dictation tab: how dictating goes, the microphone, what the system must allow, and the downloads to delete.

use eframe::egui::{Align, ComboBox, Layout, RichText, Ui};

use super::*;
use crate::langs::Model;
use crate::models;
use crate::platform::{self, Access};
use crate::tr::{fill, tr};

impl Window {
    pub(super) fn dictation_tab(&mut self, ui: &mut Ui) {
        section(ui, tr("Dictation"));
        card(ui, |ui| {
            option_row(ui, &mut self.s.hands_free, tr("Hands-free"), tr("Tap a language's key twice quickly, then speak without holding it. Press it once more to finish."));
            line(ui);
            option_row(ui, &mut self.s.commands, tr("Spoken commands"), tr("Say \"new line\" or \"new paragraph\" with a short pause around it, or only \"undo that\". Ukrainian, English, Russian, Polish, German, Spanish and French."));
            line(ui);
            option_row(ui, &mut self.s.fillers, tr("Leave out \"um\""), tr("Sounds of hesitation aren't typed: \"Um, yes\" becomes \"Yes\"."));
        });

        section(ui, tr("Options"));
        card(ui, |ui| {
            self.microphone(ui);
            line(ui);
            switch_row(ui, &mut self.s.live, tr("Show live words while speaking"));
            line(ui);
            let mut on = self.autostart;
            if switch_row(ui, &mut on, tr("Start when you sign in")) && self.real {
                match platform::set_autostart(on) {
                    Ok(()) => self.autostart = on,
                    Err(e) => self.problem = Some(fill("Can't change the startup setting: {error}", &[("error", &e.to_string())])),
                }
            }
            line(ui);
            switch_row(ui, &mut self.s.greet, tr("Show that it’s on when it starts"));
        });

        if !self.permissions.is_empty() {
            section(ui, tr("Permissions"));
            self.permission_rows(ui);
        }

        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        let unused = models::unused(&used);
        if !unused.is_empty() {
            section(ui, tr("Storage"));
            card(ui, |ui| {
                row(ui, |ui| {
                    ui.label(tr("Languages you no longer use"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let many = if unused.len() == 1 { "Delete {count} download" } else { "Delete {count} downloads" };
                        if ui.button(fill(many, &[("count", &unused.len().to_string())])).clicked() && self.real {
                            for m in unused {
                                if let Err(e) = models::delete(m) {
                                    self.problem = Some(fill("Can't delete a model: {error}", &[("error", &e.to_string())]));
                                }
                            }
                        }
                    });
                });
            });
        }
    }

    fn microphone(&mut self, ui: &mut Ui) {
        let default = tr("System default");
        let name = match &self.s.mic {
            None => default,
            Some(id) => self.mics.iter().find(|m| m.0 == *id).map_or_else(|| tr("Chosen microphone (not connected)"), |m| &m.1),
        };
        row(ui, |ui| {
            ui.label(tr("Microphone"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("microphone").width(280.0).truncate().selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.mic, None, default);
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
                        ui.label(tr(p.name));
                        quiet(ui, tr(p.why));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if p.access == Access::Granted {
                            ui.label(RichText::new(tr("Allowed")).size(12.5).color(c.quiet));
                            dot(ui, c.good);
                        } else if accent_button(ui, tr(if p.access == Access::NotAsked { "Allow" } else { "Open settings" }), true).clicked() && self.real {
                            platform::ask_permission(p.need);
                        }
                    });
                });
            }
        });
    }
}
