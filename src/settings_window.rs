//! The settings window: a process of its own (`--settings`), the same on every system.
//! Every change is saved at once; the running app picks it up. Models are downloaded here.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Align, Color32, ComboBox, Layout, PopupCloseBehavior, RichText, ScrollArea, Ui};

use crate::keys::{Bind, HOTKEYS};
use crate::langs::{self, Model};
use crate::platform::SETTINGS_TITLE;
use crate::settings::{self, Settings};
use crate::{audio, models, platform};

pub fn run() -> Result<(), String> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../res/icon.png")).map_err(|e| e.to_string())?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([560.0, 520.0]).with_min_inner_size([480.0, 360.0]).with_icon(icon).with_app_id("tinyasr-dictate"),
        ..Default::default()
    };
    eframe::run_native(SETTINGS_TITLE, options, Box::new(|cc| {
        cc.egui_ctx.set_zoom_factor(1.1);
        Ok(Box::new(Window::new()))
    }))
    .map_err(|e| e.to_string())
}

#[derive(Default)]
struct Download {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}

struct Window {
    s: Settings,
    mics: Vec<(String, String)>,
    langs: Vec<(&'static str, &'static str)>,
    search: String,
    autostart: bool,
    downloads: HashMap<&'static str, Arc<Download>>,
    problem: Option<String>,
}

impl Window {
    fn new() -> Window {
        Window {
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
        let green = if ui.visuals().dark_mode { Color32::LIGHT_GREEN } else { Color32::DARK_GREEN };
        if models::find(m).is_some() {
            ui.colored_label(green, "Ready");
            return;
        }
        let Some(d) = self.downloads.get(m.name).cloned() else {
            self.start_download(m, ui.ctx());
            return;
        };
        let result = d.result.lock().unwrap().clone();
        match result {
            Some(Err(e)) => {
                if ui.button("Try again").clicked() {
                    self.start_download(m, ui.ctx());
                }
                ui.colored_label(ui.visuals().error_fg_color, "Not downloaded").on_hover_text(e);
            }
            // Deleted while the window was open.
            Some(Ok(())) => _ = self.downloads.remove(m.name),
            None => _ = ui.label(format!("Downloading… {}%", (d.bytes.load(Relaxed) * 100 / m.bytes).min(100))),
        }
    }

    fn language_box(&mut self, ui: &mut Ui, row: usize) {
        let current = langs::name(&self.s.binds[row].lang).unwrap_or("?");
        let combo = ComboBox::from_id_salt(("language", row)).width(210.0).selected_text(current).close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        combo.show_ui(ui, |ui| {
            let edit = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search"));
            edit.request_focus();
            let search = self.search.to_lowercase();
            ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for (code, name) in &self.langs {
                    if name.to_lowercase().contains(&search) && ui.selectable_label(self.s.binds[row].lang == *code, *name).clicked() {
                        self.s.binds[row].lang = code.to_string();
                        self.search.clear();
                        ui.close();
                    }
                }
            });
        });
    }

    fn key_box(&mut self, ui: &mut Ui, row: usize) {
        let old = self.s.binds[row].key;
        let mut key = old;
        ComboBox::from_id_salt(("key", row)).width(110.0).selected_text(HOTKEYS[key].name).show_ui(ui, |ui| {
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
                self.language_box(ui, row);
                ui.label("hold");
                self.key_box(ui, row);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Remove").clicked() {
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
        let free = (0..HOTKEYS.len()).find(|k| self.s.binds.iter().all(|b| b.key != *k));
        if let Some(key) = free {
            if ui.button("Add a language").clicked() {
                let lang = self.langs.iter().map(|l| l.0).find(|l| self.s.binds.iter().all(|b| b.lang != *l)).unwrap_or("en");
                // English first, if it isn't there yet.
                let lang = if self.s.binds.iter().all(|b| b.lang != "en") { "en" } else { lang };
                self.s.binds.push(Bind { key, lang: lang.into() });
            }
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
            ComboBox::from_id_salt("microphone").width(320.0).selected_text(name).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.s.mic, None, DEFAULT);
                for (id, name) in &self.mics {
                    ui.selectable_value(&mut self.s.mic, Some(id.clone()), name);
                }
            });
        });
    }

    fn storage(&mut self, ui: &mut Ui) {
        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        let unused = models::unused(&used);
        if !unused.is_empty() && ui.button(format!("Delete downloaded languages you don't use ({})", unused.len())).clicked() {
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
        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.label("Click into any text field, hold a key, speak, then release. Your words are typed at the cursor. Speech is recognized on this computer; only the languages you choose are downloaded, once.");
                ui.add_space(4.0);
                ui.label(RichText::new("Languages").heading());
                self.languages(ui);
                ui.add_space(8.0);
                ui.label(RichText::new("Options").heading());
                self.microphone(ui);
                ui.checkbox(&mut self.s.live, "Show the words on screen while I speak");
                if ui.checkbox(&mut self.autostart, "Start when I sign in").changed() {
                    if let Err(e) = platform::set_autostart(self.autostart) {
                        self.problem = Some(format!("Can't change the startup setting: {e}"));
                        self.autostart = platform::autostart();
                    }
                }
                self.storage(ui);
                if let Some(p) = &self.problem {
                    ui.colored_label(ui.visuals().error_fg_color, p);
                }
                ui.weak("Changes are saved right away.");
            });
        });
        if self.s != before {
            self.problem = settings::set(self.s.clone()).err().map(|e| format!("Can't save the settings: {e}"));
        }
    }
}
