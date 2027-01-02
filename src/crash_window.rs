//! The window after a crash, on Windows and Linux: what happened, the report, and starting again. See `crash`.

use std::time::{Duration, Instant};

use eframe::egui::{self, Align, FontId, Frame, Layout, Margin, RichText, Stroke, Ui, ViewportCommand, vec2};

use crate::crash::{self, Crash, Ended};
use crate::settings;
use crate::settings_window::{accent_button, apply_look, bold, browse, card, colors, link, mark, quiet, style};
use crate::tr::{fill, tr};

const WIDTH: f32 = 560.0;

pub struct CrashWindow {
    crash: Crash,
    /// Whether the report is open.
    open: bool,
    copied: Option<Instant>,
    problem: String,
    /// The window's height, which is that of what it shows, and how many frames were drawn.
    height: f32,
    frames: u32,
    /// Opens the page; another one in tests.
    pub browse: fn(&str) -> Result<(), String>,
}

impl CrashWindow {
    pub fn new(crash: Crash) -> CrashWindow {
        CrashWindow { crash, open: false, copied: None, problem: String::new(), height: 0.0, frames: 0, browse }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        let shown = Frame::new().inner_margin(Margin { left: 24, right: 24, top: 18, bottom: 24 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 16.0;
            self.contents(ui);
        });
        let height = shown.response.rect.height().ceil();
        // Not just once: the window is put back to its first size as it first shows.
        if self.frames >= 2 && (height - self.height).abs() > 0.5 {
            self.height = height;
            ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(vec2(WIDTH, height)));
        }
        if self.frames < 3 {
            self.frames += 1;
            ui.ctx().request_repaint();
        }
    }

    fn contents(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        ui.horizontal_top(|ui| {
            mark(ui, 44.0);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(RichText::new(self.crash.ended.title()).font(FontId::new(18.0, bold())));
                ui.label(RichText::new(self.crash.ended.about()).color(c.quiet));
            });
        });
        card(ui, |ui| {
            ui.add_space(6.0);
            ui.label(RichText::new(tr("Help fix it")).heading());
            ui.add_space(3.0);
            quiet(ui, tr("A ready message opens on GitHub. You see all of it, and send it yourself. It needs a GitHub account, and everyone can see the message."));
            ui.add_space(6.0);
        });
        if self.open {
            self.report(ui);
        } else if link(ui, tr("Show the report")).clicked() {
            self.open = true;
        }
        if !self.problem.is_empty() {
            ui.label(RichText::new(&self.problem).color(c.bad));
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if ui.button(tr("Report on GitHub…")).clicked() {
                self.problem = (self.browse)(&self.crash.address).err().unwrap_or_default();
            }
            if self.open {
                self.copy(ui);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.finish(ui));
        });
    }

    fn report(&self, ui: &mut Ui) {
        let c = colors(ui);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(tr("What the report has")).heading());
            Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin::symmetric(14, 12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| ui.label(RichText::new(&self.crash.text).monospace().size(12.5)));
            });
            quiet(ui, tr("What you said, your words, names and keys aren’t in the report."));
        });
    }

    fn copy(&mut self, ui: &mut Ui) {
        const LONG: Duration = Duration::from_secs(2);
        let copied = self.copied.is_some_and(|c| c.elapsed() < LONG);
        if ui.button(if copied { tr("Copied") } else { tr("Copy the report") }).clicked() {
            ui.ctx().copy_text(self.crash.text.clone());
            self.copied = Some(Instant::now());
            ui.ctx().request_repaint_after(LONG);
        }
    }

    /// Starts the app again; after a window there is nothing to start.
    fn finish(&mut self, ui: &mut Ui) {
        let window = self.crash.ended == Ended::Window;
        if !accent_button(ui, if window { tr("Close") } else { tr("Start again") }, true).clicked() {
            return;
        }
        match if window { Ok(()) } else { crash::start_again() } {
            Ok(()) => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
            Err(e) => self.problem = fill("Can't start: {error}", &[("error", &e)]),
        }
    }
}

impl eframe::App for CrashWindow {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let page = Frame::new().fill(colors(ui).page).inner_margin(Margin::ZERO);
        egui::CentralPanel::default().frame(page).show(ui, |ui| self.draw(ui));
    }
}

pub fn run(ended: &str) -> Result<(), String> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../res/icon.png")).map_err(|e| e.to_string())?;
    let viewport = egui::ViewportBuilder::default().with_inner_size([WIDTH, 320.0]).with_resizable(false).with_maximize_button(false).with_icon(icon).with_app_id("hovirka").with_title("Hovirka"); // not translated
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let crash = Crash::new(ended);
    eframe::run_native("Hovirka crash", options, Box::new(move |cc| { // not translated
        style(&cc.egui_ctx);
        apply_look(&cc.egui_ctx, &settings::get().look);
        Ok(Box::new(CrashWindow::new(crash)))
    }))
    .map_err(|e| e.to_string())
}
