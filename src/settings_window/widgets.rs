//! The pieces every window is made of: the colors and the fonts, cards and rows, buttons, switches and boxes.

use std::sync::Arc;

use eframe::egui::{self, Align, Color32, CornerRadius, FontData, FontFamily, FontId, Frame, Layout, Margin, Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Theme, Ui, Vec2, pos2, vec2};

use crate::look::{self, Look};
use crate::platform;
use crate::tr::tr;

/// The color of the chosen theme's buttons, for whatever is switched on, chosen or in progress: see `apply_look`.
pub(crate) fn accent(ui: &Ui) -> Color32 {
    ui.visuals().selection.bg_fill
}

/// Colors the windows as the user chose: the theme's buttons, and light or dark.
pub(crate) fn apply_look(ctx: &egui::Context, look: &Look) {
    let [r, g, b] = look.theme().button;
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |s| s.visuals.selection.bg_fill = Color32::from_rgb(r, g, b));
    }
    ctx.set_theme(match look.windows {
        look::Windows::System => egui::ThemePreference::System,
        look::Windows::Light => egui::ThemePreference::Light,
        look::Windows::Dark => egui::ThemePreference::Dark,
    });
}

pub(crate) struct Colors {
    pub(crate) page: Color32,
    pub(crate) card: Color32,
    pub(crate) line: Color32,
    pub(crate) control: Color32,
    pub(crate) hover: Color32,
    pub(crate) text: Color32,
    pub(crate) quiet: Color32,
    pub(crate) good: Color32,
    pub(crate) bad: Color32,
    pub(crate) mark: Color32,
}

pub(crate) const DARK: Colors = Colors {
    page: Color32::from_rgb(0x20, 0x20, 0x20),
    card: Color32::from_rgb(0x2B, 0x2B, 0x2B),
    line: Color32::from_rgb(0x3A, 0x3A, 0x3A),
    control: Color32::from_rgb(0x37, 0x37, 0x37),
    hover: Color32::from_rgb(0x45, 0x45, 0x45),
    text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    quiet: Color32::from_rgb(0xC5, 0xC5, 0xC5),
    good: Color32::from_rgb(0x6C, 0xCB, 0x5F),
    bad: Color32::from_rgb(0xFF, 0x99, 0xA4),
    mark: Color32::from_rgb(0x3A, 0x3A, 0x3C),
};

pub(crate) const LIGHT: Colors = Colors {
    page: Color32::from_rgb(0xF3, 0xF3, 0xF3),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    line: Color32::from_rgb(0xE5, 0xE5, 0xE5),
    control: Color32::from_rgb(0xFB, 0xFB, 0xFB),
    hover: Color32::from_rgb(0xF0, 0xF0, 0xF0),
    text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
    quiet: Color32::from_rgb(0x5D, 0x5D, 0x5D),
    good: Color32::from_rgb(0x0F, 0x7B, 0x0F),
    bad: Color32::from_rgb(0xC4, 0x2B, 0x1C),
    mark: Color32::from_rgb(0x1C, 0x1C, 0x1E),
};

pub(crate) fn colors(ui: &Ui) -> &'static Colors {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

pub(crate) fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// The system's own font, and colors like the system's, for the light and the dark theme.
pub(crate) fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut families = [(FontFamily::Proportional, platform::UI_FONTS.0), (bold(), platform::UI_FONTS.1)].map(|(family, path)| {
        let name = path.to_string();
        // What the font lacks comes from the built-in ones.
        let mut list = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert(name.clone(), Arc::new(FontData::from_owned(data)));
            list.insert(0, name);
        }
        (family, list)
    });
    for (family, list) in &mut families {
        fonts.families.insert(family.clone(), std::mem::take(list));
    }
    ctx.set_fonts(fonts);

    for (theme, c) in [(Theme::Dark, &DARK), (Theme::Light, &LIGHT)] {
        ctx.style_mut_of(theme, |s| {
            for (style, size) in [(TextStyle::Body, 14.0), (TextStyle::Button, 14.0), (TextStyle::Small, 12.0)] {
                s.text_styles.insert(style, FontId::proportional(size));
            }
            s.text_styles.insert(TextStyle::Heading, FontId::new(14.0, bold()));
            s.spacing.item_spacing = vec2(10.0, 8.0);
            s.spacing.button_padding = vec2(12.0, 5.0);
            s.spacing.interact_size.y = 32.0;
            s.spacing.combo_height = 280.0;
            s.interaction.selectable_labels = false;
            let v = &mut s.visuals;
            v.panel_fill = c.page;
            v.window_fill = c.card;
            v.window_stroke = Stroke::new(1.0, c.line);
            v.menu_corner_radius = CornerRadius::same(8);
            v.extreme_bg_color = c.control;
            let [r, g, b] = look::THEMES[0].button;
            v.selection.bg_fill = Color32::from_rgb(r, g, b);
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v.error_fg_color = c.bad;
            v.override_text_color = Some(c.text);
            let w = &mut v.widgets;
            for (w, fill) in [(&mut w.inactive, c.control), (&mut w.hovered, c.hover), (&mut w.active, c.hover), (&mut w.open, c.hover)] {
                w.weak_bg_fill = fill;
                w.bg_fill = fill;
                w.bg_stroke = Stroke::new(1.0, c.line);
                w.fg_stroke = Stroke::new(1.5, c.text);
                w.corner_radius = CornerRadius::same(5);
                w.expansion = 0.0;
            }
            w.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
        });
    }
}

