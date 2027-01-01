//! The painting on the stage of the tour: the box with the text, the words with the wave, and the buttons for what it
//! plays. The news have the same buttons on theirs.

use std::sync::Arc;

use eframe::egui::{Pos2, text::TextFormat};

use super::*;
use crate::demo::{Look, View};

const INK: Color32 = Color32::from_rgb(26, 26, 26);
const SLANG_INK: Color32 = Color32::from_rgb(0, 88, 168);

/// A button on the stage for one of the things it plays, laid out before it's known what is played now.
pub(crate) struct Chip<T> {
    pub(crate) plays: T,
    label: &'static str,
    tick: bool,
    rect: Rect,
    text: Arc<egui::Galley>,
    pub(crate) r: egui::Response,
}

/// The buttons in a row in the middle of `under`: what each plays, its name, and whether it has a tick.
pub(crate) fn lay_chips<T>(ui: &Ui, under: Rect, labels: Vec<(T, &'static str, bool)>) -> Vec<Chip<T>> {
    let texts: Vec<_> = labels.into_iter().map(|(plays, label, tick)| (plays, label, tick, ui.painter().layout_no_wrap(label.into(), FontId::new(13.0, bold()), Color32::PLACEHOLDER))).collect();
    let wide = |text: f32, tick: bool| text + if tick { 44.0 } else { 30.0 };
    let width: f32 = texts.iter().map(|t| wide(t.3.size().x, t.2)).sum::<f32>() + 8.0 * texts.len().saturating_sub(1) as f32;
    let mut left = under.center().x - width / 2.0;
    (texts.into_iter())
        .map(|(plays, label, tick, text)| {
            let rect = Rect::from_min_size(pos2(left, under.top() + 6.0), vec2(wide(text.size().x, tick), 32.0));
            left = rect.right() + 8.0;
            let r = ui.interact(rect, egui::Id::unique(("chip", label)), Sense::click());
            Chip { plays, label, tick, rect, text, r }
        })
        .collect()
}

pub(crate) fn paint_chips<T: PartialEq>(p: &egui::Painter, chips: Vec<Chip<T>>, playing: T) {
    for Chip { plays, label, tick, rect, text, r } in chips {
        let on = plays == playing;
        let fill = if on { BLUE } else if r.hovered() { EDGE } else { CHIP };
        let color = if on { NIGHT } else { PAPER };
        p.rect(rect, 16.0, fill, Stroke::new(1.0, if on { BLUE } else { EDGE }), StrokeKind::Inside);
        if tick {
            let at = |x: f32, y: f32| pos2(rect.left() + 19.0 + x, rect.center().y + y);
            p.add(egui::Shape::line(vec![at(-4.0, 0.5), at(-1.5, 3.0), at(4.0, -3.0)], Stroke::new(1.8, color)));
        }
        let shift = if tick { 7.0 } else { 0.0 };
        p.galley_with_override_text_color(rect.center() + vec2(shift, 0.0) - text.size() / 2.0, text, color);
        if r.has_focus() {
            p.rect_stroke(rect.expand(3.0), 19.0, Stroke::new(2.0, BLUE), StrokeKind::Outside);
        }
        let said = if tick { format!("{label}, {}", tr("On")) } else { label.to_string() };
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &said));
    }
}

