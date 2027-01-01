//! The conversation being recorded: the time, both sides' loudness, and the words as they come.

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Ui};

use super::icons;
use super::parts::{bars, recording, side};
use super::{TalkWindow, footed, trouble};
use crate::settings_window::{accent_button, bold, card, colors, dot, quiet, row};
use crate::talk::store::Talk;
use crate::talk::wire::Order;
use crate::talk::{Who, time};
use crate::tr::tr;

impl TalkWindow {
    pub(super) fn live(&mut self, ui: &mut Ui, talk: &Talk) {
        let paused = self.now.paused;
        let finishing = self.finishing || self.now.finishing;
        ui.horizontal(|ui| {
            if paused || finishing { dot(ui, colors(ui).quiet) } else { recording(ui) }
            ui.label(RichText::new(time(self.now.secs)).size(18.0).family(bold()));
            quiet(ui, tr(if finishing { "Writing down the last words…" } else if paused { "Paused" } else { "Recording" }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if finishing {
                    return;
                }
                if accent_button(ui, tr("Finish"), true).clicked() {
                    self.finishing = self.ask(Order::Finish);
                }
                if ui.button(tr(if paused { "Resume" } else { "Pause" })).clicked() {
                    self.ask(if paused { Order::Resume } else { Order::Pause });
                }
            });
        });
        let levels = self.now.levels;
        card(ui, |ui| {
            row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                let half = (ui.available_width() - 24.0) / 2.0;
                for (who, name, level) in [(Who::Me, tr("Me"), levels[0]), (Who::Others, tr("Others"), levels[1])] {
                    ui.allocate_ui_with_layout(egui::vec2(half, 34.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        icons::of(ui, who);
                        let color = side(ui, who);
                        ui.label(RichText::new(name).color(color).family(bold()));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| bars(ui, level));
                    });
                }
            });
        });
        if self.now.others_quiet {
            self.quiet_card(ui);
        }
        trouble(ui, &self.now.problem);
        if let Some(e) = &self.problem {
            trouble(ui, e);
        }
        footed(ui, tr("The text comes a few seconds after the words. You can close the window: the recording goes on."), |ui| {
            // Follows the newest words, unless the user has scrolled up to read.
            ScrollArea::vertical().id_salt(("live", &talk.id)).auto_shrink(false).stick_to_bottom(true).show(ui, |ui| self.lines(ui, talk));
        });
    }

    fn quiet_card(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        card(ui, |ui| {
            row(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() - 180.0);
                    ui.add_space(6.0);
                    // The warning's own color, as the others' name has it.
                    let warn = side(ui, Who::Others);
                    ui.label(RichText::new(tr("The others weren't heard for a minute")).color(warn).family(bold()));
                    ui.add_space(3.0);
                    ui.label(RichText::new(tr("Check that the call plays on the speakers or headphones chosen in the system.")).size(12.5).color(c.quiet));
                    ui.add_space(6.0);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Sound settings")).clicked() && self.real {
                        self.problem = sound_settings().err();
                    }
                });
            });
        });
    }
}

/// The system's own page for its sound.
fn sound_settings() -> Result<(), String> {
    let (program, arg) = if cfg!(windows) { ("explorer", "ms-settings:sound") } else { ("gnome-control-center", "sound") };
    let mut child = std::process::Command::new(program).arg(arg).spawn().map_err(|e| e.to_string())?;
    // Waited for on the side: on Linux it would otherwise stay as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}
