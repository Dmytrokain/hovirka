//! The words put in order by the user's AI service, only when they ask, and the choice between these and what was said.

use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Ui};

use super::summary::goes_to;
use super::{TalkWindow, trouble};
use crate::clock;
use crate::cloud::Target;
use crate::settings_window::quiet;
use crate::talk::store::{Change, Talk, when};
use crate::talk::tidy::{self, Tidy};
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
        std::thread::spawn(move || {
            let tell = |said| {
                _ = tx.send((id.clone(), said));
                ctx.request_repaint();
            };
            let done = tidy::make(&to, &talk, &clock::stamp(), |n, all| tell(Said::Part(n, all)));
            tell(Said::Done(done));
        });
    }

    /// The choice between both texts, or the button that makes the tidied one.
    pub(super) fn tidy_row(&mut self, ui: &mut Ui, talk: &Talk) {
        let to = Target::of(&self.s);
        let able = self.can_ask(ui.ctx(), &to);
        let making = self.tidying.making.as_ref().filter(|m| m.0 == talk.id).map(|m| (m.1, m.2));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if talk.tidy.is_some() {
                for (name, original) in [(tr("Tidied up"), false), (tr("Original"), true)] {
                    if ui.selectable_label(self.original == original, name).clicked() && self.original != original {
                        self.commit();
                        self.original = original;
                    }
                }
            }
            if let Some((n, all)) = making {
                ui.spinner();
                quiet(ui, &fill("Tidying up, part {n} of {all}…", &[("n", &n.to_string()), ("all", &all.to_string())]));
                return;
            }
            let free = self.tidying.making.is_none() && !talk.lines.is_empty();
            let name = if talk.tidy.is_some() { tr("Make it again") } else { tr("Tidy up the text") };
            let why = if able { goes_to(to.service) } else { tr("This needs Claude, GPT or a server of your own, chosen in the AI settings.").into() };
            if ui.add_enabled(able && free, egui::Button::new(name)).on_hover_text(&why).on_disabled_hover_text(&why).clicked() {
                self.tidy_up(ui.ctx(), talk, to.clone());
            }
            if talk.tidy.is_none() {
                quiet(ui, if able { &why } else { tr("This needs Claude, GPT or a server of your own, chosen in the AI settings.") });
            }
        });
        if let Some(t) = talk.tidy.as_ref().filter(|_| !self.original) {
            quiet(ui, &fill("Tidied up by AI: {who}, {when}", &[("who", &t.by), ("when", &when(&t.made))]));
        }
        let failed = self.tidying.failed.as_ref().filter(|f| f.0 == talk.id).map(|f| f.1.clone());
        trouble(ui, &failed.unwrap_or_default());
    }
}
