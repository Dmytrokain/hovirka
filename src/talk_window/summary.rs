//! The summary of a conversation: made by the user's AI service only when they ask, and always marked as made by AI.

use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Align, CornerRadius, FontId, Label, Layout, RichText, ScrollArea, Sense, Ui};

use super::parts::{orange, side};
use super::saved::{ring, sure};
use super::{Tab, TalkWindow, footed, trouble};
use crate::api_key;
use crate::clock;
use crate::cloud::{Service, Target};
use crate::settings_window::{accent_button, accent_text, bold, colors, mark, open_tab, quiet, spark};
use crate::talk::store::{Change, Talk, when};
use crate::talk::sum::{self, Point, Summary};
use crate::talk::{Who, time};
use crate::text::sentence;
use crate::tr::{fill, tr};

type Made = (String, Result<Summary, String>);

/// The summaries asked for, and what is known of the service.
pub(super) struct Summaries {
    sender: Sender<Made>,
    made: Receiver<Made>,
    /// The conversation whose summary is being made.
    making: Option<String>,
    /// The one whose summary couldn't be made, and why.
    failed: Option<(String, String)>,
    /// Whether this service has a key: None while it's asked, which may take long.
    key: Option<(Target, Option<bool>, Receiver<bool>)>,
    focused: bool,
}

impl Default for Summaries {
    fn default() -> Summaries {
        let (sender, made) = channel();
        Summaries { sender, made, making: None, failed: None, key: None, focused: true }
    }
}

impl TalkWindow {
    /// Writes a summary into the conversation it was asked for, whichever is on screen.
    pub(super) fn take_summaries(&mut self) {
        while let Ok((id, made)) = self.summaries.made.try_recv() {
            self.summaries.making = None;
            match made {
                // A conversation deleted meanwhile stays deleted, and nobody sees this then.
                Ok(s) => {
                    if let Err(e) = self.store.add(&id, &Change::Summary(s)) {
                        self.summaries.failed = Some((id, e));
                    }
                }
                Err(e) => self.summaries.failed = Some((id, e)),
            }
        }
        if let Some((_, known, answer)) = &mut self.summaries.key {
            *known = answer.try_recv().ok().or(*known);
        }
    }

    /// Whether there is a service to send the text to. The key is looked up on the side, once, and again as the window
    /// comes back to the front, where it may have been added meanwhile.
    pub(super) fn can_ask(&mut self, ctx: &egui::Context, to: &Target) -> bool {
        if to.url().is_err() {
            return false;
        }
        // The user's own server may need none, and a test's window asks the system nothing.
        if to.service == Service::Server || !self.real {
            return true;
        }
        let focused = ctx.input(|i| i.focused);
        let back = focused && !std::mem::replace(&mut self.summaries.focused, focused);
        if back || self.summaries.key.as_ref().is_none_or(|k| k.0 != *to) {
            let (tx, rx) = channel();
            let (of, ctx) = (to.clone(), ctx.clone());
            std::thread::spawn(move || {
                _ = tx.send(api_key::read(&of).is_some_and(|k| !k.is_empty()));
                ctx.request_repaint();
            });
            // What was known of the same service holds until the answer comes.
            let known = self.summaries.key.as_ref().filter(|k| k.0 == *to).and_then(|k| k.1);
            self.summaries.key = Some((to.clone(), known, rx));
        }
        self.summaries.key.as_ref().and_then(|k| k.1) != Some(false)
    }

    fn make(&mut self, ctx: &egui::Context, talk: &Talk, to: Target) {
        self.redoing = false;
        self.summaries.failed = None;
        self.summaries.making = Some(talk.id.clone());
        if !self.real {
            return;
        }
        let (tx, ctx, talk) = (self.summaries.sender.clone(), ctx.clone(), talk.clone());
        std::thread::spawn(move || {
            let made = sum::make(&to, &talk, &clock::stamp());
            _ = tx.send((talk.id, made));
            ctx.request_repaint();
        });
    }