// ---- Pieces ----

/// The app's mark: a voice wave in brackets, on a dark rounded square.
pub(crate) fn mark(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let c = colors(ui);
    ui.painter().rect_filled(rect, size * 0.23, c.mark);
    glyph(ui.painter(), rect.shrink(size * 0.19), Color32::WHITE, size / 24.0 * 0.9);
}

/// A small picture drawn with lines, beside a name in the menu or in a box.
#[derive(Clone, Copy)]
pub(super) enum Icon {
    Globe,
    Microphone,
    Letter,
    Speech,
    Lines,
    Program,
    Spark,
    Half,
    Question,
    Find,
    /// Two things said, one after the other.
    Talk,
}

/// Drawn in a 16 by 16 square around `at`, as in the approved design.
pub(super) fn icon(p: &egui::Painter, at: egui::Pos2, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let point = |x: f32, y: f32| at + vec2(x - 8.0, y - 8.0);
    let path = |points: &[(f32, f32)]| _ = p.add(egui::Shape::line(points.iter().map(|&(x, y)| point(x, y)).collect(), stroke));
    // Part of an ellipse, by the angles in turns: 0 is to the right, a quarter is down.
    let arc = |x: f32, y: f32, rx: f32, ry: f32, from: f32, to: f32| {
        let turn = |i: u8| std::f32::consts::TAU * (from + (to - from) * i as f32 / 24.0);
        _ = p.add(egui::Shape::line((0..=24).map(|i| point(x + rx * turn(i).cos(), y + ry * turn(i).sin())).collect(), stroke));
    };
    let ring = |x: f32, y: f32, r: f32| _ = p.circle_stroke(point(x, y), r, stroke);
    match icon {
        Icon::Globe => {
            ring(8.0, 8.0, 6.0);
            path(&[(2.0, 8.0), (14.0, 8.0)]);
            arc(8.0, 8.0, 2.6, 6.0, 0.0, 1.0);
        }
        Icon::Microphone => {
            _ = p.rect_stroke(egui::Rect::from_min_max(point(6.0, 1.8), point(10.0, 9.2)), 2.0, stroke, StrokeKind::Middle);
            arc(8.0, 7.6, 4.4, 4.4, 0.0, 0.5);
            path(&[(8.0, 12.0), (8.0, 14.2)]);
        }
        Icon::Letter => {
            path(&[(2.5, 12.5), (6.0, 3.5), (9.5, 12.5)]);
            path(&[(3.7, 9.6), (8.3, 9.6)]);
            path(&[(12.4, 7.0), (12.4, 12.5)]);
            path(&[(10.6, 9.2), (14.2, 9.2)]);
        }
        Icon::Speech => path(&[(2.5, 3.0), (13.5, 3.0), (13.5, 10.5), (8.0, 10.5), (5.0, 13.3), (5.0, 10.5), (2.5, 10.5), (2.5, 3.0)]),
        Icon::Lines => {
            path(&[(2.5, 4.0), (13.5, 4.0)]);
            path(&[(2.5, 8.0), (9.5, 8.0)]);
            path(&[(2.5, 12.0), (11.5, 12.0)]);
        }
        Icon::Program => {
            _ = p.rect_stroke(egui::Rect::from_min_max(point(2.0, 2.8), point(14.0, 13.2)), 1.6, stroke, StrokeKind::Middle);
            path(&[(2.0, 6.0), (14.0, 6.0)]);
        }
        Icon::Spark => path(&[(8.0, 2.0), (9.5, 6.5), (14.0, 8.0), (9.5, 9.5), (8.0, 14.0), (6.5, 9.5), (2.0, 8.0), (6.5, 6.5), (8.0, 2.0)]),
        Icon::Half => {
            let half = (0..=16).map(|i| std::f32::consts::PI * (i as f32 / 16.0 - 0.5)).map(|a| point(8.0 + 6.0 * a.cos(), 8.0 + 6.0 * a.sin())).collect();
            _ = p.add(egui::Shape::convex_polygon(half, color, Stroke::NONE));
            ring(8.0, 8.0, 6.0);
        }
        Icon::Question => {
            ring(8.0, 8.0, 6.0);
            arc(8.0, 6.4, 1.8, 1.8, -0.5, 0.17);
            path(&[(8.9, 7.95), (8.0, 8.9), (8.0, 9.4)]);
            path(&[(8.0, 11.0), (8.0, 11.5)]);
        }
        Icon::Talk => {
            path(&[(2.0, 3.0), (10.0, 3.0), (10.0, 8.5), (6.0, 8.5), (3.8, 10.5), (3.8, 8.5), (2.0, 8.5), (2.0, 3.0)]);
            path(&[(12.0, 6.0), (14.0, 6.0), (14.0, 11.5), (12.5, 11.5), (12.5, 13.5), (10.3, 11.5), (7.5, 11.5)]);
        }
        Icon::Find => {
            ring(7.0, 7.0, 4.3);
            path(&[(10.2, 10.2), (14.0, 14.0)]);
        }
    }
}

