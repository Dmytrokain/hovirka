//! The languages and their keys: in the settings and the setup, and what's downloaded for them.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Align, Layout, PopupCloseBehavior, RichText, ScrollArea, Sense, Ui, vec2};

use super::*;
use crate::keys::Bind;
use crate::langs::{self, Model};
use crate::models;
use crate::settings::Slot;
use crate::tr::{fill, tr};

/// Where a name stands in its alphabet: Ukrainian's і, є, ї and ґ aren't where their codes are.
fn order(name: &str) -> Vec<u32> {
    const ALPHABET: &str = "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя";
    let letters = name.to_lowercase();
    let letters = letters.chars().filter(|c| *c != '’');
    letters.map(|c| ALPHABET.chars().position(|a| a == c).map_or(c as u32, |i| 'а' as u32 + i as u32)).collect()
}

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
            ui.label(RichText::new(tr("Ready")).size(12.5).color(c.quiet));
            dot(ui, c.good);
            return;
        }
        let Some(d) = self.downloads.get(m.name).cloned() else {
            if download && self.real {
                self.start_download(m, ui.ctx());
            } else {
                quiet(ui, tr("Not downloaded"));
            }
            return;
        };
        let result = d.result.lock().unwrap().clone();
        match result {
            Some(Err(e)) => {
                if ui.button(tr("Try again")).on_hover_text(&e).clicked() {
                    self.start_download(m, ui.ctx());
                }
                ui.label(RichText::new(tr("Failed")).size(12.5).color(c.bad)).on_hover_text(e);
            }
            // Deleted while the window was open.
            Some(Ok(())) => _ = self.downloads.remove(m.name),
            None => {
                let part = (d.bytes.load(Relaxed) as f32 / m.bytes as f32).min(1.0);
                quiet(ui, &format!("{:.0}%", part * 100.0));
                let (bar, r) = ui.allocate_exact_size(vec2(64.0, 4.0), Sense::hover());
                ui.painter().rect_filled(bar, 2.0, c.line);
                ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * part), 2.0, accent(ui));
                r.on_hover_text(fill("Downloading {size} MB, once", &[("size", &(m.bytes / 1_000_000).to_string())]));
            }
        }
    }

    /// A list with a search box, to add a language. Returns the one clicked.
    pub(super) fn language_list(&mut self, ui: &mut Ui) -> Option<&'static str> {
        compact(ui);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(tr("Search"))).request_focus();
        let search = self.search.to_lowercase();
        let mut clicked = None;
        ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            // Found by either name, and listed in the order of the one shown.
            let mut found: Vec<_> = self.langs.iter().map(|&(code, name)| (code, name, tr(name))).collect();
            found.retain(|l| l.1.to_lowercase().contains(&search) || l.2.to_lowercase().contains(&search));
            found.sort_by_cached_key(|l| order(l.2));
            for (code, _, name) in found {
                // A language that already has a key can't be added again.
                if self.s.binds.iter().any(|b| b.lang == code) {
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

    /// The chosen languages, each with its status, its key and a way to remove it; then a way to add one.
    pub(super) fn languages(&mut self, ui: &mut Ui) {
        let wanted = self.wanted();
        let mut remove = None;
        card(ui, |ui| {
            if wanted.is_empty() {
                row(ui, |ui| _ = quiet(ui, tr("No language yet. Add one to start.")));
                line(ui);
            }
            for (i, model) in wanted.into_iter().enumerate() {
                // Removed or replaced elsewhere during this frame.
                let Some(lang) = self.s.binds.get(i).map(|b| b.lang.clone()) else { break };
                row(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cross(ui).on_hover_text(tr("Remove this language")).clicked() {
                            remove = Some(i);
                        }
                        self.key_button(ui, Slot::Lang(i));
                        self.reset_link(ui, Slot::Lang(i));
                        // The setup waits for them all, so there it says that one is ready too.
                        if let Some(m) = model.filter(|m| self.mode == Mode::Setup || models::find(m).is_none()) {
                            self.status(ui, m, true);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(tr(langs::name(&lang).unwrap_or("?"))).truncate());
                        });
                    });
                });
                self.key_note(ui, Slot::Lang(i));
                line(ui);
            }
            row(ui, |ui| self.add_button(ui));
        });
        if let Some(i) = remove {
            self.s.binds.remove(i);
            // What was being chosen or said is about places that have moved.
            (self.choosing, self.note) = (None, None);
        }
    }

    pub(super) fn languages_tab(&mut self, ui: &mut Ui) {
        section(ui, tr("Languages and their keys"));
        self.languages(ui);
        caption(ui, tr("Click a key, then press the one you want, or several together, such as Ctrl + Alt + Space. Esc cancels."));
        caption(ui, tr("Hold a language’s key, or all keys of its combination, while you speak. Hands-free: tap them twice."));
        section(ui, tr("Undo key"));
        card(ui, |ui| {
            row(ui, |ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.key_button(ui, Slot::Undo);
                    self.reset_link(ui, Slot::Undo);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(tr("Take back what was just dictated")).truncate());
                    });
                });
            });
            self.key_note(ui, Slot::Undo);
        });
        caption(ui, tr("One press takes the last text back."));
        self.storage(ui);
    }

    /// The downloads that no language of the user's needs, to delete.
    fn storage(&mut self, ui: &mut Ui) {
        if self.unused().is_empty() {
            return;
        }
        section(ui, tr("Storage"));
        card(ui, |ui| {
            row(ui, |ui| {
                ui.label(tr("Languages you no longer use"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.delete_button(ui));
            });
        });
    }

    fn unused(&self) -> Vec<&'static Model> {
        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        models::unused(&used)
    }

    /// Deletes them all. False if there are none.
    pub(super) fn delete_button(&mut self, ui: &mut Ui) -> bool {
        let unused = self.unused();
        if unused.is_empty() {
            return false;
        }
        let many = if unused.len() == 1 { "Delete {count} download" } else { "Delete {count} downloads" };
        if ui.button(fill(many, &[("count", &unused.len().to_string())])).clicked() && self.real {
            for m in unused {
                if let Err(e) = models::delete(m) {
                    self.problem = Some(fill("Can't delete a model: {error}", &[("error", &e.to_string())]));
                }
            }
        }
        true
    }

    pub(super) fn add_button(&mut self, ui: &mut Ui) {
        let free = self.s.free_key();
        let c = colors(ui);
        let text = RichText::new(tr("+  Add a language")).color(accent_text(ui));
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
            ui.label(RichText::new(tr("94 languages · 30 to 40 MB each")).size(12.0).color(c.quiet));
        });
    }
}
