//! The settings window: a process of its own (`--settings`), the same on every system.
//! Every change is saved at once; the running app picks it up. Models are downloaded here.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Align, Color32, ComboBox, CornerRadius, FontData, FontFamily, FontId, Frame, Layout, Margin, PopupCloseBehavior, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextStyle, Theme, Ui, Vec2, vec2};

use crate::keys::{Bind, HOTKEYS};
use crate::langs::{self, Model};
use crate::platform::SETTINGS_TITLE;
use crate::settings::{self, Settings};
use crate::{audio, models, platform};

pub fn run() -> Result<(), String> {
    let icon = eframe::icon_data::from_png_bytes(ICON).map_err(|e| e.to_string())?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([600.0, 690.0]).with_resizable(false).with_maximize_button(false).with_icon(icon.clone()).with_app_id("tinyasr-dictate"),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(SETTINGS_TITLE, options, Box::new(move |cc| {
        style(&cc.egui_ctx);
        let picture = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
        let logo = cc.egui_ctx.load_texture("icon", picture, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..Default::default() });
        Ok(Box::new(Window::new(logo)))
    }))
    .map_err(|e| e.to_string())
}

const ICON: &[u8] = include_bytes!("../res/icon.png");

/// The icon's colors, for whatever is switched on or in progress.
const ACCENT: Color32 = Color32::from_rgb(0x5B, 0x6E, 0xF5);

struct Colors {
    page: Color32,
    card: Color32,
    line: Color32,
    control: Color32,
    hover: Color32,
    text: Color32,
    quiet: Color32,
    good: Color32,
    bad: Color32,
}

const DARK: Colors = Colors {
    page: Color32::from_rgb(0x17, 0x18, 0x1D),
    card: Color32::from_rgb(0x21, 0x23, 0x2A),
    line: Color32::from_rgb(0x31, 0x34, 0x3E),
    control: Color32::from_rgb(0x2D, 0x30, 0x3A),
    hover: Color32::from_rgb(0x3A, 0x3E, 0x4B),
    text: Color32::from_rgb(0xEC, 0xEE, 0xF4),
    quiet: Color32::from_rgb(0x9C, 0xA2, 0xB3),
    good: Color32::from_rgb(0x5F, 0xD3, 0x9A),
    bad: Color32::from_rgb(0xFF, 0x8A, 0x80),
};

const LIGHT: Colors = Colors {
    page: Color32::from_rgb(0xF3, 0xF4, 0xF8),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    line: Color32::from_rgb(0xDF, 0xE2, 0xEA),
    control: Color32::from_rgb(0xEE, 0xF0, 0xF5),
    hover: Color32::from_rgb(0xE1, 0xE5, 0xEF),
    text: Color32::from_rgb(0x1D, 0x20, 0x2B),
    quiet: Color32::from_rgb(0x63, 0x69, 0x7A),
    good: Color32::from_rgb(0x14, 0x7A, 0x4A),
    bad: Color32::from_rgb(0xB4, 0x2B, 0x20),
};

fn colors(ui: &Ui) -> &'static Colors {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