/// The icon's lines, drawn in a 24 by 24 grid scaled to `r`.
pub(crate) fn glyph(p: &egui::Painter, r: egui::Rect, color: Color32, width: f32) {
    let at = |x: f32, y: f32| pos2(r.left() + x / 24.0 * r.width(), r.top() + y / 24.0 * r.height());
    let stroke = Stroke::new(width.max(1.2), color);
    for side in [[(7.0, 5.0), (5.0, 5.0), (5.0, 19.0), (7.0, 19.0)], [(17.0, 5.0), (19.0, 5.0), (19.0, 19.0), (17.0, 19.0)]] {
        p.add(egui::Shape::line(side.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    }
    for i in 0..4 {
        let x = 8.0 + i as f32 * 2.0;
        let peak = if i % 2 == 0 { 9.2 } else { 14.8 };
        p.add(egui::epaint::QuadraticBezierShape::from_points_stroke([at(x, 12.0), at(x + 1.0, peak), at(x + 2.0, 12.0)], false, Color32::TRANSPARENT, stroke));
    }
}

/// A heading above a group, as in the system's settings.
pub(crate) fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(RichText::new(title).heading());
    });
}

/// A group of rows.
pub(crate) fn card<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let c = colors(ui);
    Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin::symmetric(14, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        contents(ui)
    })
    .inner
}

/// One row of a group, at least 44 points high.
pub(crate) fn row(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    row_of(ui, 44.0, contents);
}

/// A row of another height, where there is less room.
pub(super) fn row_of(ui: &mut Ui, height: f32, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), height), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.set_min_height(height);
        contents(ui)
    });
}

pub(crate) fn line(ui: &mut Ui) {
    let c = colors(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, c.line));
}

pub(crate) fn quiet(ui: &mut Ui, text: &str) -> Response {
    let c = colors(ui).quiet;
    ui.label(RichText::new(text).size(12.5).color(c))
}

pub(crate) fn caption(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    // Not a horizontal line, where a long one wouldn't wrap evenly.
    Frame::new().inner_margin(Margin::symmetric(4, 0)).show(ui, |ui| quiet(ui, text));
}

pub(crate) fn accent_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let b = egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(accent(ui)).stroke(Stroke::NONE).min_size(vec2(0.0, 32.0));
    ui.add_enabled(enabled, b)
}

/// The accent as text, readable on either theme.
pub(crate) fn accent_text(ui: &Ui) -> Color32 {
    let accent = accent(ui);
    if !ui.visuals().dark_mode {
        return accent;
    }
    // The usual blue has the system's own pale one; another is made lighter until it can be read.
    if accent == Color32::from_rgb(0x00, 0x67, 0xC0) {
        return Color32::from_rgb(0x99, 0xEB, 0xFF);
    }
    let [r, g, b] = look::readable([accent.r(), accent.g(), accent.b()], [DARK.card.r(), DARK.card.g(), DARK.card.b()]);
    Color32::from_rgb(r, g, b)
}

/// The accent as text to click.
pub(crate) fn link(ui: &mut Ui, text: &str) -> Response {
    let color = accent_text(ui);
    ui.add(egui::Button::new(RichText::new(text).color(color)).frame(false))
}

/// Closer lines for the lists that open.
pub(crate) fn compact(ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.spacing_mut().interact_size.y = 28.0;
    ui.spacing_mut().button_padding = vec2(10.0, 4.0);
}

