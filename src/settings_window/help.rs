//! The Help tab: everything the app can do, where to learn it, how to reach us, and the version.

use eframe::egui::{Align, Layout, Ui};

use super::*;
use crate::tr::tr;

const HELP_URL: &str = "https://t.me/jstginger";

impl Window {
    pub(super) fn help_tab(&mut self, ui: &mut Ui) {
        section(ui, tr("What Hovirka can do"));
        let elsewhere = self.guide(ui);
        caption(ui, if elsewhere { tr("It’s in the tray panel, under the last text.") } else { tr("Click one to go to its settings.") });
        section(ui, tr("Help"));
        card(ui, |ui| {
            for (title, button, window) in [("See it played, step by step", "Take the tour", "--tour"), ("What’s new in 1.2", "Show", "--news")] {
                row(ui, |ui| {
                    ui.label(tr(title));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr(button)).clicked() && self.real {
                            self.problem = open(window).err();
                        }
                    });
                });
                line(ui);
            }
            row(ui, |ui| {
                ui.label(tr("Write to us: @jstginger on Telegram"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Open Telegram")).clicked() && self.real {
                        self.problem = browse(HELP_URL).err();
                    }
                });
            });
        });
        ui.add_space(10.0);
        ui.vertical_centered(|ui| quiet(ui, tr("Changes are saved right away. Your voice never leaves this computer.")));
        let version = concat!("Hovirka ", env!("CARGO_PKG_VERSION")); // not translated
        ui.vertical_centered(|ui| quiet(ui, version));
    }
}
