//! The app's windows on Windows and Linux, each a process of its own: the settings (`--settings`), the first-run
//! setup (`--setup`) and the small panel by the tray icon (`--panel`). macOS has native ones instead.
//! Every change is saved at once; the running app picks it up. Models are downloaded here.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Align, Color32, ComboBox, CornerRadius, FontData, FontFamily, FontId, Frame, Layout, Margin, PopupCloseBehavior, Pos2, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextStyle, Theme, Ui, Vec2, pos2, vec2};

use crate::cloud::{self, Service, Target};
use crate::keys::{Bind, HOTKEYS};
use crate::langs::{self, Model};
use crate::platform::{Access, NEWS_TITLE, Permission, SETTINGS_TITLE, TOUR_TITLE};
use crate::settings::{self, NEWS, Settings};
use crate::text::ask;
use crate::tour_window::Show;
use crate::{audio, hear, learn, models, platform, words};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Settings,
    Setup,
    Panel,
    /// What the app can do, shown and to be tried.
    Tour,
    /// What this version brought.
    News,
}

/// Opens another of the app's windows, from any of its processes.
pub fn open(arg: &str) -> Result<(), String> {
    std::env::current_exe().and_then(|e| std::process::Command::new(e).arg(arg).spawn()).map(reap).map_err(|e| format!("Can't open the window: {e}"))
}

/// Waits for a started program on the side: on Linux it would otherwise stay as a zombie while this one runs.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || child.wait());
}

/// Opens a web page. Not `ctx.open_url`, which does nothing without eframe's "links" feature.
pub(crate) fn browse(url: &str) -> Result<(), String> {
    let opener = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(opener).arg(url).spawn().map(reap).map_err(|e| format!("Can't open the browser: {e}"))
}

const HELP_URL: &str = "https://t.me/jstginger";

pub fn run(mode: Mode) -> Result<(), String> {
    let title = match mode {
        Mode::Settings | Mode::Setup => SETTINGS_TITLE,
        Mode::Tour => TOUR_TITLE,
        Mode::News => NEWS_TITLE,
        Mode::Panel => "Hovirka",
    };
    // One of each is enough: another process may have opened it.
    #[cfg(windows)]
    if mode != Mode::Panel && platform::show_window(title) {
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(ICON).map_err(|e| e.to_string())?;
    let size = match mode {
        Mode::Settings => [560.0, 660.0],
        Mode::Setup => [600.0, 580.0],
        Mode::Panel => [PANEL_WIDTH, 360.0],
        Mode::Tour => [600.0, 590.0],
        Mode::News => [560.0, 795.0],
    };
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(size).with_resizable(false).with_maximize_button(false).with_icon(icon).with_app_id("hovirka");
    if mode == Mode::Panel {
        // Like the system's own flyouts: no frame, above the others, gone when you click elsewhere.
        viewport = viewport.with_decorations(false).with_always_on_top().with_taskbar(false);
    }
    viewport = viewport.with_title(title);
    let options = eframe::NativeOptions { viewport, centered: mode != Mode::Panel, ..Default::default() };
    eframe::run_native(SETTINGS_TITLE, options, Box::new(move |cc| {
        style(&cc.egui_ctx);
        Ok(Box::new(Window::new(mode)))
    }))
    .map_err(|e| e.to_string())
}

const ICON: &[u8] = include_bytes!("../res/icon.png");
/// The box for the user's own words.
const WORDS: &str = "own words";
/// The box in the panel for correcting the last text.
const LAST: &str = "last text";
const SNIPPETS_EXAMPLE: &str = "my signature = Best regards,\\nOlena";
/// Programs go by another name on each system.
const RULES_EXAMPLE: &str = if cfg!(windows) {
    "telegram = no-period, lowercase"
} else if cfg!(target_os = "macos") {
    "Telegram = no-period, lowercase"
} else {
    "TelegramDesktop = no-period, lowercase"
};
const PANEL_WIDTH: f32 = 340.0;
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// The system's accent blue, for whatever is switched on, chosen or in progress.
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x00, 0x67, 0xC0);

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
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 44.0), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.set_min_height(44.0);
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
    let b = egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(ACCENT).stroke(Stroke::NONE).min_size(vec2(0.0, 32.0));
    ui.add_enabled(enabled, b)
}

