//! "Everything it can do": a tile for each feature, which opens the settings where it is. At the end of the tour and on
//! the Help tab.

use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, Color32, FontId, Sense, Stroke, StrokeKind, Ui, pos2, text::LayoutJob, text::TextWrapping, vec2};

use super::*;
use crate::cloud::{Service, Target};
use crate::features::{Feature, State};
use crate::tr::{fill, tr};

/// What the tiles remember between frames.
#[derive(Default)]
pub(super) struct Guide {
    /// Whether the last click was on the one that isn't in the settings, so that the note says where it is.
    elsewhere: bool,
    /// Whether each service has a key saved, once read, and the read on its way.
    keys: [Option<bool>; 3],
    reading: Option<(usize, Receiver<bool>)>,
}

/// The height of a tile, and the room between two.
const HIGH: f32 = 56.0;
const GAP: f32 = 8.0;

impl Window {
    /// The tiles, two in a row under the first. True if the note under them is to say where the last one clicked is.
    pub(crate) fn guide(&mut self, ui: &mut Ui) -> bool {
        let key = self.key_saved(ui.ctx());
        let width = (ui.available_width() - GAP) / 2.0;
        let mut clicked = None;
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (row, pair) in std::iter::once(&Feature::ALL[..1]).chain(Feature::ALL[1..].chunks(2)).enumerate() {
                if row > 0 {
                    ui.add_space(GAP);
                }
                let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::hover());
                for (i, &f) in pair.iter().enumerate() {
                    let width = if row == 0 { all.width() } else { width };
                    let rect = egui::Rect::from_min_size(pos2(all.left() + i as f32 * (width + GAP), all.top()), vec2(width, HIGH));
                    if tile(ui, rect, f, f.state(&self.s, key)) {
                        clicked = Some(f);
                    }
                }
            }
        });
        if let Some(f) = clicked {
            self.guide.elsewhere = f.section().is_none();
            match f.section() {
                // Here already.
                Some(tab) if self.mode == Mode::Settings => {
                    (self.tab, self.slang.open) = (Tab::named(tab), None);
                    ui.ctx().request_repaint();
                }
                Some(tab) if self.real => self.problem = open_tab(tab).err(),
                _ => {}
            }
        }
        self.guide.elsewhere
    }

    /// Whether the chosen service has an API key, if that is known. The store can be slow, or ask the user first, so it's
    /// read on a thread of its own, once for each service, and only by a real window.
    fn key_saved(&mut self, ctx: &egui::Context) -> Option<bool> {
        self.hear_answers();
        if let Some((of, read)) = &self.guide.reading
            && let Ok(saved) = read.try_recv()
        {
            self.guide.keys[*of] = Some(saved);
            self.guide.reading = None;
        }
        // The user's own server may ask for none.
        if self.s.service == Service::Server {
            return None;
        }
        let i = self.s.service as usize;
        // What the AI tab has read, or changed, is newer.
        let known = self.keys[i].saved.or(self.guide.keys[i]);
        if known.is_none() && self.guide.reading.is_none() && self.real {
            let (of, ctx) = (Target::of(&self.s), ctx.clone());
            let (tx, rx) = channel();
            self.guide.reading = Some((i, rx));
            std::thread::spawn(move || {
                _ = tx.send(api_key::read(&of).is_some());
                ctx.request_repaint();
            });
        }
        known
    }
}

/// One line of text, cut short where it doesn't fit.
fn one_line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// The name with how it stands beside it, and a line about it under them. True if clicked.
fn tile(ui: &mut Ui, rect: egui::Rect, f: Feature, state: State) -> bool {
    let c = colors(ui);
    let r = ui.interact(rect, egui::Id::unique(("feature", f.id())), Sense::click());
    if r.gained_focus() {
        r.scroll_to_me(None);
    }
    ui.painter().rect(rect, 8.0, if r.hovered() { c.hover } else { c.card }, Stroke::new(1.0, c.line), StrokeKind::Inside);
    if r.has_focus() {
        ui.painter().rect_stroke(rect, 8.0, Stroke::new(2.0, accent(ui)), StrokeKind::Inside);
    }
    let (state, color) = match state {
        State::Always => (String::new(), c.quiet),
        State::Off => (tr("Off").into(), c.quiet),
        State::On => (tr("On").into(), c.good),
        State::Sets(1) => (tr("1 set on").into(), c.good),
        State::Sets(n) => (fill("{n} sets on", &[("n", &n.to_string())]), c.good),
        State::NeedsKey => (tr("Needs a key").into(), c.quiet),
    };
    let inner = rect.shrink2(vec2(12.0, 0.0));
    let beside = one_line(ui, &state, FontId::proportional(12.0), color, inner.width() / 2.0);
    let room = inner.width() - if state.is_empty() { 0.0 } else { beside.size().x + 8.0 };
    let name = one_line(ui, tr(f.name()), FontId::new(14.0, bold()), c.text, room);
    let about = one_line(ui, tr(f.about()), FontId::proportional(12.5), c.quiet, inner.width());
    let top = rect.center().y - 19.0;
    ui.painter().galley(pos2(inner.right() - beside.size().x, top + 2.0), beside, color);
    ui.painter().galley(pos2(inner.left(), top), name, c.text);
    ui.painter().galley(pos2(inner.left(), top + 21.0), about, c.quiet);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}. {}. {state}", tr(f.name()), tr(f.about()))));
    r.clicked()
}
