//! The list of the saved conversations, and when each was.

use eframe::egui::{Align, Color32, FontId, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, Role, WidgetInfo, pos2, text::LayoutJob, text::TextFormat, vec2};

use super::{CALM, TalkWindow, View};
use super::parts::RED;
use crate::settings_window::{accent, accent_button, bold, colors, quiet};
use crate::talk::store::{Listing, Store};
use crate::talk::time;
use crate::tr::{fill, tr};

/// The conversations there are, looked at again not too often.
#[derive(Default)]
pub(super) struct Entries {
    list: Listing,
    listed: Option<std::time::Instant>,
}

impl Entries {
    /// Looks again at the next frame.
    pub(super) fn forget(&mut self) {
        self.listed = None;
    }

    pub(super) fn follow(&mut self, store: &Store) {
        if self.listed.is_some_and(|at| at.elapsed() < CALM) {
            return;
        }
        self.listed = Some(std::time::Instant::now());
        self.list.look(store);
    }
}

impl TalkWindow {
    pub(super) fn side(&mut self, ui: &mut Ui) {
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            quiet(ui, tr("The texts stay on this computer only. No sound is kept."));
            ui.with_layout(Layout::top_down(Align::Min), |ui| self.list(ui));
        });
    }

    fn list(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        // While recording there is no new one to start, only the one going on.
        let elsewhere = self.now.recording && self.view != View::Talk(self.now.id.clone());
        // As wide as the list, with its name in the middle.
        let new = ui.vertical_centered_justified(|ui| accent_button(ui, tr(if elsewhere { "Back to the recording" } else { "New conversation" }), true)).inner;
        if new.clicked() {
            self.go(if self.now.recording { View::Talk(self.now.id.clone()) } else { View::New });
        }
        ui.add_space(10.0);
        quiet(ui, tr("SAVED"));
        let mut chosen = None;
        ScrollArea::vertical().id_salt("saved").auto_shrink(false).show(ui, |ui| {
            for e in &self.entries.list.all {
                let on = matches!(&self.view, View::Talk(id) if *id == e.id);
                let title = if e.title.is_empty() { tr("Conversation") } else { &e.title };
                let clicked = if self.recording(&e.id) {
                    let now = &self.now;
                    let at = time(now.secs);
                    let time = [("time", at.as_str())];
                    let (dot, sub) = if now.finishing {
                        (colors(ui).quiet, tr("Writing down the last words…").to_string())
                    } else if now.paused {
                        (colors(ui).quiet, fill("{time} · paused", &time))
                    } else {
                        (RED, fill("{time} · recording", &time))
                    };
                    row(ui, title, &sub, on, Some(dot))
                } else {
                    row(ui, title, &e.about(), on, None)
                };
                if clicked {
                    chosen = Some(e.id.clone());
                }
            }
            if self.entries.list.all.is_empty() {
                quiet(ui, tr("Nothing yet"));
            }
        });
        if let Some(id) = chosen {
            self.go(View::Talk(id));
        }
    }
}

/// One conversation in the list, with a dot if it's being recorded. True if it was clicked.
fn row(ui: &mut Ui, title: &str, sub: &str, on: bool, dot: Option<Color32>) -> bool {
    let c = colors(ui);
    let width = ui.available_width();
    let indent = if dot.is_some() { 15.0 } else { 0.0 };
    let line = |ui: &Ui, text: &str, font, color, width: f32| {
        let mut job = LayoutJob::single_section(text.into(), TextFormat::simple(font, color));
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        ui.painter().layout_job(job)
    };
    let sub_color = if dot == Some(RED) { c.text } else { c.quiet };
    let title_font = if on { FontId::new(14.0, bold()) } else { FontId::proportional(14.0) };
    let (a, b) = (line(ui, title, title_font, c.text, width - 20.0), line(ui, sub, FontId::proportional(12.5), sub_color, width - 20.0 - indent));
    let (all, r) = ui.allocate_exact_size(vec2(width, a.size().y + b.size().y + 14.0), Sense::click());
    if on || r.hovered() {
        ui.painter().rect_filled(all, 5.0, if on { c.control } else { c.hover });
    }
    if r.has_focus() {
        ui.painter().rect_stroke(all, 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Inside);
    }
    let at: Rect = all.shrink2(vec2(10.0, 7.0));
    let below = pos2(at.left() + indent, at.top() + a.size().y);
    ui.painter().galley(at.min, a, c.text);
    if let Some(dot) = dot {
        ui.painter().circle_filled(pos2(at.left() + 4.0, below.y + b.size().y / 2.0), 4.0, dot);
    }
    ui.painter().galley(below, b, sub_color);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, format!("{title}, {sub}")));
    r.clicked()
}
