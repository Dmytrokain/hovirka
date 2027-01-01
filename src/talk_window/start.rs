//! The screen of a new conversation: its language, how loud both sides are, the reminder to tell the others, and the
//! button that asks the app to record.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, ComboBox, Layout, RichText, ScrollArea, Ui};

use super::hear::Hear;
use super::parts::bars;
use super::icons;
use super::{TalkWindow, heading, trouble};
use crate::langs;
use crate::settings;
use crate::settings_window::{accent_button, bold, card, colors, compact, dot, line, note_below, quiet, row};
use crate::talk::Who;
use crate::talk::wire::Order;
use crate::tr::{self, fill, tr};

/// This long after asking without a recording, there is something to say.
const PATIENCE: Duration = Duration::from_secs(3);

pub(super) struct Start {
    /// When the app was asked; None while the microphone of the bars is still closing.
    asked: Option<Instant>,
    /// What the app said was wrong before, so that a new problem is told apart.
    problem: String,
}

impl TalkWindow {
    /// Asks the app once our own streams are closed: it opens the same devices.
    pub(super) fn send_start(&mut self) {
        self.closing.retain(|h| !h.closed());
        if self.start.as_ref().is_some_and(|s| s.asked.is_none()) && self.hear.is_none() && self.closing.is_empty() {
            let sent = self.ask(Order::Start);
            match &mut self.start {
                Some(s) if sent => s.asked = Some(Instant::now()),
                _ => self.start = None,
            }
        }
    }

    /// What there is to say about the asking, and whether it's still going on.
    fn starting(&self) -> Option<(bool, String)> {
        let start = self.start.as_ref()?;
        let waiting = Some((true, tr("Opening the microphone…").to_string()));
        let Some(asked) = start.asked else { return waiting };
        let problem = &self.now.problem;
        if !problem.is_empty() && (*problem != start.problem || asked.elapsed() >= PATIENCE) {
            return Some((false, problem.clone()));
        }
        // The app removes the order as it takes it. Opening the devices may then take longer.
        if asked.elapsed() >= PATIENCE && self.store.folder.join("ask").exists() {
            return Some((false, tr("Hovirka isn’t running. Start it and try again.").to_string()));
        }
        waiting
    }

    /// Opens the microphone and the computer's sound only while their bars are seen in the window in use.
    pub(super) fn meters(&mut self, ctx: &egui::Context, seen: bool) {
        let waiting = self.starting().is_some_and(|s| s.0);
        let want = self.real && seen && !waiting && !self.now.recording && ctx.input(|i| i.focused);
        if !want || self.hear.as_ref().is_some_and(|h| h.mic != self.s.mic) {
            self.close_meters();
        }
        if want && self.hear.is_none() && self.closing.is_empty() {
            self.hear = Some(Hear::open(self.s.mic.clone(), ctx.clone()));
        }
    }

    pub(super) fn close_meters(&mut self) {
        if let Some(h) = self.hear.take() {
            h.stop();
            self.closing.push(h);
        }
    }

    pub(super) fn new_talk(&mut self, ui: &mut Ui) {
        heading(ui, tr("New conversation"));
        ScrollArea::vertical().id_salt("new").auto_shrink(false).show(ui, |ui| {
            let c = colors(ui);
            ui.label(RichText::new(tr("Hovirka will listen to you and to the computer’s sound, and write down who said what. It works with any program for calls, without the internet.")).color(c.quiet));
            card(ui, |ui| {
                self.language(ui);
                line(ui);
                self.side_row(ui, Who::Me, tr("Me: microphone"));
                line(ui);
                self.side_row(ui, Who::Others, tr("Others: computer sound"));
            });
            if self.s.talk_remind {
                card(ui, |ui| {
                    row(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width(ui.available_width() - 200.0);
                            ui.add_space(6.0);
                            ui.label(RichText::new(tr("Tell the others that you record")).family(bold()));
                            ui.add_space(3.0);
                            quiet(ui, tr("In many countries the law asks for it. And it’s more polite."));
                            ui.add_space(6.0);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button(tr("Copy a message")).clicked() {
                                ui.ctx().copy_text(tr("I’m writing this conversation down as text with Hovirka. No sound is kept. Is that all right with you?").into());
                            }
                        });
                    });
                });
            }
            let state = self.starting();
            let waiting = state.as_ref().is_some_and(|s| s.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                if accent_button(ui, tr("Start recording"), !waiting).clicked() {
                    self.start = Some(Start { asked: None, problem: self.now.problem.clone() });
                }
                match &state {
                    Some((true, text)) => _ = quiet(ui, text),
                    Some((false, text)) => trouble(ui, text),
                    None => _ = quiet(ui, tr("You can dictate with your key during a conversation, as always.")),
                }
            });
            if let Some(e) = &self.problem {
                trouble(ui, e);
            }
        });
    }

    /// The choice of the conversation's language among the user's own.
    fn language(&mut self, ui: &mut Ui) {
        let mut codes: Vec<&str> = Vec::new();
        for b in &self.s.binds {
            if !codes.contains(&b.lang.as_str()) {
                codes.push(&b.lang);
            }
        }
        let name = |code: &str| tr(langs::name(code).unwrap_or("?")).to_string();
        let auto = tr("Detect automatically");
        let mut chosen = self.s.talk_lang.clone();
        row(ui, |ui| {
            ui.label(tr("Conversation language"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let shown = chosen.as_deref().map_or_else(|| auto.to_string(), name);
                ComboBox::from_id_salt("talk language").width(220.0).selected_text(shown).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut chosen, None, auto);
                    for code in &codes {
                        ui.selectable_value(&mut chosen, Some(code.to_string()), name(code));
                    }
                });
            });
        });
        if chosen.is_none() {
            let mut all: Vec<String> = codes.iter().map(|c| name(c)).collect();
            // Ukrainian writes the names of languages small.
            if tr::now() == tr::Ui::Ukrainian {
                all.iter_mut().for_each(|n| *n = n.to_lowercase());
            }
            note_below(ui, &fill("Among your languages: {languages}. They can be mixed.", &[("languages", &all.join(", "))]));
        }
        if chosen != self.s.talk_lang {
            self.choose_language(chosen);
        }
    }

    fn choose_language(&mut self, lang: Option<String>) {
        if self.real {
            // What the panel or the settings saved meanwhile stays.
            self.settings_at = None;
            self.reread();
        }
        self.s.talk_lang = lang;
        if self.real {
            self.problem = settings::set(self.s.clone()).err().map(|e| fill("Can't save the settings: {error}", &[("error", &e)]));
        }
    }

    /// One side with its bars, and whether anything was heard on it.
    fn side_row(&mut self, ui: &mut Ui, who: Who, name: &str) {
        let side = usize::from(who == Who::Others);
        let c = colors(ui);
        let (level, heard) = self.hear.as_mut().map_or((0.0, false), |h| h.level(side));
        row(ui, |ui| {
            icons::of(ui, who);
            ui.label(name);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (text, color) = if heard { (tr("Heard"), c.good) } else { (tr("Quiet so far"), c.quiet) };
                ui.label(RichText::new(text).size(12.5).color(c.quiet));
                if heard {
                    dot(ui, color);
                }
                bars(ui, level);
            });
        });
        if let Some(e) = self.hear.as_ref().and_then(|h| h.problem(side)) {
            note_below(ui, &if side == 0 { fill("Microphone: {error}", &[("error", &e)]) } else { e });
        }
    }
}
