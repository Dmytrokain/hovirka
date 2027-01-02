//! Rewriting with AI: the service and its key, a server of the user's own, and the app's name.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::{self, Align, Layout, RichText, Ui};

use super::*;
use crate::cloud::{self, Service, Target};
use crate::text::{ask, sentence};
use crate::tr::{fill, tr};
use crate::{api_key, hear, langs, models};

// ---- The keys ----

/// What the window knows of one service's key in the system's store. The store can be slow, or ask the user first, so every
/// read and change of it is on a thread of its own, never one in each frame.
#[derive(Default)]
pub(super) struct ApiKey {
    /// As typed, until it's saved.
    pub(super) typed: String,
    /// Whether one is kept; None until the store has answered.
    pub(super) saved: Option<bool>,
    /// The address that is about, for the user's own server.
    origin: Option<String>,
    /// The box for another one is open, though one is kept.
    changing: bool,
    /// The answer on its way.
    waiting: Option<Receiver<(bool, Result<(), String>)>>,
    problem: Option<String>,
}

impl ApiKey {
    /// Saves or removes the key, if asked, then looks whether there is one.
    fn ask_store(&mut self, of: Target, change: Option<Option<String>>, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.waiting = Some(rx);
        (self.problem, self.changing, self.origin) = (None, false, of.origin());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = change.map_or(Ok(()), |v| api_key::save(&of, v.as_deref()));
            _ = tx.send((api_key::read(&of).is_some(), r));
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
            // What was typed is still there to try again.
            Err(e) => (self.problem, self.changing) = (Some(e), !self.typed.is_empty()),
        }
    }
}

// ---- The server's test and the name ----

/// One "Test" of the user's own server. Dropped once what was tried changes, so a late answer has nowhere to go.
pub(super) struct Trial {
    of: Target,
    waiting: Option<Receiver<Result<(), String>>>,
    result: Option<Result<(), String>>,
}

/// The name being listened for in one language.
pub(super) struct Listening {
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

impl Window {
    // ---- Rewriting ----

    /// The server as it's typed now.
    pub(super) fn server(&self) -> Target {
        Target { service: Service::Server, address: tidy(&self.address), model: tidy(&self.model) }
    }

    /// Takes in what the threads found meanwhile.
    pub(super) fn hear_answers(&mut self) {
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
            Err(TryRecvError::Disconnected) => Err(tr("Couldn't listen. Please try again").into()),
        };
        let lang = l.lang.clone();
        self.listening = None;
        match r {
            Ok(name) => hear::remember(&mut self.s.heard, &lang, &name),
            Err(e) => self.unheard = Some((lang, e)),
        }
    }

