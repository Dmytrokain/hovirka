//! What this version brought, under the stage of `tour_window`.

use eframe::egui::{self, Align, FontId, Layout, RichText, Sense, Ui, UiBuilder, vec2};

use super::*;
use crate::settings::NEWS;
use crate::tour_window::{CHANGES_URL, Show, centered};
use crate::tr::{fill, tr};

impl Show {
    pub(crate) fn news(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        centered(ui, &fill("New in Hovirka {version}", &[("version", NEWS)]), FontId::new(22.0, bold()), c.text, 500.0);
        ui.add_space(8.0);
        centered(ui, tr("Rewriting, slang and hands-free dictation. Everything here is off until you want it."), FontId::proportional(14.0), c.quiet, 360.0);
        ui.add_space(20.0);
        let (mut tab, mut all) = (None, false);
        card(ui, |ui| {
            item(ui, tr("Rewrite with AI"), tr("With Claude, GPT or a server of your own."), |ui| {
                if ui.button(tr("Set it up…")).clicked() {
                    tab = Some("ai");
                }
            });
            line(ui);
            item(ui, tr("Slang"), tr("Ready words for IT, games, friends and more."), |ui| {
                if ui.button(tr("Choose…")).clicked() {
                    tab = Some("slang");
                }
            });
            line(ui);
            item(ui, tr("Hands-free"), tr("Tap the key twice, then speak without holding it."), |ui| _ = switch(ui, &mut w.s.hands_free, tr("Hands-free")));
            line(ui);
            item(ui, tr("Spoken commands"), tr("Say “new line”, “new paragraph” or “undo that”."), |ui| {
                self.commands_chosen |= switch(ui, &mut w.s.commands, tr("Spoken commands"));
            });
            line(ui);
            item(ui, tr("And more"), tr("Undo key, snippets, app rules, themes."), |ui| all = ui.button(tr("See everything")).clicked());
        });
        if let Some(tab) = tab
            && w.real()
        {
            w.problem = open_tab(tab).err();
        }
        if let Some(p) = &w.problem {
            ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
        }
        ui.add_space((ui.available_height() - 32.0 - 18.0).max(14.0));
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.spacing_mut().item_spacing.x = 18.0;
            if link(ui, tr("All changes")).clicked() && w.real() {
                w.problem = browse(CHANGES_URL).err();
            }
            let tour = link(ui, tr("Take the tour")).clicked();
            if (tour || all) && w.real() {
                match if all { open_list() } else { open("--tour") } {
                    Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => w.problem = Some(e),
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_button(ui, tr("Got it"), true).clicked() {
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