/// The accent as text, readable on either theme.
pub(crate) fn accent_text(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode { Color32::from_rgb(0x99, 0xEB, 0xFF) } else { ACCENT }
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
    let fill = c.card.lerp_to_gamma(ACCENT, t);
    p.rect_filled(rect, SIZE.y / 2.0, fill);
    if t < 1.0 {
        p.rect_stroke(rect, SIZE.y / 2.0, Stroke::new(1.0, c.quiet.gamma_multiply(1.0 - t)), StrokeKind::Inside);
    }
    let x = egui::lerp(rect.left() + SIZE.y / 2.0..=rect.right() - SIZE.y / 2.0, t);
    let knob = if *on { Color32::WHITE } else { c.quiet };
    p.circle_filled(pos2(x, rect.center().y), if r.hovered() { 7.0 } else { 6.0 }, knob);
    if r.has_focus() {
        p.rect_stroke(rect.expand(3.0), SIZE.y / 2.0 + 3.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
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
fn cross(ui: &mut Ui) -> Response {
    let c = colors(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 5.0, c.hover);
    }
    let stroke = Stroke::new(1.4, if r.hovered() { c.bad } else { c.quiet });
    let x = rect.shrink(9.5);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], stroke);
    ui.painter().line_segment([x.right_top(), x.left_bottom()], stroke);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Remove"));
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
    let (all, _) = ui.allocate_exact_size(vec2(width + 4.0, 32.0), Sense::hover());
    ui.painter().rect(all, 6.0, c.control, Stroke::new(1.0, c.line), StrokeKind::Inside);
    let mut left = all.left() + 2.0;
    let mut clicked = None;
    for (i, text) in texts.into_iter().enumerate() {
        let part = egui::Rect::from_min_size(pos2(left, all.top() + 2.0), vec2(text.size().x + 26.0, 28.0));
        left = part.right();
        let r = ui.interact(part, ui.scope_id().with(("segment", i)), Sense::click());
        let on = i == chosen;
        if on || r.hovered() {
            ui.painter().rect_filled(part, 4.0, if on { ACCENT } else { c.hover });
        }
        if r.has_focus() {
            ui.painter().rect_stroke(part, 4.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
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

/// A switch with a line or two on what it does.
pub(crate) fn option_row(ui: &mut Ui, on: &mut bool, title: &str, note: &str) {
    switch_row(ui, on, title);
    note_below(ui, note);
}

/// The explanation under a row's title.
pub(crate) fn note_below(ui: &mut Ui, note: &str) {
    let c = colors(ui).quiet;
    ui.add(egui::Label::new(RichText::new(note).size(12.5).color(c)).wrap());
    ui.add_space(10.0);
}

/// A box for a list with one entry in each line. True if it was changed.
fn list_box(ui: &mut Ui, id: &str, text: &mut String, hint: &str) -> bool {
    card(ui, |ui| {
        ui.add_space(6.0);
        let edit = egui::TextEdit::multiline(text).id(egui::Id::unique(id)).desired_rows(3).desired_width(f32::INFINITY).hint_text(hint);
        let changed = ScrollArea::vertical().id_salt(id).max_height(120.0).show(ui, |ui| ui.add(edit)).inner.changed();
        ui.add_space(6.0);
        changed
    })
}

/// The first key that neither a language nor undoing has.
fn free_key(s: &Settings) -> Option<usize> {
    (0..HOTKEYS.len()).find(|&k| s.undo_key != Some(k) && s.binds.iter().all(|b| b.key != k))
}

// ---- Downloads ----

#[derive(Default)]
struct Download {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}

// ---- The keys ----

/// What the window knows of one service's key in the system's store. The store can be slow, or ask the user first, so every
/// read and change of it is on a thread of its own, never one in each frame.
#[derive(Default)]
struct ApiKey {
    /// As typed, until it's saved.
    typed: String,
    /// Whether one is kept; None until the store has answered.
    saved: Option<bool>,
    /// The answer on its way.
    waiting: Option<Receiver<(bool, Result<(), String>)>>,
    problem: Option<String>,
}

impl ApiKey {
    /// Saves or removes the key, if asked, then looks whether there is one.
    fn ask_store(&mut self, service: Service, change: Option<Option<String>>, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.waiting = Some(rx);
        self.problem = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = change.map_or(Ok(()), |v| platform::set_secret(service.key(), v.as_deref()));
            _ = tx.send((platform::secret(service.key()).is_some(), r));
            ctx.request_repaint();
        });
    }

    /// Takes in the store's answer, if it's there.
    fn hear(&mut self) {
        let Some((saved, r)) = self.waiting.as_ref().and_then(|w| w.try_recv().ok()) else { return };
        self.waiting = None;
        self.saved = Some(saved);
        match r {
            Ok(()) => self.typed.clear(),
            Err(e) => self.problem = Some(e),
        }
    }
}

// ---- The server's test and the name ----

/// One "Test" of the user's own server. Dropped once what was tried changes, so a late answer has nowhere to go.
struct Trial {
    of: Target,
    waiting: Option<Receiver<Result<(), String>>>,
    result: Option<Result<(), String>>,
}

/// The name being listened for in one language.
struct Listening {
    lang: String,
    waiting: Receiver<Result<String, String>>,
}

/// What is wrong with the server as typed, once something is. A wrong address comes before a model not yet typed.
fn server_problem(to: &Target) -> Option<String> {
    if to.address.trim().is_empty() && to.model.trim().is_empty() {
        return None;
    }
    let address = Target { model: "any".into(), ..to.clone() };
    address.url().err().or_else(|| to.url().err()).map(|e| sentence(&e))
}

/// With a capital, for an error shown by itself.
fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// As the settings file keeps it.
fn tidy(typed: &str) -> String {
    typed.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) struct Window {
    pub(crate) mode: Mode,
    /// In the order of `Service::ALL`, so that one's key never reaches another.
    keys: [ApiKey; 3],
    /// The server's address and model and the app's name as typed, until the user is done.
    address: String,
    model: String,
    pub(crate) name: String,
    trial: Option<Trial>,
    listening: Option<Listening>,
    /// The language whose name couldn't be heard, and why.
    unheard: Option<(String, String)>,
    pub(crate) s: Settings,
    mics: Vec<(String, String)>,
    langs: Vec<(&'static str, &'static str)>,
    search: String,
    /// The user's own words as typed, one in each line.
    words: String,
    /// The same for the snippets and the rules.
    snippets: String,
    rules: String,
    /// When the settings file that `s` comes from was written.
    saved: Option<SystemTime>,
    autostart: bool,
    downloads: HashMap<&'static str, Arc<Download>>,
    pub(crate) problem: Option<String>,
    permissions: Vec<Permission>,
    checked: Instant,
    /// The setup's step: the permissions (if the system has any), the languages, a try.
    step: usize,
    try_text: String,
    /// The panel: the last text and whether dictation is paused, from the running app.
    last: String,
    paused: bool,
    /// The panel: the last text as the user corrects it, and the entries that suggests.
    corrected: String,
    suggested: Vec<String>,
    /// The panel's height on screen.
    height: f32,
    frames: u32,
    was_focused: bool,
    /// The tour's and the news' own; taken out while it draws.
    pub(crate) show: Option<Show>,
}

impl Window {
    pub(crate) fn new(mode: Mode) -> Window {
        let permissions = platform::permissions();
        let step = if permissions.iter().all(|p| p.access == Access::Granted) { 1 } else { 0 };
        let last = std::env::var("HOVIRKA_LAST_TEXT").unwrap_or_default();
        let s = settings::get();
        Window {
            mode,
            keys: Default::default(),
            address: s.server.clone(),
            model: s.model.clone(),
            name: s.name.clone(),
            trial: None,
            listening: None,
            unheard: None,
            words: s.words.join("\n"),
            snippets: s.snippets.join("\n"),
            rules: s.rules.join("\n"),
            s,
            saved: None,
            mics: if matches!(mode, Mode::Settings | Mode::Setup) { audio::microphones() } else { Vec::new() },
            langs: langs::all(),
            search: String::new(),
            autostart: platform::autostart(),
            downloads: HashMap::new(),
            problem: None,
            permissions,
            checked: Instant::now(),
            step,
            try_text: String::new(),
            corrected: last.clone(),
            last,
            suggested: Vec::new(),
            height: 0.0,
            paused: std::env::var_os("HOVIRKA_PAUSED").is_some(),
            frames: 0,
            was_focused: false,
            show: matches!(mode, Mode::Tour | Mode::News).then(|| Show::new(mode)),
        }
    }

    /// Takes in what was saved elsewhere meanwhile, so that saving from here doesn't undo it.
    fn reread(&mut self) {
        let saved = std::fs::metadata(settings::path()).and_then(|m| m.modified()).ok();
        if saved.is_none() || saved == self.saved {
            return;
        }
        let was = settings::get();
        if !settings::load() {
            return settings::use_for_now(was); // it couldn't be read just now
        }
        self.saved = saved;
        self.take(settings::get());
    }

    pub(crate) fn take(&mut self, s: Settings) {
        // A box keeps what is typed, with its empty lines, unless the list really changed.
        for (text, list) in [(&mut self.words, &s.words), (&mut self.snippets, &s.snippets), (&mut self.rules, &s.rules)] {
            if words::lines(text) != *list {
                *text = list.join("\n");
            }
        }
        // The same for a line being typed.
        for (text, was, new) in [(&mut self.address, &self.s.server, &s.server), (&mut self.model, &self.s.model, &s.model)] {
            if was != new {
                text.clone_from(new);
            }
        }
        if self.s.name != s.name {
            self.name.clone_from(&s.name);
            self.listening = None;
            self.unheard = None;
        }
        self.s = s;
    }

    pub(crate) fn wanted(&self) -> Vec<Option<&'static Model>> {
        langs::models_for(&self.s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>())
    }

    fn all_ready(&self) -> bool {
        let w = self.wanted();
        !w.is_empty() && w.iter().all(|m| m.is_some_and(|m| models::find(m).is_some()))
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
    pub(crate) fn status(&mut self, ui: &mut Ui, m: &'static Model, download: bool) {
        let c = colors(ui);
        if models::find(m).is_some() {
            ui.label(RichText::new("Ready").size(12.5).color(c.quiet));
            dot(ui, c.good);
            return;
        }
        let Some(d) = self.downloads.get(m.name).cloned() else {
            if download {
                self.start_download(m, ui.ctx());
            } else {
                quiet(ui, "Not downloaded");
            }
            return;
        };
        let result = d.result.lock().unwrap().clone();
        match result {
            Some(Err(e)) => {
                if ui.button("Try again").on_hover_text(&e).clicked() {
                    self.start_download(m, ui.ctx());
                }
                ui.label(RichText::new("Failed").size(12.5).color(c.bad)).on_hover_text(e);
            }
            // Deleted while the window was open.
            Some(Ok(())) => _ = self.downloads.remove(m.name),
            None => {
                let part = (d.bytes.load(Relaxed) as f32 / m.bytes as f32).min(1.0);
                quiet(ui, &format!("{:.0}%", part * 100.0));
                let (bar, r) = ui.allocate_exact_size(vec2(64.0, 4.0), Sense::hover());
                ui.painter().rect_filled(bar, 2.0, c.line);
                ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * part), 2.0, ACCENT);
                r.on_hover_text(format!("Downloading {} MB, once", m.bytes / 1_000_000));
            }
        }
    }

    /// A list with a search box, to add a language. Returns the one clicked.
    fn language_list(&mut self, ui: &mut Ui) -> Option<&'static str> {
        compact(ui);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search")).request_focus();
        let search = self.search.to_lowercase();
        let mut clicked = None;
        ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for &(code, name) in &self.langs {
                // A language that already has a key can't be added again.
                if self.s.binds.iter().any(|b| b.lang == code) || !name.to_lowercase().contains(&search) {
                    continue;
                }
                if ui.selectable_label(false, name).clicked() {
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
        ComboBox::from_id_salt(("key", row)).width(140.0).selected_text(HOTKEYS[key].name).show_ui(ui, |ui| {
            compact(ui);
            for (i, h) in HOTKEYS.iter().enumerate() {
                // The undo key can't also dictate.
                ui.add_enabled_ui(self.s.undo_key != Some(i), |ui| ui.selectable_value(&mut key, i, h.name));
            }
        });
        // One key can't mean two languages: they swap.
        if key != old {
            self.s.binds.iter_mut().filter(|b| b.key == key).for_each(|b| b.key = old);
            self.s.binds[row].key = key;
        }
    }

    /// The chosen languages, each with its status, its key and a way to remove it; then a way to add one.
    fn languages(&mut self, ui: &mut Ui) {
        let wanted = self.wanted();
        let mut remove = None;
        card(ui, |ui| {
            if wanted.is_empty() {
                row(ui, |ui| _ = quiet(ui, "No language yet. Add one to start."));
                line(ui);
            }
            for (i, model) in wanted.into_iter().enumerate() {
                row(ui, |ui| {
                    ui.label(langs::name(&self.s.binds[i].lang).unwrap_or("?"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cross(ui).on_hover_text("Remove this language").clicked() {
                            remove = Some(i);
                        }
                        self.key_box(ui, i);
                        if let Some(m) = model {
                            self.status(ui, m, true);
                        }
                    });
                });
                line(ui);
            }
            row(ui, |ui| self.add_button(ui));
        });
        if let Some(i) = remove {
            self.s.binds.remove(i);
        }
    }

    fn add_button(&mut self, ui: &mut Ui) {
        let free = free_key(&self.s);
        let c = colors(ui);
        let text = RichText::new("+  Add a language").color(accent_text(ui));
        let button = ui.add_enabled(free.is_some(), egui::Button::new(text).frame(false));
        if button.clicked() {
            self.search.clear();
        }
        // Nothing is added or downloaded before a language is chosen.
        egui::Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(220.0);
            if let (Some(lang), Some(key)) = (self.language_list(ui), free) {
                self.s.binds.push(Bind { key, lang: lang.into() });
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new("94 languages · 30 to 40 MB each").size(12.0).color(c.quiet));
        });
    }

    fn microphone(&mut self, ui: &mut Ui) {
        const DEFAULT: &str = "System default";
        let name = match &self.s.mic {
            None => DEFAULT,
            Some(id) => self.mics.iter().find(|m| m.0 == *id).map_or("Chosen microphone (not connected)", |m| &m.1),
        };
        row(ui, |ui| {
            ui.label("Microphone");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("microphone").width(280.0).truncate().selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.mic, None, DEFAULT);
                    for (id, name) in &self.mics {
                        ui.selectable_value(&mut self.s.mic, Some(id.clone()), name);
                    }
                });
            });
        });
    }

    fn undo_box(&mut self, ui: &mut Ui) {
        const NONE: &str = "None";
        let name = self.s.undo_key.map_or(NONE, |k| HOTKEYS[k].name);
        row(ui, |ui| {
            ui.label("Undo key");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("undo key").width(140.0).selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.undo_key, None, NONE);
                    for (i, h) in HOTKEYS.iter().enumerate() {
                        let taken = self.s.binds.iter().any(|b| b.key == i);
                        ui.add_enabled_ui(!taken, |ui| ui.selectable_value(&mut self.s.undo_key, Some(i), h.name));
                    }
                });
            });
        });
        note_below(ui, "Press it to delete what was just dictated, if you haven't typed or clicked since. A Ctrl or Alt key acts when let go by itself.");
    }

    fn permission_rows(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        card(ui, |ui| {
            for (i, p) in self.permissions.iter().enumerate() {
                if i > 0 {
                    line(ui);
                }
                row(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add_space(5.0);
                        ui.label(p.name);
                        quiet(ui, p.why);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if p.access == Access::Granted {
                            ui.label(RichText::new("Allowed").size(12.5).color(c.quiet));
                            dot(ui, c.good);
                        } else if accent_button(ui, if p.access == Access::NotAsked { "Allow" } else { "Open settings" }, true).clicked() {
                            platform::ask_permission(p.need);
                        }
                    });
                });
            }
        });
    }

    // ---- Rewriting ----

    /// The server as it's typed now.
    fn server(&self) -> Target {
        Target { service: Service::Server, address: tidy(&self.address), model: tidy(&self.model) }
    }

    /// Takes in what the threads found meanwhile.
    fn hear_answers(&mut self) {
        self.keys.iter_mut().for_each(ApiKey::hear);
        let server = self.server();
        if self.trial.as_ref().is_some_and(|t| t.of != server) {
            self.trial = None;
        }
        if let Some(t) = &mut self.trial
            && let Some(r) = t.waiting.as_ref().and_then(|w| w.try_recv().ok())
        {
            t.waiting = None;
            t.result = Some(r);
        }
        let Some(l) = &self.listening else { return };
        let r = match l.waiting.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Couldn't listen. Please try again".into()),
        };
        let lang = l.lang.clone();
        self.listening = None;
        match r {
            Ok(name) => hear::remember(&mut self.s.heard, &lang, &name),
            Err(e) => self.unheard = Some((lang, e)),
        }
    }

    fn start_test(&mut self, ctx: &egui::Context) {
        let to = self.server();
        let typed = self.keys[Service::Server as usize].typed.trim().to_string();
        let (tx, rx) = channel();
        self.trial = Some(Trial { of: to.clone(), waiting: Some(rx), result: None });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // One that is still being saved is still in the box.
            let key = if typed.is_empty() { platform::secret(Service::Server.key()) } else { Some(typed) };
            _ = tx.send(cloud::test(&to, key.as_deref()));
            ctx.request_repaint();
        });
    }

    fn listen(&mut self, lang: &str, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.listening = Some(Listening { lang: lang.into(), waiting: rx });
        self.unheard = None;
        let (lang, ctx) = (lang.to_string(), ctx.clone());
        std::thread::spawn(move || {
            _ = tx.send(hear::once(&lang));
            ctx.request_repaint();
        });
    }

    /// Takes the name the user is done typing. What was heard belongs to the old one.
    pub(crate) fn rename(&mut self) {
        let mut name = tidy(&self.name);
        // Its own name always works.
        if name.to_lowercase() == "hovirka" {
            name.clear();
        }
        if name.to_lowercase() != self.s.name.to_lowercase() {
            self.s.heard.clear();
            self.listening = None;
            self.unheard = None;
        }
        self.name.clone_from(&name);
        self.s.name = name;
    }

    /// The window is closing, maybe with a box still being typed in.
    fn keep_typed(&mut self) {
        self.s.server = tidy(&self.address);
        self.s.model = tidy(&self.model);
        self.rename();
        let key = self.keys[Service::Server as usize].typed.trim();
        // Not on a thread, which would end with the window.
        if !key.is_empty() {
            _ = platform::set_secret(Service::Server.key(), Some(key));
        }
    }

    fn rewriting(&mut self, ui: &mut Ui) {
        self.hear_answers();
        let c = colors(ui);
        let service = self.s.service;
        let key = &mut self.keys[service as usize];
        // The store is asked only about the service on screen, and only by the real window: it may ask the user first.
        if self.mode == Mode::Settings && key.saved.is_none() && key.waiting.is_none() {
            key.ask_store(service, None, ui.ctx());
        }
        let server = service == Service::Server;
        section(ui, "Rewriting");
        card(ui, |ui| {
            option_row(ui, &mut self.s.cloud, "Rewrite with AI", "End what you dictate with “Hovirka, make it friendlier”, or shorter, or in English. Everything else you say stays on this computer.");
            line(ui);
            row(ui, |ui| {
                mark(ui, 24.0);
                ui.label(RichText::new(format!("Hovirka + {}", service.who())).family(bold()));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(i) = segments(ui, &["Claude", "GPT", "Other server"], service as usize) {
                        self.s.service = Service::ALL[i];
                    }
                });
            });
            line(ui);
            if server {
                for (label, text, hint, kept) in [
                    ("Address", &mut self.address, "http://localhost:11434/v1", &mut self.s.server),
                    ("Model", &mut self.model, "llama3.2", &mut self.s.model),
                ] {
                    row(ui, |ui| {
                        ui.label(label);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            // Saved when the user is done, not at every letter.
                            if ui.add(field(text, hint, 260.0).id(egui::Id::unique(label))).lost_focus() {
                                *kept = tidy(text);
                            }
                        });
                    });
                    line(ui);
                }
            }
            self.key_row(ui, service);
            if let Some(p) = &self.keys[service as usize].problem {
                ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
                ui.add_space(10.0);
            }
            if server {
                line(ui);
                self.test_row(ui);
            }
            line(ui);
            self.name_rows(ui);
        });
        if self.s.name.chars().filter(|c| c.is_alphanumeric()).count() >= 3 && !self.askable().is_empty() {
            caption(ui, "Say the name once in each of your languages, and Hovirka learns how it’s heard.");
        }
        match self.s.service {
            Service::Claude => caption(ui, "The text of that dictation goes to Anthropic, with your API key and at your cost. Get a key at platform.claude.com."),
            Service::Gpt => caption(ui, "The text of that dictation goes to OpenAI, with your API key and at your cost. Get a key at platform.openai.com."),
            Service::Server => {
                let to = if self.server().stays_here() {
                    "This address is on your computer, so the text stays there."
                } else {
                    "The text of that dictation goes to the server at this address."
                };
                caption(ui, &format!("For any server that understands OpenAI’s format, such as Ollama. {to}"));
            }
        }
    }

    fn key_row(&mut self, ui: &mut Ui, service: Service) {
        let c = colors(ui);
        let server = service == Service::Server;
        let key = &mut self.keys[service as usize];
        let trial = &mut self.trial;
        row(ui, |ui| {
            ui.label("API key");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let free = key.waiting.is_none();
                if key.saved == Some(true) {
                    if ui.add_enabled(free, egui::Button::new("Remove")).clicked() {
                        key.ask_store(service, Some(None), ui.ctx());
                        if server {
                            *trial = None;
                        }
                    }
                    ui.label(RichText::new("Saved").size(12.5).color(c.quiet));
                    dot(ui, c.good);
                    return;
                }
                let typed = key.typed.trim().to_string();
                // A server may need no key, so there's nothing to save until one is typed.
                let button = !server || !typed.is_empty();
                let save = button && accent_button(ui, "Save", free && !typed.is_empty()).clicked();
                let (hint, width) = match service {
                    Service::Claude => ("sk-ant-…", 260.0),
                    Service::Gpt => ("sk-…", 260.0),
                    Service::Server => ("Only if the server asks for one", if button { 200.0 } else { 260.0 }),
                };
                // A box of its own for each, with its own undo history.
                let r = ui.add(field(&mut key.typed, hint, width).password(true).id(egui::Id::unique(("key", service.id()))));
                if server && r.changed() {
                    *trial = None;
                }
                // The server's has no button until something is typed, so leaving the box saves it too.
                let done = r.lost_focus() && (server || ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if (save || done) && free && !typed.is_empty() {
                    key.ask_store(service, Some(Some(typed)), ui.ctx());
                }
            });
        });
    }

    fn test_row(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let to = self.server();
        let testing = self.trial.as_ref().is_some_and(|t| t.waiting.is_some());
        let result = self.trial.as_ref().and_then(|t| t.result.clone());
        row(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!testing && to.url().is_ok(), egui::Button::new("Test")).clicked() {
                    self.start_test(ui.ctx());
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if testing {
                        quiet(ui, "Testing…");
                    } else if result == Some(Ok(())) {
                        dot(ui, c.good);
                        quiet(ui, "It answers");
                    }
                });
            });
        });
        if let Some(p) = server_problem(&to).or_else(|| result.and_then(Result::err).map(|e| sentence(&e))) {
            ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
            ui.add_space(10.0);
        }
    }

    /// The chosen languages in which the app can be asked for something, once their model is here.
    fn askable(&self) -> Vec<String> {
        let binds = self.s.binds.iter().zip(self.wanted());
        binds.filter(|(b, m)| !ask::names(&b.lang).is_empty() && m.is_some_and(|m| models::find(m).is_some())).map(|(b, _)| b.lang.clone()).collect()
    }

    /// The app's name, and how it's heard in each language.
    fn name_rows(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        row(ui, |ui| {
            ui.label("Its name");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(field(&mut self.name, "Hovirka", 150.0).id(egui::Id::unique("name"))).lost_focus() {
                    self.rename();
                }
            });
        });
        let letters = self.s.name.chars().filter(|c| c.is_alphanumeric()).count();
        if (1..3).contains(&letters) {
            note_below(ui, "At least three letters, so that it isn’t heard by chance.");
        } else {
            note_below(ui, "What you call it when you ask. “Hovirka” always works too.");
        }
        if letters < 3 {
            return;
        }
        for lang in self.askable() {
            let heard = self.s.heard.iter().filter_map(|h| h.split_once('=')).find(|h| h.0 == lang).map(|h| h.1.to_string());
            line(ui);
            row(ui, |ui| {
                ui.label(langs::name(&lang).unwrap_or("?"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.listening.as_ref().is_some_and(|l| l.lang == lang) {
                        quiet(ui, "Listening…");
                        return;
                    }
                    // There is one microphone, so one at a time.
                    if ui.add_enabled(self.listening.is_none(), egui::Button::new("Say it")).clicked() {
                        self.listen(&lang, ui.ctx());
                    }
                    if let Some(name) = &heard {
                        quiet(ui, &format!("Heard “{name}”"));
                        dot(ui, c.good);
                    }
                });
            });
            if let Some((_, e)) = self.unheard.as_ref().filter(|u| u.0 == lang) {
                ui.add(egui::Label::new(RichText::new(e).size(12.5).color(c.bad)).wrap());
                ui.add_space(10.0);
            }
        }
    }

    // ---- Help ----

    fn help(&mut self, ui: &mut Ui) {
        section(ui, "Help");
        card(ui, |ui| {
            for (title, button, window) in [("What Hovirka can do", "Take the tour", "--tour"), ("What’s new in 1.1", "Show", "--news")] {
                row(ui, |ui| {
                    ui.label(title);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(button).clicked() {
                            self.problem = open(window).err();
                        }
                    });
                });
                line(ui);
            }
            row(ui, |ui| {
                ui.label("Write to us");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Open Telegram").clicked() {
                        self.problem = browse(HELP_URL).err();
                    }
                });
            });
            note_below(ui, "A question, an idea or a problem: @jstginger on Telegram. It opens in your browser, and nothing is sent by itself.");
        });
    }

    // ---- The settings ----

    fn settings(&mut self, ui: &mut Ui) {
        section(ui, "Languages");
        self.languages(ui);
        caption(ui, "Hold the key, speak, release. The words are typed at the cursor.");

        section(ui, "Dictation");
        card(ui, |ui| {
            option_row(ui, &mut self.s.hands_free, "Hands-free", "Tap a language's key twice quickly, then speak without holding it. Press it once more to finish.");
            line(ui);
            option_row(ui, &mut self.s.commands, "Spoken commands", "Say \"new line\" or \"new paragraph\" with a short pause around it, or only \"undo that\". Ukrainian, English, Russian, Polish, German, Spanish and French.");
            line(ui);
            option_row(ui, &mut self.s.fillers, "Leave out \"um\"", "Sounds of hesitation aren't typed: \"Um, yes\" becomes \"Yes\".");
            line(ui);
            self.undo_box(ui);
        });

        section(ui, "Your words");
        if list_box(ui, WORDS, &mut self.words, "GitHub\nгітхаб = GitHub") {
            self.s.words = words::lines(&self.words);
        }
        caption(ui, "Names and terms to listen for, one per line. Or how it sounds = how to write it.");

        section(ui, "Snippets");
        if list_box(ui, "snippets", &mut self.snippets, SNIPPETS_EXAMPLE) {
            self.s.snippets = words::lines(&self.snippets);
        }
        caption(ui, &format!("Say the phrase, and the longer text is typed. \\n starts a new line:\n{SNIPPETS_EXAMPLE}"));

        section(ui, "App rules");
        if list_box(ui, "rules", &mut self.rules, RULES_EXAMPLE) {
            self.s.rules = words::lines(&self.rules);
        }
        caption(ui, &format!("How to type in one program, by its name: {RULES_EXAMPLE}. The rules are no-period (no full stop at the end), lowercase (no capital at the start) and no-breaks (spaces instead of line breaks)."));

        self.rewriting(ui);

        section(ui, "Options");
        card(ui, |ui| {
            self.microphone(ui);
            line(ui);
            switch_row(ui, &mut self.s.live, "Show live words while speaking");
            line(ui);
            let mut on = self.autostart;
            if switch_row(ui, &mut on, "Start when you sign in") {
                match platform::set_autostart(on) {
                    Ok(()) => self.autostart = on,
                    Err(e) => self.problem = Some(format!("Can't change the startup setting: {e}")),
                }
            }
        });

        if !self.permissions.is_empty() {
            section(ui, "Permissions");
            self.permission_rows(ui);
        }

        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        let unused = models::unused(&used);
        if !unused.is_empty() {
            section(ui, "Storage");
            card(ui, |ui| {
                row(ui, |ui| {
                    ui.label("Languages you no longer use");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(format!("Delete {} download{}", unused.len(), if unused.len() == 1 { "" } else { "s" })).clicked() {
                            for m in unused {
                                if let Err(e) = models::delete(m) {
                                    self.problem = Some(format!("Can't delete a model: {e}"));
                                }
                            }
                        }
                    });
                });
            });
        }
        self.help(ui);
        if let Some(p) = &self.problem {
            ui.colored_label(colors(ui).bad, p);
        }
        ui.add_space(10.0);
        ui.vertical_centered(|ui| quiet(ui, "Changes are saved right away. Your voice never leaves this computer."));
        ui.vertical_centered(|ui| quiet(ui, concat!("Hovirka ", env!("CARGO_PKG_VERSION"))));
    }

    // ---- The setup ----

    fn setup(&mut self, ui: &mut Ui) {
        let steps: Vec<&str> = if self.permissions.is_empty() { vec!["Languages", "Try it"] } else { vec!["Permissions", "Languages", "Try it"] };
        // Without permissions to ask for, step 0 doesn't exist.
        let first = if self.permissions.is_empty() { 1 } else { 0 };
        self.step = self.step.max(first);
        let shown = self.step - first;
        let (title, subtitle) = match self.step {
            0 => ("Two permissions, then you’re ready", "Your system asks you to allow these once. Your voice never leaves this computer."),
            1 => ("Choose your languages", "Each language has its own key. Hold it, speak, release."),
            _ => ("Try it", "The words appear at the cursor, in any app."),
        };
        let c = colors(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(8.0);
            mark(ui, 60.0);
            ui.add_space(10.0);
            ui.label(RichText::new(title).font(FontId::new(22.0, bold())));
            quiet(ui, subtitle);
            ui.add_space(6.0);
            // The steps, as pills.
            let widths: Vec<f32> = steps.iter().map(|s| 34.0 + s.len() as f32 * 7.2).collect();
            let total = widths.iter().sum::<f32>() + 8.0 * (steps.len() - 1) as f32;
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - total) / 2.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                for (i, s) in steps.iter().enumerate() {
                    let on = i == shown;
                    let (r, _) = ui.allocate_exact_size(vec2(widths[i], 24.0), Sense::hover());
                    ui.painter().rect_filled(r, 12.0, if on { ACCENT } else { c.line });
                    let font = if on { FontId::new(12.0, bold()) } else { FontId::proportional(12.0) };
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{} · {s}", i + 1), font, if on { Color32::WHITE } else { c.text });
                }
            });
        });
        ui.add_space(12.0);
        let can_go_on = match self.step {
            0 => {
                self.permission_rows(ui);
                self.permissions.iter().all(|p| p.access == Access::Granted)
            }
            1 => {
                self.languages(ui);
                self.all_ready()
            }
            _ => {
                let first = self.s.binds.first().map(|b| (HOTKEYS[b.key].name, langs::name(&b.lang).unwrap_or("?")));
                if let Some((key, lang)) = first {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label("Click in the box, then hold");
                        ui.label(RichText::new(key).family(bold()));
                        ui.label(format!("and say something in {lang}."));
                    });
                }
                ui.add_space(4.0);
                ui.add(egui::TextEdit::multiline(&mut self.try_text).desired_rows(4).desired_width(f32::INFINITY).hint_text("Your words appear here"));
                ui.add_space(4.0);
                if self.try_text.trim().is_empty() {
                    quiet(ui, "You can change keys and languages later in the settings.");
                } else {
                    ui.label(RichText::new("It works. Hovirka stays in the tray.").color(c.good));
                }
                true
            }
        };
        // At the bottom of the window.
        ui.add_space((ui.available_height() - 32.0).max(14.0));
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            if self.step > first && ui.button("Back").clicked() {
                self.step -= 1;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.step < 2 {
                    if accent_button(ui, "Continue", can_go_on).clicked() {
                        self.step += 1;
                    }
                } else {
                    if accent_button(ui, "See what else it can do", true).clicked() {
                        match open("--tour") {
                            Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => self.problem = Some(e),
                        }
                    }
                    if ui.add(egui::Button::new(RichText::new("Not now").color(accent_text(ui))).frame(false)).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });
        });
        if let Some(p) = &self.problem {
            ui.colored_label(c.bad, p);
        }
    }

    // ---- The panel ----

    fn panel(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let ready = self.all_ready() && self.permissions.iter().all(|p| p.access == Access::Granted);
        ui.horizontal(|ui| {
            mark(ui, 32.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Hovirka").family(bold()));
                let (text, color) = if !ready {
                    ("Finish setting up to start", c.quiet)
                } else if self.paused {
                    ("Paused", c.quiet)
                } else {
                    ("Ready · hold a key to dictate", c.good)
                };
                ui.label(RichText::new(text).size(12.0).color(color));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = !self.paused;
                if switch(ui, &mut on, "Dictation") {
                    self.paused = !on;
                    platform::tell_running(if on { platform::Tell::Resume } else { platform::Tell::Pause });
                }
            });
        });
        ui.add_space(4.0);
        if !ready && accent_button(ui, "Finish setting up…", true).clicked() {
            platform::tell_running(platform::Tell::Setup);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let wanted = self.wanted();
        if !wanted.is_empty() {
            card(ui, |ui| {
                for (i, m) in wanted.into_iter().enumerate() {
                    if i > 0 {
                        line(ui);
                    }
                    row(ui, |ui| {
                        keycap(ui, HOTKEYS[self.s.binds[i].key].name);
                        ui.label(langs::name(&self.s.binds[i].lang).unwrap_or("?"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(m) = m {
                                self.status(ui, m, false);
                            }
                        });
                    });
                }
            });
        }
        if !self.last.is_empty() {
            ui.add_space(2.0);
            Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("LAST TEXT").size(11.0).family(bold()).color(c.quiet));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Copy").clicked() {
                            ui.ctx().copy_text(self.corrected.clone());
                        }
                    });
                });
                let edit = egui::TextEdit::multiline(&mut self.corrected).id(egui::Id::unique(LAST)).desired_rows(1).desired_width(f32::INFINITY);
                if ScrollArea::vertical().id_salt(LAST).max_height(100.0).show(ui, |ui| ui.add(edit)).inner.changed() {
                    self.suggested = learn::suggest(&self.last, &self.corrected);
                }
                if self.suggested.is_empty() {
                    quiet(ui, "Correct a word here, and it can be remembered.");
                }
                // More would push the panel off the screen.
                for entry in self.suggested.iter().take(3).cloned().collect::<Vec<_>>() {
                    self.remember(ui, entry);
                }
            });
        }
        if let Some(p) = &self.problem {
            ui.colored_label(c.bad, p);
        }
        ui.add_space(4.0);
        line(ui);
        ui.add_space(2.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let news = format!("What’s new in {NEWS}");
        if menu_row(ui, &news, self.s.has_news(env!("CARGO_PKG_VERSION"))) {
            self.leave_for(ui, "--news");
        }
        if menu_row(ui, "Take the tour", false) {
            self.leave_for(ui, "--tour");
        }
        for (title, tell) in [("Settings…", Some(platform::Tell::Settings)), ("Quit Hovirka", None)] {
            if menu_row(ui, title, false) {
                match tell {
                    Some(t) => platform::tell_running(t),
                    None => platform::quit_running(),
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Opens another window from the panel, which then has done its part.
    fn leave_for(&mut self, ui: &Ui, window: &str) {
        match open(window) {
            Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.problem = Some(e),
        }
    }

    /// An entry learnt from the correction, and buttons to add it. Nothing is added without a click.
    fn remember(&mut self, ui: &mut Ui, entry: String) {
        ui.add(egui::Label::new(format!("Remember: {entry}")).wrap());
        let known = self.s.words.contains(&entry);
        let mut cases = learn::forms(&entry);
        cases.retain(|e| !self.s.words.contains(e));
        ui.horizontal(|ui| {
            if known {
                quiet(ui, "In your words");
            } else if ui.button("Remember").clicked() {
                self.add_words(vec![entry]);
            }
            if !cases.is_empty() && ui.button("Add other cases").on_hover_text(cases.join("\n")).clicked() {
                self.add_words(cases);
            }
        });
    }

    fn add_words(&mut self, entries: Vec<String>) {
        self.s.words.extend(entries);
        self.words = self.s.words.join("\n");
    }

    /// The panel sits above the tray, at the bottom right, and goes away when it loses focus.
    fn place_panel(&mut self, ctx: &egui::Context, height: f32) {
        let (monitor, focused) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().focused));
        // Sized once its contents are known, and again when a suggestion appears.
        if self.frames == 2 || self.frames > 2 && (height - self.height).abs() > 0.5 {
            self.height = height;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(PANEL_WIDTH, height)));
            if let Some(m) = monitor {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(m.x - PANEL_WIDTH - 12.0, m.y - height - 60.0)));
            }
        }
        if self.frames == 2 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        match focused {
            Some(true) => self.was_focused = true,
            Some(false) if self.was_focused => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }
}

