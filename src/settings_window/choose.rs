//! Choosing a hotkey by pressing it: the button, what is pressed meanwhile, and what there is to say about it.

use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, vec2};

use super::*;
use crate::keys::{Hotkey, Pressed, Recorder, judge};
use crate::langs;
use crate::platform;
use crate::settings::Slot;
use crate::tr::{fill, tr};

/// The platform ends a recording after 30 seconds without saying so; the button is done a moment before that.
pub(super) const CHOOSE_FOR: Duration = Duration::from_secs(29);

/// The key being chosen.
pub(super) struct Choosing {
    pub(super) slot: Slot,
    keys: Recorder,
    held: Option<String>,
    events: Receiver<(u32, bool)>,
    /// Dropped with all this, which gives the keys back.
    _recording: Option<platform::Recording>,
    pub(super) since: Instant,
    /// Where its button was drawn last; None if it wasn't, as after another tab is opened.
    pub(super) button: Option<Rect>,
    /// For what presses the keys instead of the system, where the window isn't the real one.
    #[cfg_attr(not(test), allow(dead_code))] // a test presses through it
    pub(super) spare: Option<Sender<(u32, bool)>>,
}

/// What there is to say under a key's row.
#[derive(Debug, PartialEq)]
pub(super) enum Note {
    /// Why what was pressed can't be used.
    Bad(String),
    /// It can, but someone else has it.
    Taken(Hotkey, Slot),
    /// It's chosen, and there is something to know about it.
    Tip(String),
}

/// A name for what is on a key's row.
fn row_id(what: &str, slot: Slot) -> egui::Id {
    egui::Id::unique((what, match slot { Slot::Lang(i) => i + 1, Slot::Undo => 0 }))
}

impl Window {
    /// Listens for the keys: by the platform's recording, so that the left and the right one are told apart and nothing
    /// is dictated meanwhile.
    fn choose(&mut self, slot: Slot, button: Rect, ctx: &egui::Context) {
        let (tx, events) = channel();
        let spare = (!self.real).then(|| tx.clone());
        let wake = ctx.clone();
        // Called on the hook's thread, which mustn't wait.
        let on_key = move |code, down| {
            _ = tx.send((code, down));
            wake.request_repaint();
        };
        let recording = match self.real.then(|| platform::record(on_key)).transpose() {
            Ok(r) => r,
            Err(e) => return self.problem = Some(e),
        };
        self.note = None;
        self.choosing = Some(Choosing { slot, keys: Recorder::default(), held: None, events, _recording: recording, since: Instant::now(), button: Some(button), spare });
    }

    pub(super) fn stop_choosing(&mut self) {
        self.choosing = None;
        // What was wrong with a try is of no use once it's given up.
        if matches!(self.note, Some((_, Note::Bad(_)))) {
            self.note = None;
        }
    }