/// The program's text box with its cursor, the slang in it marked. Returns its bottom.
pub(super) fn paper(p: &egui::Painter, all: Rect, v: &View, cursor: Color32) -> f32 {
    let mut job = LayoutJob::default();
    job.wrap.max_width = 332.0;
    job.wrap.max_rows = 4;
    let format = |slang: bool| {
        let font = if slang { FontId::new(15.0, bold()) } else { FontId::proportional(15.0) };
        TextFormat { font_id: font, color: if slang { SLANG_INK } else { INK }, line_height: Some(22.0), ..Default::default() }
    };
    let mut from = 0;
    for mark in &v.marks {
        job.append(&v.typed[from..mark.start], 0.0, format(false));
        job.append(&v.typed[mark.clone()], 0.0, format(true));
        from = mark.end;
    }
    job.append(&v.typed[from..], 0.0, format(false));
    let text = p.layout_job(job);
    let rect = Rect::from_min_size(pos2(all.center().x - 180.0, all.top() + 22.0), vec2(360.0, (text.size().y + 24.0).max(68.0)));
    p.rect_filled(rect, 9.0, PAPER);
    let at = rect.min + vec2(14.0, 12.0);
    let end = text.pos_from_cursor(egui::text::CCursor::new(v.typed.chars().count()));
    p.galley(at, text, INK);
    let caret = Rect::from_min_size(at + vec2(end.left() + 1.0, end.top() + 2.0), vec2(2.0, 18.0));
    p.rect_filled(caret, 0.0, cursor);
    rect.bottom()
}

/// The words as they would be on screen, and the wave with the language and the key, around `middle`.
pub(super) fn words_and_wave(p: &egui::Painter, all: Rect, v: &View, key: &str, middle: f32, now: Duration) {
    let font = FontId::new(19.0, bold());
    let mut job = LayoutJob { halign: Align::Center, ..Default::default() };
    job.wrap.max_width = all.width() - 44.0;
    job.wrap.max_rows = 3;
    for (i, word) in v.words.iter().enumerate() {
        let color = match word.look {
            Look::Plain => PAPER,
            Look::Command => BLUE,
            Look::Unsure => PALE.gamma_multiply(0.6),
            Look::Skipped => PALE,
        };
        let format = TextFormat { font_id: font.clone(), color, line_height: Some(26.0), ..Default::default() };
        if i > 0 {
            job.append(" ", 0.0, format.clone());
        }
        let strikethrough = if word.look == Look::Skipped { Stroke::new(1.5, PALE) } else { Stroke::NONE };
        job.append(&word.text, 0.0, TextFormat { strikethrough, ..format });
    }
    let words = p.layout_job(job);
    let high = words.size().y.max(26.0);
    let top = middle - (high + 6.0 + 24.0) / 2.0;
    let y = top + high + 6.0 + 12.0;
    p.galley(pos2(all.center().x, top), words, PAPER);

    let small = |text: &str, color| p.layout_no_wrap(text.into(), FontId::proportional(13.0), color);
    let (lang, key) = (small(v.lang, PALE), small(key, if v.loud >= 0.2 { BLUE } else { PALE }));
    let left = all.center().x - (lang.size().x + 12.0 + 200.0 + 12.0 + key.size().x) / 2.0;
    let from = left + lang.size().x + 12.0;
    p.galley(pos2(left, y - lang.size().y / 2.0), lang, PALE);
    p.galley(pos2(from + 212.0, y - key.size().y / 2.0), key, PALE);
    wave(p, pos2(from, y), v.loud, now);
}

/// The wave, 200 wide from `left`, fading at its ends.
fn wave(p: &egui::Painter, left: Pos2, loud: f32, now: Duration) {
    // Its remainder, as a computer may be on for weeks.
    let t = (now.as_millis() % 3_600_000) as f32;
    let points = (0..=60)
        .map(|i| {
            let x = i as f32 / 60.0;
            let envelope = (std::f32::consts::PI * x).sin().max(0.0).powf(1.6);
            let swing = 0.75 * (x * 21.0 - t / 90.0).sin() + 0.25 * (x * 9.0 + t / 140.0).sin();
            left + vec2(x * 200.0, -envelope * loud * 10.0 * swing)
        })
        .collect();
    let stroke = egui::epaint::PathStroke::new_uv(2.0, |r, at| {
        let x = (at.x - r.left()) / r.width();
        BLUE.gamma_multiply((x.min(1.0 - x) / 0.2).clamp(0.0, 1.0))
    });
    p.add(egui::Shape::line(points, stroke));
}