/// A switch like the system's. True if it was changed.
pub(crate) fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    const SIZE: Vec2 = vec2(40.0, 20.0);
    let c = colors(ui);
    let (rect, r) = ui.allocate_exact_size(SIZE, Sense::click());
    let t = ui.ctx().animate_bool_responsive(r.id, *on);
    let p = ui.painter();
    let fill = c.card.lerp_to_gamma(accent(ui), t);
    p.rect_filled(rect, SIZE.y / 2.0, fill);
    if t < 1.0 {
        p.rect_stroke(rect, SIZE.y / 2.0, Stroke::new(1.0, c.quiet.gamma_multiply(1.0 - t)), StrokeKind::Inside);
    }
    let x = egui::lerp(rect.left() + SIZE.y / 2.0..=rect.right() - SIZE.y / 2.0, t);
    let knob = if *on { Color32::WHITE } else { c.quiet };
    p.circle_filled(pos2(x, rect.center().y), if r.hovered() { 7.0 } else { 6.0 }, knob);
    if r.has_focus() {
        p.rect_stroke(rect.expand(3.0), SIZE.y / 2.0 + 3.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, label));
    if r.clicked() {
        *on = !*on;
    }
    r.clicked()
}

/// A line with a label on the left and a switch on the right.
pub(crate) fn switch_row(ui: &mut Ui, on: &mut bool, title: &str) -> bool {
    let mut changed = false;
    row(ui, |ui| {
        ui.label(title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| changed = switch(ui, on, title));
    });
    changed
}

/// A small × button.
pub(super) fn cross(ui: &mut Ui) -> Response {
    let c = colors(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 5.0, c.hover);
    }
    let stroke = Stroke::new(1.4, if r.hovered() { c.bad } else { c.quiet });
    let x = rect.shrink(9.5);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], stroke);
    ui.painter().line_segment([x.right_top(), x.left_bottom()], stroke);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("Remove")));
    r
}

pub(crate) fn dot(ui: &mut Ui, color: Color32) {
    let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(d.center(), 4.0, color);
}

/// A key cap with the key's name.
pub(crate) fn keycap(ui: &mut Ui, name: &str) {
    let c = colors(ui);
    let galley = ui.painter().layout_no_wrap(name.to_string(), FontId::new(12.5, bold()), c.text);
    let size = galley.size() + vec2(16.0, 8.0);
    // The same width for every key, so the languages line up.
    let (r, _) = ui.allocate_exact_size(vec2(size.x.max(118.0), size.y), Sense::hover());
    ui.painter().rect(r, 5.0, c.control, Stroke::new(1.0, c.line), StrokeKind::Inside);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, c.text);
}

/// A choice of a few in one control, as in the system's settings. The one clicked, if any.
pub(crate) fn segments(ui: &mut Ui, names: &[&str], chosen: usize) -> Option<usize> {
    let c = colors(ui);
    let texts: Vec<_> = names.iter().map(|n| ui.painter().layout_no_wrap(n.to_string(), FontId::proportional(13.0), Color32::PLACEHOLDER)).collect();
    let width = texts.iter().map(|t| t.size().x + 26.0).sum::<f32>();
    // The parts are named after this row's own id: rows beside each other share the scope's.
    let (all, row) = ui.allocate_exact_size(vec2(width + 4.0, 32.0), Sense::hover());
    ui.painter().rect(all, 6.0, c.control, Stroke::new(1.0, c.line), StrokeKind::Inside);
    let mut left = all.left() + 2.0;
    let mut clicked = None;
    for (i, text) in texts.into_iter().enumerate() {
        let part = egui::Rect::from_min_size(pos2(left, all.top() + 2.0), vec2(text.size().x + 26.0, 28.0));
        left = part.right();
        let r = ui.interact(part, row.id.with(("segment", i)), Sense::click());
        let on = i == chosen;
        if on || r.hovered() {
            ui.painter().rect_filled(part, 4.0, if on { accent(ui) } else { c.hover });
        }
        if r.has_focus() {
            ui.painter().rect_stroke(part, 4.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
        }
        ui.painter().galley(part.center() - text.size() / 2.0, text, if on { Color32::WHITE } else { c.text });
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, names[i]));
        if r.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// A box for one line, as tall as a button.
pub(crate) fn field<'a>(text: &'a mut String, hint: &'a str, width: f32) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text).desired_width(width).margin(Margin::symmetric(10, 7)).hint_text(hint)
}

/// The explanation under a row's title.
pub(crate) fn note_below(ui: &mut Ui, note: &str) {
    let c = colors(ui).quiet;
    ui.add(egui::Label::new(RichText::new(note).size(12.5).color(c)).wrap());
    ui.add_space(10.0);
}

/// The mark of what AI made: a four-pointed star, 10 across.
pub(crate) fn spark(p: &egui::Painter, at: egui::Pos2, color: Color32) {
    for (x, y) in [(5.0, 1.4), (1.4, 5.0)] {
        // Two thin diamonds, as a star isn't convex.
        let points = vec![at + vec2(0.0, -y), at + vec2(x, 0.0), at + vec2(0.0, y), at + vec2(-x, 0.0)];
        p.add(egui::Shape::convex_polygon(points, color, Stroke::NONE));
    }
}
