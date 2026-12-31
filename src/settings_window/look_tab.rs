//! The Look tab: how the words on screen look, with a picture of them, and whether the windows are light or dark.

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::*;
use crate::controller;
use crate::look::{Look, PLACES, Rgb, THEMES, Theme, Windows};

const SWATCHES: [(&str, Rgb); 6] = [
    ("Sky", [0x5A, 0xC8, 0xFA]),
    ("Green", [0x6F, 0xDC, 0x9A]),
    ("Orange", [0xFF, 0xB0, 0x66]),
    ("Pink", [0xFF, 0x8F, 0xA8]),
    ("Violet", [0xC4, 0xA5, 0xFF]),
    ("Yellow", [0xFF, 0xD6, 0x0A]),
];

fn color([r, g, b]: Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A theme as a card to choose it by: its words and its accent on its background.
fn theme_card(ui: &mut Ui, t: &Theme, on: bool, width: f32) -> bool {
    let c = colors(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(width, 84.0), Sense::click());
    let p = ui.painter();
    if on || resp.has_focus() {
        p.rect_stroke(r, 11.0, Stroke::new(2.0, accent_text(ui)), StrokeKind::Inside);
    }
    let picture = Rect::from_min_size(r.min + vec2(5.0, 5.0), vec2(width - 10.0, 52.0));
    p.rect(picture, 8.0, color(t.back), Stroke::new(1.0, c.line), StrokeKind::Inside);
    p.text(picture.center() - vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, "Aa", FontId::new(16.0, bold()), color(t.text));
    p.rect_filled(Rect::from_center_size(picture.center() + vec2(0.0, 12.0), vec2(32.0, 3.0)), 2.0, color(t.accent));
    let font = if on { FontId::new(12.0, bold()) } else { FontId::proportional(12.0) };
    p.text(pos2(r.center().x, r.bottom() - 14.0), egui::Align2::CENTER_CENTER, t.name, font, c.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, t.name));
    resp.clicked()
}

/// A round color to choose. True if clicked.
fn swatch(ui: &mut Ui, name: &str, rgb: Rgb, on: bool) -> bool {
    let c = colors(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    ui.painter().circle(r.center(), 11.0, color(rgb), Stroke::new(1.0, c.line));
    if on || resp.has_focus() {
        ui.painter().circle_stroke(r.center(), 14.0, Stroke::new(2.0, accent_text(ui)));
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
    resp.on_hover_text(name).clicked()
}

/// The screen's six places, to choose where the words are.
fn places(ui: &mut Ui, chosen: usize) -> Option<usize> {
    let c = colors(ui);
    let (all, _) = ui.allocate_exact_size(vec2(84.0, 42.0), Sense::hover());
    ui.painter().rect_filled(all, CornerRadius::same(6), c.control);
    let mut clicked = None;
    for (i, name) in PLACES.iter().enumerate() {
        let min = all.min + vec2(5.0 + (i % 3) as f32 * 26.0, 5.0 + (i / 3) as f32 * 18.0);
        let r = Rect::from_min_size(min, vec2(22.0, 14.0));
        let resp = ui.interact(r, ui.scope_id().with(("place", i)), Sense::click());
        let fill = if i == chosen { accent(ui) } else { c.quiet.gamma_multiply(if resp.hovered() { 0.7 } else { 0.4 }) };
        ui.painter().rect_filled(r, 3.0, fill);
        if resp.has_focus() {
            ui.painter().rect_stroke(r.expand(2.0), 4.0, Stroke::new(1.5, accent_text(ui)), StrokeKind::Outside);
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, i == chosen, *name));
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A row with a title and a choice of a few on the right.
fn choice(ui: &mut Ui, title: &str, names: &[&str], chosen: usize) -> Option<usize> {
    let mut clicked = None;
    row(ui, |ui| {
        ui.label(title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| clicked = segments(ui, names, chosen));
    });
    clicked
}

impl Window {
    pub(super) fn look_tab(&mut self, ui: &mut Ui) {
        // The language and the key as the label shows them.
        let lang = self.s.binds.first().map(|b| b.lang.clone()).unwrap_or_else(|| "en".into());
        let key = controller::key_tag(&self.s.binds, &lang);
        self.preview.show(ui, &self.s.look, [controller::tag(&lang), key]);

        section(ui, "Theme");
        let look = &mut self.s.look;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let width = (ui.available_width() - 6.0 * (THEMES.len() - 1) as f32) / THEMES.len() as f32;
            for (i, t) in THEMES.iter().enumerate() {
                if theme_card(ui, t, look.theme == i, width) {
                    // Its own color goes with a theme.
                    (look.theme, look.color) = (i, None);
                }
            }
        });

        section(ui, "Words on screen");
        card(ui, |ui| {
            row(ui, |ui| {
                ui.label("Colour");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let shown = look.color.unwrap_or(look.theme().accent);
                    let mut own = shown;
                    ui.color_edit_button_srgb(&mut own);
                    if own != shown {
                        look.color = Some(own);
                    }
                    ui.spacing_mut().item_spacing.x = 6.0;
                    // From the right, so that they read from the left.
                    for (name, rgb) in SWATCHES.into_iter().rev() {
                        if swatch(ui, name, rgb, shown == rgb) {
                            look.color = Some(rgb);
                        }
                    }
                });
            });
            line(ui);
            if let Some(i) = choice(ui, "Size", &["S", "M", "L", "XL"], look.size) {
                look.size = i;
            }
            line(ui);
            if let Some(i) = choice(ui, "Lines", &["1", "2", "3"], look.lines.saturating_sub(1)) {
                look.lines = i + 1;
            }
            line(ui);
            if let Some(i) = choice(ui, "Background", &["Soft", "Solid"], look.solid as usize) {
                look.solid = i == 1;
            }
            line(ui);
            row(ui, |ui| {
                ui.label("Place");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(i) = places(ui, look.place) {
                        look.place = i;
                    }
                    quiet(ui, PLACES.get(look.place).unwrap_or(&PLACES[4]));
                });
            });
            line(ui);
            switch_row(ui, &mut look.wave, "Wave that moves with your voice");
            line(ui);
            switch_row(ui, &mut look.tags, "Language and key beside it");
        });

        section(ui, "Windows");
        card(ui, |ui| {
            const ALL: [Windows; 3] = [Windows::System, Windows::Light, Windows::Dark];
            let chosen = ALL.iter().position(|w| *w == look.windows).unwrap_or(0);
            if let Some(i) = choice(ui, "Light or dark", &["Like the system", "Light", "Dark"], chosen) {
                look.windows = ALL[i];
            }
        });

        ui.add_space(8.0);
        row(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, "Back to the original look").clicked() {
                    *look = Look::FIRST;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let text = RichText::new("The theme colours the buttons here too.").size(12.5).color(colors(ui).quiet);
                    ui.add(egui::Label::new(text).wrap());
                });
            });
        });
    }
}
