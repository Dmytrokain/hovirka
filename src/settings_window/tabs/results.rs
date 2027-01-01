//! What the search found, in place of a section, and the row it leads to, which stands out for a while.

use eframe::egui::{Shape, text::LayoutJob};

use super::*;

/// For how long a row that was found stands out.
const SHOWN_FOR: Duration = Duration::from_millis(2500);

/// A row to be shown in its section.
pub(crate) struct Found {
    pub(super) anchor: &'static str,
    until: Instant,
    pub(super) scrolled: bool,
}

impl Found {
    pub(super) fn new(anchor: &'static str) -> Found {
        Found { anchor, until: Instant::now() + SHOWN_FOR, scrolled: false }
    }

    /// The row with this anchor, if there is one.
    pub(crate) fn named(anchor: &str) -> Option<Found> {
        search::ITEMS.iter().find(|i| i.anchor == anchor).map(|i| Found::new(i.anchor))
    }
}

impl Window {
    /// In place of the section: every setting with these words, where it is, and its switch or choice if it's simple.
    pub(super) fn results(&mut self, ui: &mut Ui) {
        let found = search::find(&self.query);
        section(ui, &fill("Found: {n}", &[("n", &found.len().to_string())]));
        if found.is_empty() {
            return caption(ui, tr("Nothing by these words. Try another one."));
        }
        let mut open = None;
        card(ui, |ui| {
            for (i, item) in found.iter().filter_map(|e| search::ITEMS.iter().find(|i| i.entry == *e)).enumerate() {
                if i > 0 {
                    line(ui);
                }
                // Each with names of its own for what is in it.
                ui.push_id(item.entry.title, |ui| {
                    if self.result_row(ui, item) {
                        open = Some(item);
                    }
                });
            }
        });
        caption(ui, tr("Simple switches and choices work right here."));
        if let Some(item) = open {
            self.go(Tab::named(item.entry.tab));
            self.found = Some(Found::new(item.anchor));
            ui.ctx().request_repaint();
        }
    }

    /// True if its section is to be opened.
    fn result_row(&mut self, ui: &mut Ui, item: &search::Item) -> bool {
        const HIGH: f32 = 56.0;
        let c = colors(ui);
        let (title, width) = (item.entry.title, ui.available_width());
        let at = Rect::from_min_size(ui.cursor().min, vec2(width, HIGH));
        let mut right = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::right_to_left(Align::Center)));
        // How long texts are kept is chosen only where it says what that would delete.
        let simple = title != "Keep the texts" && self.control(&mut right, title);
        let mut open = !simple && right.button(tr("Open")).clicked();
        let room = width - right.min_rect().width() - 14.0;

        let tab = Tab::ALL.iter().find(|t| t.2 == item.entry.tab).map_or("", |t| t.1);
        let mut path = tr(tab).to_string();
        if !item.part.is_empty() && tr(item.part) != path {
            path += &format!(" → {}", tr(item.part));
        }
        let name = ui.painter().layout_job(marked(tr(title), &self.query, c.text, accent_text(ui), room));
        let under = ui.painter().layout(path.clone(), FontId::proportional(12.5), c.quiet, room);
        let text = name.size().y + under.size().y;
        let (rect, _) = ui.allocate_exact_size(vec2(width, HIGH.max(text + 16.0)), Sense::hover());
        let top = pos2(rect.left(), rect.center().y - text / 2.0);
        let words = Rect::from_min_size(top, vec2(room, text));
        let r = ui.interact(words, ui.scope_id().with("open"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.has_focus() {
            ui.painter().rect_stroke(words.expand(3.0), 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
        }
        let below = top + vec2(0.0, name.size().y);
        ui.painter().galley(top, name, c.text);
        ui.painter().galley(below, under, c.quiet);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {path}", tr(title))));
        open |= r.clicked();
        open
    }

    /// Makes the found row stand out for a while, and scrolls to it. It's looked for among what is drawn, so that the
    /// sections need know nothing of this.
    pub(super) fn mark_found(&mut self, ui: &mut Ui) {
        let Some(found) = &mut self.found else { return };
        let now = Instant::now();
        if now >= found.until {
            self.found = None;
            return;
        }
        let (text, area) = (tr(found.anchor), ui.min_rect());
        let middle = ui.ctx().graphics(|g| {
            g.get(ui.layer_id())?.all_entries().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == text && t.pos.x >= area.left() => Some(t.pos.y + t.galley.size().y / 2.0),
                _ => None,
            })
        });
        // Not every row is there for everyone.
        let Some(middle) = middle else { return };
        let row = Rect::from_x_y_ranges(area.x_range(), middle - 20.0..=middle + 20.0).expand2(vec2(8.0, 0.0));
        ui.painter().rect(row, 8.0, accent(ui).gamma_multiply(0.16), Stroke::new(1.5, accent_text(ui)), StrokeKind::Inside);
        if !found.scrolled {
            found.scrolled = true;
            ui.scroll_to_rect(row, Some(Align::Center));
        }
        ui.ctx().request_repaint_after(found.until - now);
    }
}

/// A title with what was typed of it in color.
fn marked(title: &str, typed: &str, color: egui::Color32, mark: egui::Color32, width: f32) -> LayoutJob {
    // Letter by letter, so that the places are those of the title itself.
    let small = |s: &str| s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect::<Vec<_>>();
    let (letters, shown) = (small(title), title.chars().collect::<Vec<_>>());
    let mut on = vec![false; shown.len()];
    for word in typed.split_whitespace().map(small) {
        if let Some(at) = letters.windows(word.len()).position(|w| w == word) {
            on[at..at + word.len()].fill(true);
        }
    }
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (i, c) in shown.into_iter().enumerate() {
        let format = egui::TextFormat { font_id: if on[i] { FontId::new(14.0, bold()) } else { FontId::proportional(14.0) }, color: if on[i] { mark } else { color }, ..Default::default() };
        job.append(c.encode_utf8(&mut [0; 4]), 0.0, format);
    }
    job
}
