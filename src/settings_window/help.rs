//! The Help tab: where to learn what the app does, how to reach us, and the version.

use eframe::egui::{Align, Layout, Ui};

use super::*;

const HELP_URL: &str = "https://t.me/jstginger";

impl Window {
    pub(super) fn help_tab(&mut self, ui: &mut Ui) {
        section(ui, "Help");
        card(ui, |ui| {
            for (title, button, window) in [("What Hovirka can do", "Take the tour", "--tour"), ("What’s new in 1.1", "Show", "--news")] {
                row(ui, |ui| {
                    ui.label(title);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(button).clicked() && self.real {
                            self.problem = open(window).err();
                        }
                    });
                });
                line(ui);
            }
            row(ui, |ui| {
                ui.label("Write to us");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Open Telegram").clicked() && self.real {
                        self.problem = browse(HELP_URL).err();
                    }
                });
            });
            note_below(ui, "A question, an idea or a problem: @jstginger on Telegram. It opens in your browser, and nothing is sent by itself.");
        });
        ui.add_space(10.0);
        ui.vertical_centered(|ui| quiet(ui, "Changes are saved right away. Your voice never leaves this computer."));
        ui.vertical_centered(|ui| quiet(ui, concat!("Hovirka ", env!("CARGO_PKG_VERSION"))));
    }
}
