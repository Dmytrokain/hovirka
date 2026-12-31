//! The Look tab: how the words on screen look, with a picture of them, and whether the windows are light or dark.

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::*;
use crate::controller;
use crate::look::{Look, PLACES, Rgb, SWATCHES, THEMES, Theme};
use crate::tr::tr;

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
    p.text(picture.center() - vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, "Aa", FontId::new(16.0, bold()), color(t.text)); // not translated
    p.rect_filled(Rect::from_center_size(picture.center() + vec2(0.0, 12.0), vec2(32.0, 3.0)), 2.0, color(t.accent));
    let font = if on { FontId::new(12.0, bold()) } else { FontId::proportional(12.0) };
    let name = tr(t.name);
    p.text(pos2(r.center().x, r.bottom() - 14.0), egui::Align2::CENTER_CENTER, name, font, c.text);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, name));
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
    let (all, screen) = ui.allocate_exact_size(vec2(84.0, 42.0), Sense::hover());
    ui.painter().rect_filled(all, CornerRadius::same(6), c.control);
    let mut clicked = None;
    for (i, name) in PLACES.iter().enumerate() {
        let min = all.min + vec2(5.0 + (i % 3) as f32 * 26.0, 5.0 + (i / 3) as f32 * 18.0);
        let r = Rect::from_min_size(min, vec2(22.0, 14.0));
        let resp = ui.interact(r, screen.id.with(("place", i)), Sense::click());
        let fill = if i == chosen { accent(ui) } else { c.quiet.gamma_multiply(if resp.hovered() { 0.7 } else { 0.4 }) };
        ui.painter().rect_filled(r, 3.0, fill);
        if resp.has_focus() {
            ui.painter().rect_stroke(r.expand(2.0), 4.0, Stroke::new(1.5, accent_text(ui)), StrokeKind::Outside);
        }
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, i == chosen, tr(name)));
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

impl Window {
    pub(super) fn look_tab(&mut self, ui: &mut Ui) {
        // The language and the key as the label shows them.
        let lang = self.s.binds.first().map(|b| b.lang.clone()).unwrap_or_else(|| "en".into());
        let key = controller::key_tag(&self.s.binds, &lang);
        self.preview.show(ui, &self.s.look, [controller::tag(&lang), key]);

        section(ui, tr("Theme"));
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

        section(ui, tr("Windows"));
        card(ui, |ui| {
            self.setting_row(ui, "Language of the windows");
            line(ui);
            self.setting_row(ui, "Light or dark");
        });

        section(ui, tr("Words on screen"));
        card(ui, |ui| {
            let look = &mut self.s.look;
            row(ui, |ui| {
                ui.label(tr("Colour"));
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
                        if swatch(ui, tr(name), rgb, shown == rgb) {
                            look.color = Some(rgb);
                        }
                    }
                });
            });
            if look.color.is_some_and(|c| c != look.accent()) {
                note_below(ui, tr("Made a little easier to read on this background."));
            }
            line(ui);
            for title in ["Size", "Lines", "Background"] {
                self.setting_row(ui, title);
                line(ui);
            }
            row(ui, |ui| {
                ui.label(tr("Place"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(i) = places(ui, self.s.look.place) {
                        self.s.look.place = i;
                    }
                    quiet(ui, tr(PLACES.get(self.s.look.place).unwrap_or(&PLACES[4])));
                });
            });
            line(ui);
            self.setting_row(ui, "Wave that moves with your voice");
            line(ui);
            self.setting_row(ui, "Language and key beside it");
        });

        ui.add_space(8.0);
        row(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if link(ui, tr("Back to the original look")).clicked() {
                    self.s.look = Look::FIRST;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let text = RichText::new(tr("The theme colours the buttons here too.")).size(12.5).color(colors(ui).quiet);
                    ui.add(egui::Label::new(text).wrap());
                });
            });
        });
    }
}
