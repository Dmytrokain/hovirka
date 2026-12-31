//! The app's windows on Windows and Linux, each a process of its own: the settings (`--settings`), the first-run
//! setup (`--setup`) and the small panel by the tray icon (`--panel`). macOS has native ones instead.
//! Every change is saved at once; the running app picks it up. Models are downloaded here.

mod ai;
mod dictation;
mod help;
mod languages;
mod news;
mod page;
mod panel;
mod setup;
mod widgets;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Frame, Margin, ScrollArea, Ui, pos2, vec2};

use ai::{ApiKey, Listening, Trial};
use languages::Download;
use panel::PANEL_WIDTH;
pub(crate) use widgets::*;

use crate::cloud::Service;
use crate::langs;
use crate::platform::{Access, NEWS_TITLE, Permission, SETTINGS_TITLE, TOUR_TITLE};
use crate::settings::{self, NEWS, Settings};
use crate::tour_window::Show;
use crate::{audio, platform, words};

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
const CHECK_EVERY: Duration = Duration::from_secs(1);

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
    use crate::keys::{Bind, Hotkey};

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
    fn the_undo_key_is_not_given_to_a_language() {
        let s = Settings { binds: vec![Bind { key: Hotkey::first(0).unwrap(), lang: "en".into() }], undo_key: Hotkey::first(1), ..settings::get() };
        assert_eq!(s.free_key(), Hotkey::first(2));
    }
}
