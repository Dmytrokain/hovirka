//! The words put in order by the user's AI service, only when they ask, and the choice between these and what was said.

use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Ui};

use super::saved::sure;
use super::summary::{chip, goes_to};
use super::{TalkWindow, trouble};
use crate::clock;
use crate::cloud::Target;
use crate::settings_window::{link, open_tab, quiet, segments};
use crate::talk::store::{Change, Talk, when};
use crate::talk::tidy::{self, Tidy};
use crate::text::sentence;
use crate::tr::{fill, tr};

enum Said {
    /// Which part is being made, and of how many.
    Part(usize, usize),
    Done(Result<Tidy, String>),
}

pub(super) struct Tidying {
    sender: Sender<(String, Said)>,
    said: Receiver<(String, Said)>,
    /// The conversation being tidied up, and how far that is.
    making: Option<(String, usize, usize)>,
    failed: Option<(String, String)>,
}

impl Default for Tidying {
    fn default() -> Tidying {
        let (sender, said) = channel();
        Tidying { sender, said, making: None, failed: None }
    }
}

impl TalkWindow {
    /// Writes a tidied text into the conversation it was asked for, whichever is on screen.
    pub(super) fn take_tidied(&mut self) {
        while let Ok((id, said)) = self.tidying.said.try_recv() {
            let done = match said {
                Said::Part(n, all) => {
                    self.tidying.making = Some((id, n, all));
                    continue;
                }
                Said::Done(done) => done,
            };
            self.tidying.making = None;
            if let Err(e) = done.and_then(|t| self.store.add(&id, &Change::Tidied(t))) {
                self.tidying.failed = Some((id, e));
            }
        }
    }

    fn tidy_up(&mut self, ctx: &egui::Context, talk: &Talk, to: Target) {
        self.commit();
        self.redoing = false;
        self.tidying.failed = None;
        self.tidying.making = Some((talk.id.clone(), 1, 1));
        self.original = false;
        if !self.real {
            return;
        }
        let (tx, ctx) = (self.tidying.sender.clone(), ctx.clone());
        let id = talk.id.clone();
        // With what was just typed.
        let talk = self.store.read(&id).unwrap_or_else(|| talk.clone());
        let store = self.store.clone();
        std::thread::spawn(move || {
            let tell = |said| {
                _ = tx.send((id.clone(), said));
                ctx.request_repaint();
            };
            let done = tidy::make(&to, &talk, &clock::stamp(), |n, all| {
                tell(Said::Part(n, all));
                store.has(&id)
            });
            tell(Said::Done(done));
        });
    }

    /// The choice between both texts, or the button that makes the tidied one.
    pub(super) fn tidy_row(&mut self, ui: &mut Ui, talk: &Talk) {
        let to = Target::of(&self.s);
        let able = self.can_ask(ui.ctx(), &to);
        let making = self.tidying.making.as_ref().filter(|m| m.0 == talk.id).map(|m| (m.1, m.2));
        let why = if able { goes_to(&to) } else { tr("This needs Claude, GPT or a server of your own, chosen in the AI settings.").into() };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if talk.tidy.is_some() {
                if let Some(i) = segments(ui, &[tr("Tidied up"), tr("Original")], usize::from(self.original)) {
                    self.commit();
                    (self.original, self.copied) = (i == 1, None);
                }
            }
            if let Some((n, all)) = making {
                ui.spinner();
                quiet(ui, &fill("Tidying up, part {n} of {all}…", &[("n", &n.to_string()), ("all", &all.to_string())]));
                return;
            }
            let free = self.tidying.making.is_none() && !talk.lines.is_empty();
            let name = if talk.tidy.is_some() { tr("Make it again") } else { tr("Tidy up the text") };
            if ui.add_enabled(able && free, egui::Button::new(name)).on_hover_text(&why).on_disabled_hover_text(&why).clicked() {
                if talk.mended {
                    self.redoing = true;
                } else {
                    self.tidy_up(ui.ctx(), talk, to.clone());
                }
            }
            if talk.tidy.is_none() {
                chip(ui, tr("AI"));
            }
        });
        if self.redoing && making.is_none() {
            match sure(ui, tr("Make it again? Your corrections in this text will be lost."), tr("Yes, make it")) {
                Some(true) => self.tidy_up(ui.ctx(), talk, to),
                Some(false) => self.redoing = false,
                None => {}
            }
        }
        if talk.tidy.is_none() {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if able {
                    quiet(ui, tr("AI joins broken sentences and mends the punctuation. What was written down stays too."));
                }
                quiet(ui, &why);
            });
        }
        if !able && link(ui, tr("Open the AI settings")).clicked() && self.real {
            self.problem = open_tab("ai").err();
        }
        if let Some(t) = talk.tidy.as_ref().filter(|_| !self.original) {
            quiet(ui, &fill("Tidied up by AI: {who}, {when}", &[("who", &t.by), ("when", &when(&t.made))]));
        }
        let failed = self.tidying.failed.as_ref().filter(|f| f.0 == talk.id).map(|f| f.1.clone());
        trouble(ui, &sentence(&failed.unwrap_or_default()));
    }
}
