//! The languages and their keys: in the settings and the setup, and what's downloaded for them.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Align, ComboBox, Layout, PopupCloseBehavior, RichText, ScrollArea, Sense, Ui, vec2};

use super::*;
use crate::keys::{Bind, Hotkey};
use crate::langs::{self, Model};
use crate::models;

// ---- Downloads ----

#[derive(Default)]
pub(super) struct Download {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}

impl Window {
    pub(crate) fn wanted(&self) -> Vec<Option<&'static Model>> {
        langs::models_for(&self.s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>())
    }

    pub(super) fn all_ready(&self) -> bool {
        let w = self.wanted();
        !w.is_empty() && w.iter().all(|m| m.is_some_and(|m| models::find(m).is_some()))
    }

    pub(super) fn start_download(&mut self, m: &'static Model, ctx: &egui::Context) {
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
    pub(super) fn language_list(&mut self, ui: &mut Ui) -> Option<&'static str> {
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

    pub(super) fn key_box(&mut self, ui: &mut Ui, row: usize) {
        let old = self.s.binds[row].key;
        let mut key = old;
        ComboBox::from_id_salt(("key", row)).width(140.0).selected_text(key.name()).show_ui(ui, |ui| {
            compact(ui);
            for h in Hotkey::firsts() {
                // The undo key can't also dictate.
                ui.add_enabled_ui(self.s.undo_key != Some(h), |ui| ui.selectable_value(&mut key, h, h.name()));
            }
        });
        // One key can't mean two languages: they swap.
        if key != old {
            self.s.binds.iter_mut().filter(|b| b.key == key).for_each(|b| b.key = old);
            self.s.binds[row].key = key;
        }
    }

    /// The chosen languages, each with its status, its key and a way to remove it; then a way to add one.
    pub(super) fn languages(&mut self, ui: &mut Ui) {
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

    pub(super) fn add_button(&mut self, ui: &mut Ui) {
        let free = self.s.free_key();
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
}
