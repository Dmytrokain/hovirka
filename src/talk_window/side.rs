//! The list of the saved conversations, and when each was.

use std::collections::HashMap;

use eframe::egui::{Align, FontId, Layout, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, Role, WidgetInfo, pos2, text::LayoutJob, text::TextFormat, vec2};

use super::{CALM, Stamp, TalkWindow, View, stamp};
use crate::clock;
use crate::settings_window::{accent, accent_button, bold, colors, quiet};
use crate::talk::store::Store;
use crate::tr::{fill, tr};

struct Entry {
    id: String,
    title: String,
    began: String,
    secs: f32,
}

/// The conversations there are. A file is read only when it has changed.
#[derive(Default)]
pub(super) struct Entries {
    seen: HashMap<String, (Stamp, String, String, f32)>,
    /// The newest first.
    all: Vec<Entry>,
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
        let mut seen = HashMap::new();
        for file in std::fs::read_dir(&store.folder).into_iter().flatten().flatten() {
            let Some(id) = file.file_name().to_str().and_then(|n| n.strip_suffix(".talk")).map(String::from) else { continue };
            let Some(now) = stamp(&file.path()) else { continue };
            let old = self.seen.remove(&id).filter(|e| e.0 == now);
            let Some(entry) = old.or_else(|| store.read(&id).map(|t| (now, t.title.clone(), t.began.clone(), t.secs()))) else { continue };
            seen.insert(id, entry);
        }
        self.seen = seen;
        self.all = self.seen.iter().map(|(id, (_, title, began, secs))| Entry { id: id.clone(), title: title.clone(), began: began.clone(), secs: *secs }).collect();
        // As `Store::all` orders them.
        self.all.sort_by(|a, b| (&b.began, b.id.len(), &b.id).cmp(&(&a.began, a.id.len(), &a.id)));
    }
}

/// When something was, by the local time as "2027-01-31 18:05", as people say it.
pub(super) fn when(at: &str) -> String {
    let date = at.get(..10).and_then(|d| {
        let mut n = d.split('-').map(|n| n.parse::<u32>().ok());
        Some((n.next()??, n.next()??, n.next()??))
    });
    let Some((year, month, day)) = date.filter(|d| (1..=12).contains(&d.1) && (1..=31).contains(&d.2)) else { return at.into() };
    let time = at.get(11..).unwrap_or_default();
    let today = clock::now();
    match today.days - clock::days(year.into(), month, day) {
        0 => fill("today, {time}", &[("time", time)]),
        1 => fill("yesterday, {time}", &[("time", time)]),
        ago => {
            const MONTHS: [&str; 12] = [
                "{day} January",
                "{day} February",
                "{day} March",
                "{day} April",
                "{day} May",
                "{day} June",
                "{day} July",
                "{day} August",
                "{day} September",
                "{day} October",
                "{day} November",
                "{day} December",
            ];
            let date = fill(MONTHS[month as usize - 1], &[("day", &day.to_string())]);
            // The year only when the month alone could be taken for this one's.
            if ago > 300 { format!("{date} {year}") } else { date }
        }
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
            for e in &self.entries.all {
                let on = matches!(&self.view, View::Talk(id) if *id == e.id);
                let title = if e.title.is_empty() { tr("Conversation") } else { &e.title };
                let mins = ((e.secs / 60.0).round() as u32).max(1).to_string();
                let sub = format!("{} · {}", when(&e.began), fill("{n} min", &[("n", &mins)]));
                if row(ui, title, &sub, on) {
                    chosen = Some(e.id.clone());
                }
            }
            if self.entries.all.is_empty() {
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