/// The system's own font and colors to go with the icon, for the light and the dark theme.
fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let bold = FontFamily::Name("bold".into());
    let mut families = [(FontFamily::Proportional, platform::UI_FONTS.0), (bold.clone(), platform::UI_FONTS.1)].map(|(family, path)| {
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
            for (style, size) in [(TextStyle::Body, 14.5), (TextStyle::Button, 14.5), (TextStyle::Small, 12.5)] {
                s.text_styles.insert(style, FontId::proportional(size));
            }
            s.text_styles.insert(TextStyle::Heading, FontId::new(16.0, bold.clone()));
            s.spacing.item_spacing = vec2(10.0, 10.0);
            s.spacing.button_padding = vec2(12.0, 6.0);
            s.spacing.interact_size.y = 32.0;
            s.spacing.combo_height = 280.0;
            s.interaction.selectable_labels = false;
            let v = &mut s.visuals;
            v.panel_fill = c.page;
            v.window_fill = c.card;
            v.window_stroke = Stroke::new(1.0, c.line);
            v.menu_corner_radius = CornerRadius::same(10);
            v.extreme_bg_color = c.control;
            v.selection.bg_fill = ACCENT;
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v.error_fg_color = c.bad;
            v.override_text_color = Some(c.text);
            let w = &mut v.widgets;
            for (w, fill) in [(&mut w.inactive, c.control), (&mut w.hovered, c.hover), (&mut w.active, c.hover), (&mut w.open, c.hover)] {
                w.weak_bg_fill = fill;
                w.bg_fill = fill;
                w.bg_stroke = Stroke::new(1.0, c.line);
                w.fg_stroke = Stroke::new(1.5, c.text);
                w.corner_radius = CornerRadius::same(8);
                w.expansion = 0.0;
            }
            w.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
        });
    }
}

/// A titled group of settings.
fn card(ui: &mut Ui, title: &str, contents: impl FnOnce(&mut Ui)) {
    let c = colors(ui);
    Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(14).inner_margin(Margin::same(18)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).heading());
        ui.add_space(2.0);
        contents(ui);
    });
}

fn quiet(ui: &mut Ui, text: &str) -> Response {
    let c = colors(ui).quiet;
    ui.label(RichText::new(text).size(13.0).color(c))
}

fn quiet_button(ui: &mut Ui, text: &str) -> Response {
    let c = colors(ui).quiet;
    ui.add(egui::Button::new(RichText::new(text).size(13.0).color(c)).frame_when_inactive(false))
}

/// Closer lines for the lists that open.
fn compact(ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.spacing_mut().interact_size.y = 28.0;
    ui.spacing_mut().button_padding = vec2(10.0, 4.0);
}

/// A line with a description on the left and a switch on the right. True if it was changed.
fn switch(ui: &mut Ui, on: &mut bool, title: &str, detail: &str) -> bool {
    const SIZE: Vec2 = vec2(42.0, 24.0);
    let c = colors(ui);
    let r = ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(title);
            quiet(ui, detail);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (rect, r) = ui.allocate_exact_size(SIZE, Sense::click());
            let t = ui.ctx().animate_bool_responsive(r.id, *on);
            let off = if r.hovered() { c.quiet } else { c.hover };
            let p = ui.painter();
            p.rect_filled(rect, SIZE.y / 2.0, off.lerp_to_gamma(ACCENT, t));
            let x = egui::lerp(rect.left() + SIZE.y / 2.0..=rect.right() - SIZE.y / 2.0, t);
            p.circle_filled(egui::pos2(x, rect.center().y), SIZE.y / 2.0 - 3.0, Color32::WHITE);
            if r.has_focus() {
                p.rect_stroke(rect.expand(3.0), SIZE.y / 2.0 + 3.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
            }
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, title));
            r
        }).inner
    }).inner;
    if r.clicked() {
        *on = !*on;
    }
    r.clicked()
}

#[derive(Default)]
struct Download {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}

struct Window {
    logo: egui::TextureHandle,
    s: Settings,
    mics: Vec<(String, String)>,
    langs: Vec<(&'static str, &'static str)>,
    search: String,
    autostart: bool,
    downloads: HashMap<&'static str, Arc<Download>>,
    problem: Option<String>,
}

impl Window {
    fn new(logo: egui::TextureHandle) -> Window {
        Window {
            logo,
            s: settings::get(),
            mics: audio::microphones(),
            langs: langs::all(),
            search: String::new(),
            autostart: platform::autostart(),
            downloads: HashMap::new(),
            problem: None,
        }
    }

