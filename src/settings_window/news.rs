//! What this version brought, and the stage above it: `demo::talk` says what it shows when.

use eframe::egui::{self, Align, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, text::LayoutJob, vec2};

use super::*;
use crate::settings::NEWS;
use crate::demo::talk::{Picture, Scene};
use crate::talk::Who;
use crate::tour_window::{BLUE, CHANGES_URL, CHIP, EDGE, FRAME, NIGHT, PALE, PAPER, Show, centered, lay_chips, paint_chips};
use crate::tr::{fill, tr};

/// The others' name, as in the conversations on a dark screen.
const OTHERS: Color32 = Color32::from_rgb(0xFF, 0xB0, 0x66);
/// It's recording.
const DOT: Color32 = Color32::from_rgb(0xFF, 0x5C, 0x5C);

impl Show {
    pub(crate) fn news_board(&mut self, ui: &mut Ui) {
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 290.0), Sense::hover());
        let now = Self::now(ui);
        let under = Rect::from_min_max(pos2(all.left(), all.bottom() - 58.0), all.max);
        let chips = lay_chips(ui, under, Scene::ALL.map(|s| (s, s.name(), false)).into());
        if let Some(chip) = chips.iter().find(|c| c.r.clicked()) {
            self.play.play(chip.plays, now);
        }
        let v = self.play.view(now);
        if v.moving {
            ui.ctx().request_repaint_after(FRAME);
        }
        let p = ui.painter().with_clip_rect(all.intersect(ui.clip_rect()));
        p.rect_filled(all, 0.0, NIGHT);
        conversation(&p, Rect::from_min_size(pos2(all.center().x - 230.0, all.top() + 22.0), vec2(460.0, 196.0)), &v);
        paint_chips(&p, chips, v.scene);
    }

    pub(crate) fn news(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        centered(ui, &fill("New in Hovirka {version}", &[("version", NEWS)]), FontId::new(22.0, bold()), c.text, 500.0);
        ui.add_space(8.0);
        centered(ui, tr("Hovirka writes down conversations: a call in any program becomes text."), FontId::proportional(14.0), c.quiet, 300.0);
        ui.add_space(20.0);
        let (mut tab, mut talks) = (None, false);
        card(ui, |ui| {
            item(ui, tr("Conversations"), tr("You and the others, told apart. No internet needed."), |ui| talks = ui.button(tr("Open…")).clicked());
            line(ui);
            item(ui, tr("Detects the language"), tr("For each phrase, among your languages."), |_| ());
            line(ui);
            item(ui, tr("The texts stay with you"), tr("Only on this computer. The sound isn’t kept."), |ui| {
                if ui.button(tr("Set it up…")).clicked() {
                    tab = Some("talks");
                }
            });
            line(ui);
            item(ui, tr("AI summary"), tr("Key points, agreements and tasks."), |ui| {
                if ui.button(tr("Connect AI…")).clicked() {
                    tab = Some("ai");
                }
            });
            line(ui);
            item(ui, tr("Tidy up the text"), tr("AI joins broken sentences. The original stays."), |_| ());
        });
        if talks && w.real() {
            w.problem = open("--talks").err();
        }
        if let Some(tab) = tab
            && w.real()
        {
            w.problem = open_tab(tab).err();
        }
        if let Some(p) = &w.problem {
            ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
        }
        ui.add_space((ui.available_height() - 32.0 - 18.0).max(14.0));
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.spacing_mut().item_spacing.x = 18.0;
            if link(ui, tr("All changes")).clicked() && w.real() {
                w.problem = browse(CHANGES_URL).err();
            }
            if link(ui, tr("Take the tour")).clicked() && w.real() {
                match open("--tour") {
                    Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => w.problem = Some(e),
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_button(ui, tr("Got it"), true).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

/// The conversation on the stage, or its summary.
fn conversation(p: &egui::Painter, all: Rect, v: &Picture) {
    p.rect(all, 10.0, CHIP, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    let all = all.shrink2(vec2(18.0, 14.0));
    let text = |text: &str, size: f32, heavy: bool, color: Color32| p.layout_no_wrap(text.into(), if heavy { FontId::new(size, bold()) } else { FontId::proportional(size) }, color);
    // Around a height, from the left, and to the right.
    let middle = all.top() + 12.0;
    let put = |x: f32, y: f32, g: std::sync::Arc<egui::Galley>, color: Color32| p.galley(pos2(x, y - g.size().y / 2.0), g, color);
    let summary = v.scene == Scene::Summary;
    if summary {
        put(all.left(), middle, text(tr("Mockups by Friday"), 15.0, true, PAPER), PAPER);
        let made = text(tr("Made by AI"), 12.0, true, OTHERS);
        let chip = Rect::from_min_max(pos2(all.right() - made.size().x - 29.0, middle - 10.0), pos2(all.right(), middle + 10.0));
        p.rect_filled(chip, 10.0, OTHERS.gamma_multiply(0.16));
        spark(p, pos2(chip.left() + 13.0, middle), OTHERS);
        put(chip.left() + 21.0, middle, made, OTHERS);
    } else {
        p.circle_filled(pos2(all.left() + 5.0, middle), 5.0, DOT);
        put(all.left() + 20.0, middle, text(&format!("{:02}:{:02}", v.clock / 60, v.clock % 60), 15.0, true, PAPER), PAPER);
        let mut right = all.right();
        for (who, color) in [(Who::Others, OTHERS), (Who::Me, BLUE)] {
            for i in 0..8 {
                let bar = Rect::from_min_size(pos2(right - 38.0 + i as f32 * 5.0, middle - 6.0), vec2(3.0, 12.0));
                p.rect_filled(bar, 1.5, if v.loud[who as usize] * 8.0 > i as f32 + 0.5 { color } else { EDGE });
            }
            let name = text(if who == Who::Me { tr("Me") } else { tr("Others") }, 13.0, true, color);
            right -= 45.0 + name.size().x;
            put(right, middle, name, color);
            right -= 10.0;
        }
    }

    let (high, top) = if summary { (27.0, all.top() + 29.0) } else { (33.0, all.top() + 32.0) };
    for (i, row) in v.rows.iter().enumerate() {
        let y = top + high * (i as f32 + 0.5);
        let seen = |color: Color32| color.gamma_multiply(row.shown);
        let mut left = all.left();
        if let Some(who) = row.who {
            if summary {
                p.rect_stroke(Rect::from_center_size(pos2(left + 7.0, y), vec2(14.0, 14.0)), 4.0, Stroke::new(1.5, seen(PALE)), StrokeKind::Inside);
                left += 24.0;
            }
            let color = seen(if who == Who::Me { BLUE } else { OTHERS });
            put(left, y, text(row.name, 15.0, true, color), color);
            left += if summary { 58.0 } else { 62.0 };
        }
        let lang = text(row.lang, 11.5, true, PALE);
        let color = seen(if row.heading { PALE } else { PAPER });
        let font = if row.heading { FontId::new(12.5, bold()) } else { FontId::proportional(15.0) };
        let mut job = LayoutJob::simple_singleline(row.text.clone(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(all.right() - left - lang.size().x - 8.0);
        put(left, y, p.layout_job(job), color);
        put(all.right() - lang.size().x, y, lang, PALE);
    }
}

/// A feature's row in the news: its name, what it does, and what switches or sets it up.
fn item(ui: &mut Ui, title: &str, note: &str, control: impl FnOnce(&mut Ui)) {
    let c = colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 61.0), Sense::hover());
    let mut right = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    control(&mut right);
    let room = rect.with_max_x(right.min_rect().left() - 10.0);
    let mut left = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::top_down(Align::Min)));
    left.spacing_mut().item_spacing.y = 2.0;
    left.add_space(11.0);
    left.label(RichText::new(title).family(bold()));
    left.add(egui::Label::new(RichText::new(note).size(12.5).color(c.quiet)).truncate());
}