    pub(super) fn summary(&mut self, ui: &mut Ui, talk: &Rc<Talk>) {
        let to = Target::of(&self.s);
        let able = self.can_ask(ui.ctx(), &to);
        let failed = self.summaries.failed.as_ref().filter(|f| f.0 == talk.id).map(|f| sentence(&f.1));
        let making = self.summaries.making.as_deref() == Some(talk.id.as_str());
        match &talk.summary {
            Some(s) => {
                // Above it all, as the button is at the very end of what may be long.
                if self.redoing {
                    match sure(ui, tr("Make it again? Your ticks will be lost."), tr("Yes, make it")) {
                        Some(true) => self.make(ui.ctx(), talk, to.clone()),
                        Some(false) => self.redoing = false,
                        None => {}
                    }
                }
                footed(ui, tr("A time leads to those words in the conversation. The note “Made by AI” stays in the copied text too."), |ui| {
                    ScrollArea::vertical().id_salt(("summary", &talk.id)).auto_shrink(false).show(ui, |ui| {
                        self.read_summary(ui, talk, s);
                        trouble(ui, failed.as_deref().unwrap_or_default());
                        ui.add_space(6.0);
                        if making {
                            waiting(ui);
                        } else if able {
                            let again = ui.add_enabled(self.summaries.making.is_none() && !talk.lines.is_empty(), egui::Button::new(tr("Make it again")));
                            if again.on_hover_text(goes_to(&to)).clicked() {
                                if talk.done.is_empty() {
                                    self.make(ui.ctx(), talk, to.clone());
                                } else {
                                    self.redoing = true;
                                }
                            }
                        }
                    });
                });
            }
            None => self.offer(ui, talk, able.then_some(to), making, failed),
        }
    }