    fn wanted(&self) -> Vec<Option<&'static Model>> {
        langs::models_for(&self.s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>())
    }

    fn start_download(&mut self, m: &'static Model, ctx: &egui::Context) {
        let d = Arc::new(Download::default());
        self.downloads.insert(m.name, d.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = models::download(m, |n| {
                d.bytes.store(n, Relaxed);
                ctx.request_repaint();
            });
            *d.result.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }

    /// Whether the language is ready to use; downloads what's missing.
    fn status(&mut self, ui: &mut Ui, m: &'static Model) {
        let c = colors(ui);
        if models::find(m).is_some() {
            ui.label(RichText::new("Ready").size(13.0).color(c.good));
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, c.good);
            return;
        }
        let Some(d) = self.downloads.get(m.name).cloned() else {
            self.start_download(m, ui.ctx());
            return;
        };
        let result = d.result.lock().unwrap().clone();
        match result {
            Some(Err(e)) => {
                if ui.button("Try again").on_hover_text(&e).clicked() {
                    self.start_download(m, ui.ctx());
                }
                ui.label(RichText::new("Failed").size(13.0).color(c.bad)).on_hover_text(e);
            }
            // Deleted while the window was open.
            Some(Ok(())) => _ = self.downloads.remove(m.name),
            None => {
                let part = (d.bytes.load(Relaxed) as f32 / m.bytes as f32).min(1.0);
                quiet(ui, &format!("{:.0}%", part * 100.0));
                let (bar, r) = ui.allocate_exact_size(vec2(60.0, 6.0), Sense::hover());
                ui.painter().rect_filled(bar, 3.0, c.hover);
                ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * part), 3.0, ACCENT);
                r.on_hover_text(format!("Downloading {} MB", m.bytes / 1_000_000));
            }
        }
    }

    fn language_box(&mut self, ui: &mut Ui, row: usize) {
        let current = langs::name(&self.s.binds[row].lang).unwrap_or("?");
        let combo = ComboBox::from_id_salt(("language", row)).width(185.0).selected_text(current).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        combo.show_ui(ui, |ui| {
            if let Some(code) = self.language_list(ui, Some(row)) {
                self.s.binds[row].lang = code.into();
            }
        });
    }

    /// A list with a search box, to change the language of a row or to add one. Returns the one clicked.
    fn language_list(&mut self, ui: &mut Ui, row: Option<usize>) -> Option<&'static str> {
        compact(ui);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search")).request_focus();
        let search = self.search.to_lowercase();
        let mut clicked = None;
        ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            for &(code, name) in &self.langs {
                let used = self.s.binds.iter().any(|b| b.lang == code);
                // A language that already has a key can't be added again.
                if (row.is_none() && used) || !name.to_lowercase().contains(&search) {
                    continue;
                }
                let current = row.is_some_and(|r| self.s.binds[r].lang == code);
                if ui.selectable_label(current, name).clicked() {
                    clicked = Some(code);
                }
            }
        });
        if clicked.is_some() {
            self.search.clear();
            ui.close();
        }
        clicked
    }

    fn key_box(&mut self, ui: &mut Ui, row: usize) {
        let old = self.s.binds[row].key;
        let mut key = old;
        ComboBox::from_id_salt(("key", row)).width(120.0).selected_text(RichText::new(HOTKEYS[key].name).family(FontFamily::Name("bold".into()))).show_ui(ui, |ui| {
            compact(ui);
            for (i, h) in HOTKEYS.iter().enumerate() {
                ui.selectable_value(&mut key, i, h.name);
            }
        });
        // One key can't mean two languages: they swap.
        if key != old {
            self.s.binds.iter_mut().filter(|b| b.key == key).for_each(|b| b.key = old);
            self.s.binds[row].key = key;
        }
    }

    fn languages(&mut self, ui: &mut Ui) {
        let wanted = self.wanted();
        let mut remove = None;
        for (row, model) in wanted.into_iter().enumerate() {
            ui.horizontal(|ui| {
                quiet(ui, "Hold");
                self.key_box(ui, row);
                quiet(ui, "for");
                self.language_box(ui, row);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if cross(ui).on_hover_text("Remove this language").clicked() {
                        remove = Some(row);
                    }
                    if let Some(m) = model {
                        self.status(ui, m);
                    }
                });
            });
        }
        if let Some(row) = remove {
            self.s.binds.remove(row);
        }
    }

    fn add_button(&mut self, ui: &mut Ui) {
        let free = (0..HOTKEYS.len()).find(|k| self.s.binds.iter().all(|b| b.key != *k));
        if let Some(key) = free {
            let button = ui.add(egui::Button::new(RichText::new("+  Add a language").color(Color32::WHITE)).fill(ACCENT).stroke(Stroke::NONE));
            if button.clicked() {
                self.search.clear();
            }
            // Nothing is added or downloaded before a language is chosen.
            egui::Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_width(210.0);
                if let Some(lang) = self.language_list(ui, None) {
                    self.s.binds.push(Bind { key, lang: lang.into() });
                }
            });
        }
    }

    fn microphone(&mut self, ui: &mut Ui) {
        const DEFAULT: &str = "System default";
        let name = match &self.s.mic {
            None => DEFAULT,
            Some(id) => self.mics.iter().find(|m| m.0 == *id).map_or("Chosen microphone (not connected)", |m| &m.1),
        };
        ui.horizontal(|ui| {
            ui.label("Microphone");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("microphone").width(330.0).truncate().selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.mic, None, DEFAULT);
                    for (id, name) in &self.mics {
                        ui.selectable_value(&mut self.s.mic, Some(id.clone()), name);
                    }
                });
            });
        });
    }

    fn storage(&mut self, ui: &mut Ui) {
        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        let unused = models::unused(&used);
        if !unused.is_empty() && quiet_button(ui, &format!("Delete unused downloads ({})", unused.len())).clicked() {
            for m in unused {
                if let Err(e) = models::delete(m) {
                    self.problem = Some(format!("Can't delete a model: {e}"));
                }
            }
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let before = self.s.clone();
        // The margin is inside the scrolled part, so that the scroll bar is at the window's edge.
        let page = Frame::new().fill(colors(ui).page);
        let margin = Frame::new().inner_margin(Margin::symmetric(22, 18));
        egui::CentralPanel::default().frame(page).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| margin.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 14.0;
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new((self.logo.id(), vec2(60.0, 60.0))));
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 3.0;
                        ui.add_space(6.0);
                        ui.label(RichText::new("TinyASR Dictate").font(FontId::new(23.0, FontFamily::Name("bold".into()))));
                        quiet(ui, "Hold a key, speak, release. Your words appear at the cursor.");
                    });
                });
                card(ui, "Languages", |ui| {
                    self.languages(ui);
                    ui.horizontal(|ui| {
                        self.add_button(ui);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.storage(ui));
                    });
                });
                card(ui, "Options", |ui| {
                    self.microphone(ui);
                    ui.separator();
                    switch(ui, &mut self.s.live, "Live words", "Show what is heard while you speak");
                    ui.separator();
                    if switch(ui, &mut self.autostart, "Start automatically", "Be ready as soon as you sign in") {
                        if let Err(e) = platform::set_autostart(self.autostart) {
                            self.problem = Some(format!("Can't change the startup setting: {e}"));
                            self.autostart = platform::autostart();
                        }
                    }
                });
                if let Some(p) = &self.problem {
                    ui.colored_label(colors(ui).bad, p);
                }
                ui.vertical_centered(|ui| quiet(ui, "Changes are saved right away. Your voice never leaves this computer."));
            }));
        });
        if self.s != before {
            self.problem = settings::set(self.s.clone()).err().map(|e| format!("Can't save the settings: {e}"));
        }
    }
}

/// A small × button.
fn cross(ui: &mut Ui) -> Response {
    let c = colors(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 7.0, c.hover);
    }
    let stroke = Stroke::new(1.6, if r.hovered() { c.bad } else { c.quiet });
    let x = rect.shrink(8.5);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], stroke);
    ui.painter().line_segment([x.right_top(), x.left_bottom()], stroke);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Remove"));
    r
}
