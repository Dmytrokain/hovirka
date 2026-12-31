//! The microphone in the windows: which one to hear through, and a check of how it hears. It's open only from a click on
//! the button until the next one, until its row is no longer drawn, or for 20 seconds.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, ComboBox, Layout, RichText, Sense, Ui, pos2, vec2};

use super::*;
use crate::meter::{Heard, Judge, Meter};
use crate::tr::tr;

/// So that a window left open doesn't keep listening.
const LIMIT: Duration = Duration::from_secs(20);
/// The parts of the loudness bar.
const PARTS: usize = 16;

#[derive(Default)]
pub(super) struct Mic {
    on: Option<On>,
    /// What the check has said; None before one.
    pub(super) heard: Option<Heard>,
    problem: Option<String>,
    /// Whether the check's row was drawn in the last frame.
    drawn: bool,
}

/// A check that is going on. Dropping it closes the microphone.
struct On {
    /// `Settings::mic` as it was opened.
    mic: Option<String>,
    since: Instant,
    last: Instant,
    /// 0 to 1, as bits.
    level: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    /// Whether it opened, or why not; None once that is known, and in a test, which opens nothing.
    opening: Option<Receiver<Result<(), String>>>,
    open: bool,
    judge: Judge,
}

impl Drop for On {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

/// Keeps the microphone on a thread of its own, as opening it may take a while.
fn listen(mic: Option<String>, level: Arc<AtomicU32>, stop: Arc<AtomicBool>, ctx: egui::Context) -> Receiver<Result<(), String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let meter = Meter::open(mic.as_deref());
        _ = tx.send(meter.as_ref().map(|_| ()).map_err(Clone::clone));
        ctx.request_repaint();
        let Ok(meter) = meter else { return };
        // The time limit holds also if the window draws no more.
        let since = Instant::now();
        while !stop.load(Relaxed) && since.elapsed() < LIMIT {
            level.store(meter.level().to_bits(), Relaxed);
            ctx.request_repaint();
            std::thread::sleep(Duration::from_millis(40));
        }
    });
    rx
}

impl Window {
    /// Before anything is drawn: closes the microphone if its row is gone, as after another section is opened, or if it
    /// has been open long enough.
    pub(super) fn follow_mic(&mut self) {
        if !std::mem::take(&mut self.mic.drawn) {
            self.mic = Mic::default();
        } else if self.mic.on.as_ref().is_some_and(|on| on.since.elapsed() >= LIMIT) {
            self.mic.on = None;
        }
    }

    fn start_mic(&mut self, ctx: &egui::Context) {
        let (level, stop) = (Arc::<AtomicU32>::default(), Arc::<AtomicBool>::default());
        let mic = self.s.mic.clone();
        let opening = self.real.then(|| listen(mic.clone(), level.clone(), stop.clone(), ctx.clone()));
        let now = Instant::now();
        (self.mic.heard, self.mic.problem) = (Some(Heard::Waiting), None);
        self.mic.on = Some(On { mic, since: now, last: now, level, stop, opening, open: false, judge: Judge::default() });
    }

    /// Takes in what the microphone heard since the last frame; the loudness now.
    fn hear_mic(&mut self) -> f32 {
        let Some(on) = &mut self.mic.on else { return 0.0 };
        match on.opening.as_ref().and_then(|o| o.try_recv().ok()) {
            Some(Ok(())) => (on.opening, on.open, on.last) = (None, true, Instant::now()),
            Some(Err(e)) => {
                (self.mic.problem, self.mic.heard, self.mic.on) = (Some(e), None, None);
                return 0.0;
            }
            None => {}
        }
        if !on.open {
            return 0.0;
        }
        let (level, now) = (f32::from_bits(on.level.load(Relaxed)), Instant::now());
        self.mic.heard = Some(on.judge.push(level, (now - on.last).as_secs_f32()));
        on.last = now;
        level
    }