    /// Takes in what was pressed, or gives up: on a click elsewhere, a window left, a button gone, or too long a wait.
    /// Before anything is drawn.
    pub(super) fn follow_keys(&mut self, ctx: &egui::Context) {
        let Some(c) = &mut self.choosing else { return };
        let (focused, press) = ctx.input(|i| (i.focused, i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()));
        let elsewhere = press.is_some_and(|p| c.button.is_none_or(|b| !b.contains(p)));
        // On Linux the keyboard's grab itself takes the focus from the window, and the platform ends it there.
        let left = !focused && !cfg!(target_os = "linux");
        let mut over = elsewhere || left || c.button.take().is_none() || c.since.elapsed() >= CHOOSE_FOR;
        let slot = c.slot;
        let mut chosen = None;
        while !over {
            match c.events.try_recv() {
                Ok((code, down)) => match c.keys.event(code, down) {
                    Pressed::Nothing => {}
                    Pressed::Holding(held) => {
                        c.held = Some(held);
                        self.note = None;
                    }
                    Pressed::Escaped => over = true,
                    Pressed::Done(held) => {
                        c.held = None;
                        match judge(&held) {
                            Err(e) => self.note = Some((slot, Note::Bad(e))),
                            Ok(choice) => (chosen, over) = (Some(choice), true),
                        }
                    }
                },
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => over = true,
            }
        }
        if !over {
            return ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.stop_choosing();
        let Some(choice) = chosen else { return };
        match self.s.user_of(choice.hotkey, slot) {
            Some(other) => self.note = Some((slot, Note::Taken(choice.hotkey, other))),
            None => {
                self.s.give(slot, choice.hotkey);
                self.note = choice.note.map(|n| (slot, Note::Tip(n)));
            }
        }
    }

    /// The button that shows a key, and listens for another when clicked.
    pub(crate) fn key_button(&mut self, ui: &mut Ui, slot: Slot) {
        let c = colors(ui);
        let choosing = self.choosing.as_ref().filter(|ch| ch.slot == slot);
        let on = choosing.is_some();
        let (text, color) = match choosing.map(|ch| &ch.held) {
            Some(Some(held)) => (held.clone(), c.text),
            Some(None) => (tr("Press a key…").into(), c.quiet),
            None => (self.s.hotkey(slot).map_or_else(|| tr("None").into(), |k| k.shown()), c.text),
        };
        let mut button = egui::Button::new(RichText::new(text).size(13.0).family(bold()).color(color)).min_size(vec2(150.0, 32.0));
        if on {
            button = button.fill(Color32::TRANSPARENT).stroke(Stroke::new(2.0, accent_text(ui)));
        }
        let r = ui.add(button);
        // For `reset_link`, which shows up also when this has the focus.
        ui.data_mut(|d| d.insert_temp(row_id("key", slot), r.id));
        if on {
            if let Some(ch) = &mut self.choosing {
                ch.button = Some(r.rect);
            }
        } else if r.clicked() {
            self.choose(slot, r.rect, ui.ctx());
        }
    }

    /// Back to the key it began with, where it has another one. For undoing that is none. It shows only while its row is
    /// pointed at or has the focus, or the key is being chosen; its place is kept, so that nothing jumps.
    pub(crate) fn reset_link(&mut self, ui: &mut Ui, slot: Slot) {
        let first = match slot {
            Slot::Lang(i) => match Hotkey::first(i) {
                Some(k) => Some(k),
                None => return,
            },
            Slot::Undo => None,
        };
        // Pale, so that the key itself is what one sees.
        let text = ui.painter().layout_no_wrap(tr("Reset").into(), FontId::proportional(12.5), colors(ui).quiet);
        let (place, _) = ui.allocate_exact_size(vec2(text.size().x + 16.0, 32.0), Sense::hover());
        if self.s.hotkey(slot) == first {
            return;
        }
        let r = ui.interact(place, row_id("reset", slot), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Reset")));
        let key: Option<egui::Id> = ui.data(|d| d.get_temp(row_id("key", slot)));
        let shown = ui.rect_contains_pointer(ui.max_rect())
            || r.has_focus()
            || key.is_some_and(|k| ui.memory(|m| m.has_focus(k)))
            || self.choosing.as_ref().is_some_and(|c| c.slot == slot);
        if shown {
            ui.painter().galley(place.center() - text.size() / 2.0, text, colors(ui).quiet);
        }
        if r.has_focus() {
            ui.painter().rect_stroke(place, 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Inside);
        }
        if r.clicked() {
            match first {
                Some(k) => self.s.give(slot, k),
                None => self.s.undo_key = None,
            }
            self.note = None;
        }
    }

    /// What there is to say about this key, under its row.
    pub(crate) fn key_note(&mut self, ui: &mut Ui, slot: Slot) {
        let c = colors(ui);
        let Some((of, note)) = &self.note else { return };
        if *of != slot {
            return;
        }
        match note {
            Note::Bad(text) | Note::Tip(text) => {
                let color = if matches!(note, Note::Bad(_)) { c.bad } else { c.quiet };
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(color)).wrap());
            }
            &Note::Taken(key, other) => {
                let who = match other {
                    Slot::Lang(i) => tr(self.s.binds.get(i).and_then(|b| langs::name(&b.lang)).unwrap_or("?")),
                    Slot::Undo => tr("The undo key"),
                };
                let text = fill("{who} uses {key} already.", &[("who", who), ("key", &key.shown())]);
                let mut swap = false;
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
                    swap = ui.button(tr("Swap them")).clicked();
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(text).size(12.5).color(c.bad)).wrap());
                    });
                });
                if swap {
                    self.s.give(slot, key);
                    self.note = None;
                }
            }
        }
        ui.add_space(10.0);
    }
}
