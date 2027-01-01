//! The list of the saved conversations, and when each was.

use eframe::egui::{Align, FontId, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, Role, WidgetInfo, pos2, text::LayoutJob, text::TextFormat, vec2};

use super::{CALM, TalkWindow, View};
use crate::settings_window::{accent, accent_button, bold, colors, quiet};
use crate::talk::store::{Listing, Store};
use crate::tr::tr;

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
        // As wide as the list, with its name in the middle.
        let new = ui.vertical_centered_justified(|ui| accent_button(ui, tr("New conversation"), true)).inner;
        if new.clicked() {
            // While recording there is no new one to start, only the one going on.
            self.go(if self.now.recording { View::Talk(self.now.id.clone()) } else { View::New });
        }
        ui.add_space(10.0);
        quiet(ui, tr("SAVED"));
        let mut chosen = None;
        ScrollArea::vertical().id_salt("saved").auto_shrink(false).show(ui, |ui| {
            for e in &self.entries.list.all {
                let on = matches!(&self.view, View::Talk(id) if *id == e.id);
                let title = if e.title.is_empty() { tr("Conversation") } else { &e.title };
                if row(ui, title, &e.about(), on) {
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

/// One conversation in the list. True if it was clicked.
fn row(ui: &mut Ui, title: &str, sub: &str, on: bool) -> bool {
    let c = colors(ui);
    let width = ui.available_width();
    let line = |ui: &Ui, text: &str, font, color| {
        let mut job = LayoutJob::single_section(text.into(), TextFormat::simple(font, color));
        job.wrap.max_width = width - 20.0;
        job.wrap.max_rows = 1;
        ui.painter().layout_job(job)
    };
    let title_font = if on { FontId::new(14.0, bold()) } else { FontId::proportional(14.0) };
    let (a, b) = (line(ui, title, title_font, c.text), line(ui, sub, FontId::proportional(12.5), c.quiet));
    let (all, r) = ui.allocate_exact_size(vec2(width, a.size().y + b.size().y + 14.0), Sense::click());
    if on || r.hovered() {
        ui.painter().rect_filled(all, 5.0, if on { c.control } else { c.hover });
    }
    if r.has_focus() {
        ui.painter().rect_stroke(all, 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Inside);
    }
    let at: Rect = all.shrink2(vec2(10.0, 7.0));
    let below = pos2(at.left(), at.top() + a.size().y);
    ui.painter().galley(at.min, a, c.text);
    ui.painter().galley(below, b, c.quiet);
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, format!("{title}, {sub}")));
    r.clicked()
}
