//! How dictating goes: the microphone, the undo key, and what the system must allow.

use eframe::egui::{Align, ComboBox, Layout, RichText, Ui};

use super::*;
use crate::keys::Hotkey;
use crate::platform::{self, Access};

impl Window {
    pub(super) fn microphone(&mut self, ui: &mut Ui) {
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

    pub(super) fn undo_box(&mut self, ui: &mut Ui) {
        const NONE: &str = "None";
        let name = self.s.undo_key.map_or(NONE.into(), |k| k.name());
        row(ui, |ui| {
            ui.label("Undo key");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("undo key").width(140.0).selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.undo_key, None, NONE);
                    for h in Hotkey::firsts() {
                        let taken = self.s.binds.iter().any(|b| b.key == h);
                        ui.add_enabled_ui(!taken, |ui| ui.selectable_value(&mut self.s.undo_key, Some(h), h.name()));
                    }
                });
            });
        });
        note_below(ui, "Press it to delete what was just dictated, if you haven't typed or clicked since. A Ctrl or Alt key acts when let go by itself.");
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
                        } else if accent_button(ui, if p.access == Access::NotAsked { "Allow" } else { "Open settings" }, true).clicked() {
                            platform::ask_permission(p.need);
                        }
                    });
                });
            }
        });
    }
}