    /// The row that chooses the microphone.
    pub(super) fn mic_row(&mut self, ui: &mut Ui) {
        row(ui, |ui| {
            ui.label(tr("Hear through"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.mic_choice(ui));
        });
    }

    pub(super) fn mic_choice(&mut self, ui: &mut Ui) {
        let default = tr("System default");
        let name = match &self.s.mic {
            None => default,
            Some(id) => self.mics.iter().find(|m| m.0 == *id).map_or_else(|| tr("Chosen microphone (not connected)"), |m| &m.1),
        };
        ComboBox::from_id_salt("microphone").width(240.0).truncate().selected_text(name).show_ui(ui, |ui| {
            compact(ui);
            ui.selectable_value(&mut self.s.mic, None, default);
            for (id, name) in &self.mics {
                ui.selectable_value(&mut self.s.mic, Some(id.clone()), name);
            }
        });
    }

    /// The row that checks it: the button, a bar that moves with the voice, and what to tell from it.
    pub(super) fn mic_check(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        self.mic.drawn = true;
        // Another one was chosen meanwhile.
        if self.mic.on.as_ref().is_some_and(|on| on.mic != self.s.mic) {
            self.start_mic(ui.ctx());
        }
        let level = self.hear_mic();
        let on = self.mic.on.is_some();
        row(ui, |ui| {
            ui.label(tr("Check: say something"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tr(if on { "Stop" } else { "Test" })).clicked() {
                    if on {
                        self.mic.on = None;
                    } else {
                        self.start_mic(ui.ctx());
                    }
                    ui.ctx().request_repaint();
                }
                let (text, color) = match self.mic.heard {
                    Some(Heard::Well) => (tr("You’re heard well"), c.good),
                    Some(Heard::Nothing) => (tr("You can’t be heard"), c.bad),
                    _ => ("", c.quiet),
                };
                if !text.is_empty() {
                    ui.label(RichText::new(text).size(12.5).color(color));
                }
                if on {
                    bar(ui, level);
                }
            });
        });
        if self.mic.heard == Some(Heard::Nothing) {
            note_below(ui, tr("Check that the microphone isn’t muted, on the headset itself or in the privacy settings."));
        }
        if let Some(e) = &self.mic.problem {
            note_below(ui, &crate::tr::fill("Microphone: {error}", &[("error", e)]));
        }
    }
}

/// How loud the voice is.
fn bar(ui: &mut Ui, level: f32) {
    const PART: f32 = 5.0;
    const GAP: f32 = 3.0;
    let c = colors(ui);
    let (all, r) = ui.allocate_exact_size(vec2(PARTS as f32 * (PART + GAP) - GAP, 14.0), Sense::hover());
    let lit = (level * PARTS as f32).round() as usize;
    for i in 0..PARTS {
        let part = egui::Rect::from_min_size(pos2(all.left() + i as f32 * (PART + GAP), all.top()), vec2(PART, all.height()));
        ui.painter().rect_filled(part, 2.0, if i < lit { c.good } else { c.line });
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr("Voice loudness")));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window that only draws, so nothing is opened.
    fn window() -> (Window, egui::Context) {
        let ctx = egui::Context::default();
        style(&ctx);
        (Window::new(Mode::Panel), ctx)
    }

    fn frame(w: &mut Window, ctx: &egui::Context, row: bool) {
        _ = ctx.run_ui(Default::default(), |ui| {
            w.follow_mic();
            if row {
                w.mic_check(ui);
            }
        });
    }

    #[test]
    fn the_microphone_closes_when_its_row_is_gone_or_after_a_while() {
        let (mut w, ctx) = window();
        frame(&mut w, &ctx, true);
        assert!(w.mic.on.is_none()); // only the button opens it
        w.start_mic(&ctx);
        let stop = w.mic.on.as_ref().unwrap().stop.clone();
        frame(&mut w, &ctx, true);
        assert!(w.mic.on.is_some() && !stop.load(Relaxed));
        frame(&mut w, &ctx, false);
        frame(&mut w, &ctx, false);
        assert!(w.mic.on.is_none() && w.mic.heard.is_none() && stop.load(Relaxed));

        frame(&mut w, &ctx, true);
        w.start_mic(&ctx);
        w.mic.on.as_mut().unwrap().since -= LIMIT;
        frame(&mut w, &ctx, true);
        // What was told stays.
        assert!(w.mic.on.is_none() && w.mic.heard.is_some());
    }

    #[test]
    fn a_voice_is_told_and_another_microphone_is_listened_to_anew() {
        let (mut w, ctx) = window();
        frame(&mut w, &ctx, true);
        w.start_mic(&ctx);
        let on = w.mic.on.as_mut().unwrap();
        (on.open, on.last) = (true, Instant::now() - Duration::from_secs(1));
        on.level.store(1f32.to_bits(), Relaxed);
        frame(&mut w, &ctx, true);
        assert_eq!(w.mic.heard, Some(Heard::Well));
        w.s.mic = Some("another".into());
        frame(&mut w, &ctx, true);
        assert_eq!((w.mic.heard, w.mic.on.as_ref().and_then(|o| o.mic.as_deref())), (Some(Heard::Waiting), Some("another")));
    }
}