/// A row of the panel's menu, with a mark if there's something new behind it. True if clicked.
fn menu_row(ui: &mut Ui, title: &str, new: bool) -> bool {
    let c = colors(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 5.0, c.hover);
    }
    let text = ui.painter().text(pos2(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, title, FontId::proportional(14.0), c.text);
    if new {
        let mark = egui::Rect::from_min_size(pos2(text.right() + 8.0, r.center().y - 9.0), vec2(36.0, 18.0));
        ui.painter().rect_filled(mark, 9.0, ACCENT);
        ui.painter().text(mark.center(), egui::Align2::CENTER_CENTER, "New", FontId::new(11.0, bold()), Color32::WHITE);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    resp.clicked()
}

impl Window {
    /// The tour and the news are taller than a low screen, where they become as high as it allows and scroll.
    fn fit(&self, ctx: &egui::Context) {
        let (monitor, inner) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().inner_rect));
        let (Some(m), Some(inner)) = (monitor, inner) else { return };
        // The title bar and the taskbar.
        let room = m.y - 88.0;
        // Not just once: the window is put back to its first size as it first shows.
        if self.frames >= 2 && inner.height() > room + 1.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(inner.width(), room)));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2((m.x - inner.width()) / 2.0, 0.0)));
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.reread(); // before anything can change them
        let before = self.s.clone();
        // Seen once shown, however it was opened.
        if self.mode == Mode::News && self.s.has_news(NEWS) {
            self.s.seen = NEWS.into();
        }
        self.frames += 1;
        // The user gives permissions in the system's settings, and the running app may change things.
        if self.checked.elapsed() >= CHECK_EVERY {
            self.checked = Instant::now();
            self.permissions = platform::permissions();
        }
        ui.ctx().request_repaint_after(CHECK_EVERY);
        let page = Frame::new().fill(colors(ui).page);
        let mut height = 0.0;
        egui::CentralPanel::default().frame(page).show(ui, |ui| match self.mode {
            Mode::Panel => {
                let top = ui.cursor().top();
                Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    self.panel(ui)
                });
                height = ui.cursor().top() - top;
            }
            Mode::Tour | Mode::News => {
                if let Some(mut show) = self.show.take() {
                    show.draw(self, ui);
                    self.show = Some(show);
                }
            }
            mode => {
                let margin = Frame::new().inner_margin(Margin::symmetric(24, 18));
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    margin.show(ui, |ui| if mode == Mode::Setup { self.setup(ui) } else { self.settings(ui) })
                });
            }
        });
        if self.mode == Mode::Panel {
            self.place_panel(ui.ctx(), height);
        }
        if matches!(self.mode, Mode::Tour | Mode::News) {
            self.fit(ui.ctx());
        }
        if ui.input(|i| i.viewport().close_requested()) {
            match self.mode {
                Mode::Settings => self.keep_typed(),
                Mode::Tour => self.rename(), // a name may still be in its box
                _ => {}
            }
        }
        if self.s != before {
            self.problem = settings::set(self.s.clone()).err().map(|e| format!("Can't save the settings: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_words_become_settings() {
        let ctx = egui::Context::default();
        style(&ctx);
        // The panel's mode doesn't look for microphones.
        let mut w = Window::new(Mode::Panel);
        let enter = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let text = |t: &str| egui::Event::Text(t.into());
        for events in [vec![], vec![text("Hovirka")], vec![enter(true), enter(false)], vec![enter(true), enter(false)], vec![text("гітхаб = GitHub")]] {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(WORDS)));
            _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.settings(ui));
        }
        assert_eq!(w.words, "Hovirka\n\nгітхаб = GitHub"); // the empty line stays while typing
        assert_eq!(w.s.words, ["Hovirka", "гітхаб = GitHub"]);
    }

    #[test]
    fn a_word_added_elsewhere_stays() {
        let mut w = Window::new(Mode::Panel);
        w.words = "Hovirka\n".into();
        let mut s = w.s.clone();
        s.words = vec!["Hovirka".into()];
        w.take(s.clone());
        assert_eq!(w.words, "Hovirka\n"); // the line being started is kept
        s.words.push("GitHub".into());
        w.take(s);
        assert_eq!(w.words, "Hovirka\nGitHub");
    }

    #[test]
    fn a_correction_in_the_panel_suggests_words() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(Mode::Panel);
        (w.last, w.corrected) = ("Залий на гітхаб\nсьогодні".into(), "Залий на \nсьогодні".into());
        // As if the word were typed where one was taken out.
        let key = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let mut events = vec![key(egui::Key::Home, true)];
        events.extend(std::iter::repeat_n(key(egui::Key::ArrowUp, true), 2));
        events.extend([key(egui::Key::End, true), egui::Event::Text("GitHub".into())]);
        for events in [vec![], events] {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(LAST)));
            _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.panel(ui));
        }
        assert_eq!(w.corrected, "Залий на GitHub\nсьогодні");
        assert_eq!(w.suggested, ["гітхаб = GitHub"]);
        assert!(w.s.words.is_empty()); // nothing without a click
    }

    #[test]
    fn a_key_that_was_not_saved_stays_in_the_box() {
        // As if the store had answered: the real one is never asked here.
        let answered = |saved, r: Result<(), &str>| {
            let (tx, rx) = channel();
            _ = tx.send((saved, r.map_err(String::from)));
            let mut k = ApiKey { typed: "sk-ant-x".into(), waiting: Some(rx), ..ApiKey::default() };
            k.hear();
            (k.typed, k.saved, k.problem)
        };
        assert_eq!(answered(false, Err("locked")), ("sk-ant-x".into(), Some(false), Some("locked".into())));
        assert_eq!(answered(true, Ok(())), (String::new(), Some(true), None));
    }

    /// A window that draws the rewriting section. Never with `Mode::Settings`, which would ask the real store.
    fn window(s: Settings) -> (Window, egui::Context) {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(Mode::Panel);
        w.take(s);
        (w, ctx)
    }

    /// Draws it with these events, in the box with this id.
    fn draw(w: &mut Window, ctx: &egui::Context, focus: Option<egui::Id>, events: Vec<egui::Event>) {
        if let Some(id) = focus {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.rewriting(ui));
    }

    #[test]
    fn a_typed_key_stays_with_its_service() {
        let (mut w, ctx) = window(Settings { service: Service::Claude, ..settings::get() });
        let claude = egui::Id::unique(("key", "claude"));
        draw(&mut w, &ctx, Some(claude), vec![]);
        draw(&mut w, &ctx, Some(claude), vec![egui::Event::Text("sk-ant-x".into())]);
        // Switched while the store is still answering about the first.
        let (tx, rx) = channel();
        w.keys[0].waiting = Some(rx);
        w.s.service = Service::Gpt;
        draw(&mut w, &ctx, None, vec![]);
        assert_eq!((w.keys[0].typed.as_str(), w.keys[1].typed.as_str()), ("sk-ant-x", ""));
        _ = tx.send((false, Err("locked".into())));
        draw(&mut w, &ctx, None, vec![]);
        assert_eq!((w.keys[0].problem.as_deref(), w.keys[1].problem.as_deref()), (Some("locked"), None));
        assert_eq!(w.keys[0].typed, "sk-ant-x");
    }

    #[test]
    fn a_late_answer_about_another_server_is_not_shown() {
        let (mut w, _) = window(Settings { server: "localhost:1234".into(), model: "m".into(), ..settings::get() });
        let (tx, rx) = channel();
        w.trial = Some(Trial { of: w.server(), waiting: Some(rx), result: None });
        w.hear_answers();
        assert!(w.trial.is_some());
        w.model = "other".into();
        w.hear_answers();
        assert!(w.trial.is_none() && tx.send(Ok(())).is_err());
    }

    #[test]
    fn a_server_is_saved_once_typing_is_done() {
        let (mut w, ctx) = window(Settings { service: Service::Server, server: String::new(), ..settings::get() });
        let address = egui::Id::unique("Address");
        draw(&mut w, &ctx, Some(address), vec![]);
        draw(&mut w, &ctx, Some(address), vec![egui::Event::Text("localhost:1234".into())]);
        assert_eq!((w.address.as_str(), w.s.server.as_str()), ("localhost:1234", ""));
        // What is saved elsewhere meanwhile doesn't take the typed away.
        w.take(Settings { live: !w.s.live, ..w.s.clone() });
        assert_eq!(w.address, "localhost:1234");
        let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        draw(&mut w, &ctx, Some(address), vec![enter]);
        assert_eq!(w.s.server, "localhost:1234");
        w.take(Settings { server: "http://pc.local/v1".into(), ..w.s.clone() });
        assert_eq!(w.address, "http://pc.local/v1");
    }

    #[test]
    fn another_name_forgets_what_was_heard() {
        let (mut w, _) = window(Settings { name: "Jarvis".into(), heard: vec!["en=Jarvis".into()], ..settings::get() });
        w.name = " jarvis ".into();
        w.rename();
        assert_eq!((w.s.name.as_str(), w.s.heard.len()), ("jarvis", 1));
        // A late answer for the old name is dropped with it.
        let (tx, rx) = channel();
        w.listening = Some(Listening { lang: "en".into(), waiting: rx });
        w.name = "Max".into();
        w.rename();
        assert!(w.s.heard.is_empty() && tx.send(Ok("Jarvis".into())).is_err());
        w.name = "HOVIRKA".into();
        w.rename();
        assert_eq!((w.s.name.as_str(), w.name.as_str()), ("", ""));
    }

    #[test]
    fn what_was_heard_is_remembered() {
        let (mut w, ctx) = window(Settings { name: "Jarvis".into(), heard: Vec::new(), ..settings::get() });
        for r in [Ok("Jarvis".to_string()), Err("Microphone: none found".to_string())] {
            let (tx, rx) = channel();
            w.listening = Some(Listening { lang: "en".into(), waiting: rx });
            _ = tx.send(r);
            draw(&mut w, &ctx, None, vec![]);
            assert!(w.listening.is_none());
        }
        assert_eq!(w.s.heard, ["en=Jarvis"]);
        assert_eq!(w.unheard, Some(("en".into(), "Microphone: none found".into())));
    }

    #[test]
    fn a_wrong_server_is_said_once_something_is_typed() {
        let of = |address: &str, model: &str| server_problem(&Target { service: Service::Server, address: address.into(), model: model.into() });
        assert_eq!(of("", ""), None);
        assert_eq!(of("http://example.com", "").unwrap(), "Use https://, as http is only for your own network");
        assert_eq!(of("localhost:1234", "").unwrap(), "No model is named for your server");
        assert_eq!(of("localhost:1234", "m"), None);
    }

    #[test]
    fn the_undo_key_is_not_given_to_a_language() {
        let s = Settings { binds: vec![Bind { key: 0, lang: "en".into() }], undo_key: Some(1), ..settings::get() };
        assert_eq!(free_key(&s), Some(2));
    }
}