    pub(super) fn start_test(&mut self, ctx: &egui::Context) {
        let to = self.server();
        let typed = self.keys[Service::Server as usize].typed.trim().to_string();
        let (tx, rx) = channel();
        self.trial = Some(Trial { of: to.clone(), waiting: Some(rx), result: None });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // One that is still being saved is still in the box.
            let key = if typed.is_empty() { api_key::read(&to) } else { Some(typed) };
            _ = tx.send(cloud::test(&to, key.as_deref()));
            ctx.request_repaint();
        });
    }

    pub(super) fn listen(&mut self, lang: &str, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.listening = Some(Listening { lang: lang.into(), waiting: rx });
        self.unheard = None;
        let (lang, ctx) = (lang.to_string(), ctx.clone());
        std::thread::spawn(move || {
            _ = tx.send(hear::once(&lang));
            ctx.request_repaint();
        });
    }

    pub(super) fn ai_tab(&mut self, ui: &mut Ui) {
        self.rewriting(ui);
        self.styles_section(ui);
    }

    pub(super) fn rewriting(&mut self, ui: &mut Ui) {
        self.hear_answers();
        let c = colors(ui);
        let service = self.s.service;
        let of = Target::of(&self.s);
        let key = &mut self.keys[service as usize];
        // Another address has another key.
        if key.waiting.is_none() && key.origin != of.origin() {
            key.saved = None;
        }
        // The store is asked only about the service on screen, and only by the real window: it may ask the user first.
        if self.real && self.mode == Mode::Settings && key.saved.is_none() && key.waiting.is_none() {
            key.ask_store(of, None, ui.ctx());
        }
        let server = service == Service::Server;
        section(ui, tr("Rewriting"));
        card(ui, |ui| {
            row(ui, |ui| {
                mark(ui, 24.0);
                ui.label(RichText::new(format!("Hovirka + {}", tr(service.who()))).family(bold())); // not translated
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| _ = switch(ui, &mut self.s.cloud, tr("Rewrite with AI")));
            });
            note_below(ui, tr("End what you dictate with “Hovirka, make it friendlier”, or shorter, or in English. Everything else you dictate stays on this computer."));
            line(ui);
            row(ui, |ui| {
                let names = [
                    "Claude", // not translated
                    "GPT",    // not translated
                    tr("Other server"),
                ];
                if let Some(i) = segments(ui, &names, service as usize) {
                    self.s.service = Service::ALL[i];
                }
            });
            line(ui);
            if server {
                for (label, text, hint, kept) in [
                    ("Address", &mut self.address, "http://localhost:11434/v1", &mut self.s.server),
                    ("Model", &mut self.model, "llama3.2", &mut self.s.model),
                ] {
                    row(ui, |ui| {
                        ui.label(tr(label));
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
            caption(ui, tr("Say the name once in each of your languages, and Hovirka learns how it’s heard."));
        }
        match self.s.service {
            Service::Claude => caption(ui, tr("The text of that dictation goes to Anthropic, with your API key and at your cost. Get a key at platform.claude.com.")),
            Service::Gpt => caption(ui, tr("The text of that dictation goes to OpenAI, with your API key and at your cost. Get a key at platform.openai.com.")),
            Service::Server => {
                let to = if self.server().stays_here() {
                    "This address is on your computer, so the text stays there."
                } else if self.server().unencrypted() {
                    "The text of that dictation goes to the server at this address, and the key too, but not encrypted: others in the same network could read them. If your server can, use https://."
                } else {
                    "The text of that dictation goes to the server at this address."
                };
                caption(ui, &fill("For any server that understands OpenAI’s format, such as Ollama. {where}", &[("where", tr(to))]));
            }
        }
        caption(ui, tr("The same service makes summaries of conversations and tidies up their text, only when you ask. The switch above doesn’t affect that."));
    }

    pub(super) fn key_row(&mut self, ui: &mut Ui, service: Service) {
        let c = colors(ui);
        let server = service == Service::Server;
        let of = Target { service, ..Target::of(&self.s) };
        let key = &mut self.keys[service as usize];
        let trial = &mut self.trial;
        let real = self.real;
        row(ui, |ui| {
            ui.label(tr("API key"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let free = key.waiting.is_none();
                if key.saved == Some(true) && !key.changing {
                    if ui.add_enabled(free, egui::Button::new(tr("Change…"))).clicked() {
                        key.changing = true;
                    }
                    ui.label(RichText::new(tr("Saved")).size(12.5).color(c.quiet));
                    dot(ui, c.good);
                    return;
                }
                if key.changing && ui.add_enabled(free, egui::Button::new(tr("Remove"))).clicked() && real {
                    key.ask_store(of.clone(), Some(None), ui.ctx());
                    if server {
                        *trial = None;
                    }
                }
                let typed = key.typed.trim().to_string();
                // A server may need no key, so there's nothing to save until one is typed.
                let button = !server || !typed.is_empty();
                let save = button && accent_button(ui, tr("Save"), free && !typed.is_empty()).clicked();
                let (hint, width) = match service {
                    Service::Claude => ("sk-ant-…", 260.0),
                    Service::Gpt => ("sk-…", 260.0),
                    Service::Server => (tr("Only if the server asks for one"), if button { 200.0 } else { 260.0 }),
                };
                let width: f32 = if key.changing { f32::min(width, 190.0) } else { width };
                // A box of its own for each, with its own undo history.
                let r = ui.add(field(&mut key.typed, hint, width).password(true).id(egui::Id::unique(("key", service.id()))));
                if server && r.changed() {
                    *trial = None;
                }
                // The server's has no button until something is typed, so leaving the box saves it too.
                let done = r.lost_focus() && (server || ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if (save || done) && free && real && !typed.is_empty() {
                    key.ask_store(of, Some(Some(typed)), ui.ctx());
                }
            });
        });
    }

    pub(super) fn test_row(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let to = self.server();
        let testing = self.trial.as_ref().is_some_and(|t| t.waiting.is_some());
        let result = self.trial.as_ref().and_then(|t| t.result.clone());
        row(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add_enabled(!testing && to.url().is_ok(), egui::Button::new(tr("Test"))).clicked() && self.real {
                    self.start_test(ui.ctx());
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if testing {
                        quiet(ui, tr("Testing…"));
                    } else if result == Some(Ok(())) {
                        dot(ui, c.good);
                        quiet(ui, tr("It answers"));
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
    pub(super) fn askable(&self) -> Vec<String> {
        let binds = self.s.binds.iter().zip(self.s.models());
        binds.filter(|(b, m)| !ask::names(&b.lang).is_empty() && m.is_some_and(|m| models::find(m).is_some())).map(|(b, _)| b.lang.clone()).collect()
    }

    /// The app's name, and how it's heard in each language.
    pub(super) fn name_rows(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        row(ui, |ui| {
            ui.label(tr("Its name"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.add(field(&mut self.name, "Hovirka", 150.0).id(egui::Id::unique("name"))).lost_focus() { // not translated
                    self.rename();
                }
            });
        });
        let letters = self.s.name.chars().filter(|c| c.is_alphanumeric()).count();
        if (1..3).contains(&letters) {
            note_below(ui, tr("At least three letters, so that it isn’t heard by chance."));
        } else {
            note_below(ui, tr("What you call it when you ask. “Hovirka” always works too."));
        }
        if letters < 3 {
            return;
        }
        for lang in self.askable() {
            let heard = self.s.heard.iter().filter_map(|h| h.split_once('=')).find(|h| h.0 == lang).map(|h| h.1.to_string());
            line(ui);
            row(ui, |ui| {
                ui.label(tr(langs::name(&lang).unwrap_or("?")));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.listening.as_ref().is_some_and(|l| l.lang == lang) {
                        quiet(ui, tr("Listening…"));
                        return;
                    }
                    // There is one microphone, so one at a time.
                    if ui.add_enabled(self.listening.is_none(), egui::Button::new(tr("Say it"))).clicked() && self.real {
                        self.listen(&lang, ui.ctx());
                    }
                    if let Some(name) = &heard {
                        quiet(ui, &fill("Heard “{name}”", &[("name", name)]));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{self, Settings};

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

}