    /// Asks whether to make one, or says what is needed first.
    fn offer(&mut self, ui: &mut Ui, talk: &Talk, to: Option<Target>, making: bool, failed: Option<String>) {
        ScrollArea::vertical().id_salt("offer").auto_shrink(false).show(ui, |ui| {
            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                ui.set_max_width(ui.available_width().min(460.0));
                ui.add_space(60.0);
                let c = colors(ui);
                let said = |ui: &mut Ui, text: &str| ui.add(Label::new(RichText::new(text).size(13.0).color(c.quiet)).wrap().halign(Align::Center));
                mark(ui, 24.0);
                let Some(to) = to else {
                    said(ui, tr("A summary needs Claude, GPT or a server of your own, chosen in the AI settings."));
                    if accent_button(ui, tr("Open the AI settings"), true).clicked() && self.real {
                        self.problem = open_tab("ai").err();
                    }
                    return;
                };
                ui.label(RichText::new(format!("Hovirka + {}", tr(to.service.who()))).family(bold())); // not translated
                ui.label(RichText::new(tr("Make a summary?")).size(16.0).family(bold()));
                said(ui, tr("What it was about, the key points, what was agreed, and who has to do what."));
                said(ui, &goes_to(&to));
                trouble(ui, failed.as_deref().unwrap_or_default());
                if making {
                    waiting(ui);
                } else if accent_button(ui, tr("Make a summary"), self.summaries.making.is_none() && !talk.lines.is_empty()).clicked() {
                    self.make(ui.ctx(), talk, to);
                }
            });
        });
    }

    fn read_summary(&mut self, ui: &mut Ui, talk: &Talk, s: &Summary) {
        let c = colors(ui);
        ui.spacing_mut().item_spacing.y = 6.0;
        // Else a second line of a point would be as far from the first as a button.
        ui.spacing_mut().interact_size.y = 20.0;
        ui.horizontal_wrapped(|ui| {
            chip(ui, tr("Made by AI"));
            quiet(ui, &fill("{who}, {when}. It can be wrong, so check what matters against the conversation.", &[("who", &s.by), ("when", &when(&s.made))]));
        });
        let block = |ui: &mut Ui, title: &str| {
            ui.add_space(8.0);
            ui.label(RichText::new(title).family(bold()));
        };
        block(ui, tr("In short"));
        ui.add(Label::new(&s.short).wrap());
        for (title, points) in [(tr("Key points"), &s.points), (tr("Agreed"), &s.agreed)] {
            if points.is_empty() {
                continue;
            }
            block(ui, title);
            for p in points {
                ui.horizontal_top(|ui| {
                    quiet(ui, "•");
                    ui.horizontal_wrapped(|ui| {
                        ui.label(&p.text);
                        self.leads(ui, p);
                    });
                });
            }
        }
        if !s.todo.is_empty() {
            block(ui, tr("To do"));
            for (i, task) in s.todo.iter().enumerate() {
                let was = talk.done.contains(&i);
                let mut done = was;
                ui.horizontal_wrapped(|ui| {
                    let tick = ui.scope(|ui| {
                        // An empty one is seen by its edge.
                        ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1.5, c.quiet);
                        ui.add(egui::Checkbox::without_text(&mut done))
                    });
                    let tick = tick.inner;
                    tick.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, done, &task.what.text));
                    let color = [Who::Me, Who::Others].into_iter().find(|&w| talk.name(w) == task.who).map_or(c.text, |w| side(ui, w));
                    if !task.who.is_empty() {
                        ui.label(RichText::new(&task.who).color(color).family(bold()));
                    }
                    let text = RichText::new(&task.what.text);
                    let text = if was { text.strikethrough().color(c.quiet) } else { text };
                    if ui.add(Label::new(text).sense(Sense::click())).clicked() {
                        done = !done;
                    }
                    self.leads(ui, &task.what);
                });
                if done != was {
                    self.add(&talk.id, &Change::Done(i, done));
                }
            }
        }
    }

    /// The time of a point, which leads to the words said then.
    fn leads(&mut self, ui: &mut Ui, p: &Point) {
        let Some(at) = p.at else { return };
        // A label, as a button wouldn't stand on the line of the words before it.
        let words = Label::new(RichText::new(time(at)).color(accent_text(ui))).sense(Sense::click());
        let r = ui.add(words).on_hover_cursor(egui::CursorIcon::PointingHand);
        ring(ui, &r);
        if r.on_hover_text(tr("Conversation")).clicked() {
            (self.tab, self.jump) = (Tab::Text, Some(at));
        }
    }
}

/// The mark of what AI makes.
pub(super) fn chip(ui: &mut Ui, text: &str) {
    let ink = orange(ui);
    let words = ui.painter().layout_no_wrap(text.into(), FontId::new(12.0, bold()), ink);
    let (chip, r) = ui.allocate_exact_size(egui::vec2(words.size().x + 27.0, 18.0), Sense::hover());
    ui.painter().rect_filled(chip, CornerRadius::same(9), ink.gamma_multiply(0.18));
    spark(ui.painter(), egui::pos2(chip.left() + 12.0, chip.center().y), ink);
    ui.painter().galley(egui::pos2(chip.left() + 20.0, chip.center().y - words.size().y / 2.0), words, ink);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

/// What leaves the computer for a summary or for tidying up, and where to.
pub(super) fn goes_to(to: &Target) -> String {
    match to.service {
        Service::Server if to.unencrypted() => tr("For this the text of the conversation goes to your own server, not encrypted: others in the same network could read it. No sound is sent.").into(),
        Service::Server => tr("For this the text of the conversation goes to your own server. No sound is sent.").into(),
        _ => fill("For this the text of the conversation goes to {who}, with your key. No sound is sent.", &[("who", tr(to.service.who()))]),
    }
}

fn waiting(ui: &mut Ui) {
    ui.spinner();
    quiet(ui, tr("Making the summary, which may take some minutes…"));
}
