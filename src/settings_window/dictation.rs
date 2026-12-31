//! The Dictation section: how dictating goes, the microphone, and what the system must allow.

use eframe::egui::{Align, ComboBox, Layout, RichText, Ui};

use super::*;
use crate::platform::{self, Access};
use crate::tr::tr;

impl Window {
    pub(super) fn dictation_tab(&mut self, ui: &mut Ui) {
        section(ui, tr("Dictation"));
        card(ui, |ui| {
            self.setting_row(ui, "Hands-free");
            note_below(ui, tr("Tap a language's key twice quickly, then speak without holding it. Press it once more to finish."));
            line(ui);
            self.setting_row(ui, "Spoken commands");
            note_below(ui, tr("Say \"new line\" or \"new paragraph\" with a short pause around it, or only \"undo that\". Ukrainian, English, Russian, Polish, German, Spanish and French."));
            line(ui);
            self.setting_row(ui, "Leave out \"um\"");
            note_below(ui, tr("Sounds of hesitation aren't typed: \"Um, yes\" becomes \"Yes\"."));
        });

        section(ui, tr("Options"));
        card(ui, |ui| {
            self.setting_row(ui, "Microphone");
            line(ui);
            self.setting_row(ui, "Show live words while speaking");
            line(ui);
            self.setting_row(ui, "Start when you sign in");
        });

        section(ui, tr("Presence"));
        card(ui, |ui| {
            let rows = [
                ("Say hello when it starts", "A short card as the app starts, to show that it’s on."),
                ("Moving icon", "The icon by the clock moves while it listens and works."),
                ("Sounds of dictation", "Short and quiet: as you start, when the text is typed, and if something is wrong."),
                ("Milestones", "Now and then a card tells how much you have dictated."),
            ];
            for (i, (title, note)) in rows.into_iter().enumerate() {
                if i > 0 {
                    line(ui);
                }
                self.setting_row(ui, title);
                note_below(ui, tr(note));
            }
        });

        if !self.permissions.is_empty() {
            section(ui, tr("Permissions"));
            self.permission_rows(ui);
        }
    }

    pub(super) fn microphone_choice(&mut self, ui: &mut Ui) {
        let default = tr("System default");
        let name = match &self.s.mic {
            None => default,
            Some(id) => self.mics.iter().find(|m| m.0 == *id).map_or_else(|| tr("Chosen microphone (not connected)"), |m| &m.1),
        };
        ComboBox::from_id_salt("microphone").width(280.0).truncate().selected_text(name).show_ui(ui, |ui| {
            compact(ui);
            ui.selectable_value(&mut self.s.mic, None, default);
            for (id, name) in &self.mics {
                ui.selectable_value(&mut self.s.mic, Some(id.clone()), name);
            }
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
