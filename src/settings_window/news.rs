//! What this version brought, under the stage of `tour_window`.

use eframe::egui::{self, Align, FontId, Layout, RichText, Sense, Ui, UiBuilder, vec2};

use super::*;
use crate::settings::NEWS;
use crate::tour_window::{CHANGES_URL, Show, centered};

impl Show {
    pub(crate) fn news(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        centered(ui, &format!("New in Hovirka {NEWS}"), FontId::new(22.0, bold()), c.text, 500.0);
        ui.add_space(8.0);
        centered(ui, "End a dictation with a request, and it’s rewritten or translated. Everything here is off until you want it.", FontId::proportional(14.0), c.quiet, 340.0);
        ui.add_space(20.0);
        let mut tab = None;
        card(ui, |ui| {
            let mut set_up = |ui: &mut Ui, button: &str, at: &'static str| {
                if ui.button(button).clicked() {
                    tab = Some(at);
                }
            };
            item(ui, "Rewrite with AI", "With Claude, GPT or a server of your own.", |ui| set_up(ui, "Set it up…", "ai"));
            line(ui);
            item(ui, "Hands-free", "Tap the key twice, then speak without holding it.", |ui| _ = switch(ui, &mut w.s.hands_free, "Hands-free"));
            line(ui);
            item(ui, "Spoken commands", "Say “new line”, “new paragraph” or “undo that”.", |ui| {
                self.commands_chosen |= switch(ui, &mut w.s.commands, "Spoken commands");
            });
            line(ui);
            item(ui, "Undo key", "One press takes back what was just dictated.", |ui| set_up(ui, "Choose a key…", "languages"));
            line(ui);
            item(ui, "Slang", "Ready words for IT, games, friends and more.", |ui| set_up(ui, "Choose…", "words"));
            line(ui);
            item(ui, "Snippets and app rules", "A phrase for a longer text; a style for each app.", |ui| set_up(ui, "Add some…", "words"));
            line(ui);
            item(ui, "Make it yours", "Themes, colours and keys of your own.", |ui| set_up(ui, "Choose…", "look"));
        });
        if let Some(tab) = tab {
            w.problem = open_tab(tab).err();
        }
        if let Some(p) = &w.problem {
            ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
        }
        ui.add_space((ui.available_height() - 32.0 - 18.0).max(14.0));
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.spacing_mut().item_spacing.x = 18.0;
            if link(ui, "All changes").clicked() {
                w.problem = browse(CHANGES_URL).err();
            }
            if link(ui, "Take the tour").clicked() {
                match open("--tour") {
                    Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => w.problem = Some(e),
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_button(ui, "Got it", true).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

/// A feature's row in the news: its name, what it does, and what switches or sets it up.
fn item(ui: &mut Ui, title: &str, note: &str, control: impl FnOnce(&mut Ui)) {
    let c = colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 61.0), Sense::hover());
    let mut right = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    control(&mut right);
    let room = rect.with_max_x(right.min_rect().left() - 10.0);
    let mut left = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::top_down(Align::Min)));
    left.spacing_mut().item_spacing.y = 2.0;
    left.add_space(11.0);
    left.label(RichText::new(title).family(bold()));
    left.add(egui::Label::new(RichText::new(note).size(12.5).color(c.quiet)).truncate());
}
