//! The Look tab's picture of the words on screen: the real label, drawn on a thread of its own, as laying out text and
//! blending a whole cloud is too much for a frame. It's asked only while it's in sight.

use std::sync::mpsc::{Receiver, Sender, channel};

use eframe::egui::{self, Color32, ColorImage, CornerRadius, Rect, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, pos2, vec2};

use super::*;
use crate::label::{self, Mask, Place, Screen};
use crate::look::Look;
use crate::platform::text::Text;
use crate::tr::tr;

const HEIGHT: f32 = 216.0;
/// The words are a little smaller than on the screen, so that a whole line has room.
const SCALE: f32 = 0.85;
/// Seconds between two pictures of the moving wave.
const FRAME: f64 = 0.05;
const WORDS: &str = "The launch waits until legal signs off, and then I’ll send the notes to everyone, new line see";
const COMMAND: &str = "new line";

/// What a picture is drawn for.
#[derive(Clone, PartialEq)]
struct Shown {
    look: Look,
    /// The box, in pixels.
    size: [i32; 2],
    scale: f32,
    /// The language and the key, as beside the real wave.
    tags: [String; 2],
    /// What is said in it, and the command among that, in the windows' language.
    words: [&'static str; 2],
}

fn words() -> [&'static str; 2] {
    // The thread that draws has no language of its own.
    [tr(WORDS), tr(COMMAND)]
}

/// A finished picture, and where in the box its corner goes.
struct Picture {
    image: ColorImage,
    at: (i32, i32),
}

/// Lays text out for the label as the system's part does, and shows nothing.
struct Measure<'a> {
    text: &'a mut Text,
    place: Place,
}

impl Screen for Measure<'_> {
    const FPS: u32 = 60;

    fn place(&mut self) -> Place {
        self.place
    }

    fn width(&mut self, text: &str, scale: f32) -> f32 {
        self.text.width(text, scale)
    }

    fn line(&mut self, text: &str, scale: f32) -> Mask {
        self.text.line(text, scale)
    }

    fn show(&mut self, _: &label::Frame) {}

    fn hide(&mut self) {}
}

fn draw(text: &mut Text, of: &Shown, time: f32) -> Picture {
    let place = Place { scale: of.scale, width: of.size[0] as f32, glass: true };
    let [words, command] = of.words;
    let from = words.find(command).unwrap_or(0);
    let tags = [of.tags[0].as_str(), of.tags[1].as_str()];
    let marks = [from..from + command.len()];
    let f = label::preview(&mut Measure { text, place }, &of.look, words, &marks, tags, time);
    let at = label::position([0, 0, of.size[0], of.size[1]], &f, of.scale);
    // Blue, green, red and alpha, already multiplied.
    let pixels = f.pixels.chunks_exact(4).map(|p| Color32::from_rgba_premultiplied(p[2], p[1], p[0], p[3])).collect();
    Picture { image: ColorImage::new([f.w, f.h], pixels), at }
}

/// The thread that draws. It ends with the window.
fn start(ctx: egui::Context) -> (Sender<(Shown, f32)>, Receiver<Picture>) {
    let (ask, asked) = channel::<(Shown, f32)>();
    let (done, pictures) = channel();
    std::thread::spawn(move || {
        // Reading the system's fonts takes a moment.
        let mut text = Text::new();
        while let Ok((of, time)) = asked.recv() {
            if done.send(draw(&mut text, &of, time)).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    });
    (ask, pictures)
}

#[derive(Default)]
pub(super) struct Preview {
    thread: Option<(Sender<(Shown, f32)>, Receiver<Picture>)>,
    /// What was asked for last, when, and whether the picture is still to come.
    asked: Option<Shown>,
    at: f64,
    waiting: bool,
    picture: Option<(TextureHandle, (i32, i32))>,
}

impl Preview {
    /// The box, on a light and a dark background side by side.
    pub(super) fn show(&mut self, ui: &mut Ui, look: &Look, tags: [String; 2]) {
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
        let p = ui.painter().with_clip_rect(all.intersect(ui.clip_rect()));
        let middle = all.center().x;
        p.rect_filled(all.with_max_x(middle), CornerRadius { nw: 8, sw: 8, ..Default::default() }, Color32::from_rgb(0xEC, 0xEE, 0xF2));
        p.rect_filled(all.with_min_x(middle), CornerRadius { ne: 8, se: 8, ..Default::default() }, Color32::from_rgb(0x30, 0x35, 0x3E));
        // Scrolled out of sight, or the window is put away.
        if ui.is_rect_visible(all) && ui.input(|i| i.viewport().minimized) != Some(true) {
            self.follow(ui, look, all, tags);
        }
        if let Some((texture, at)) = &self.picture {
            let ppp = ui.ctx().pixels_per_point();
            let corner = all.min + vec2(at.0 as f32, at.1 as f32) / ppp;
            let rect = Rect::from_min_size(corner, texture.resolution_vec2() / ppp);
            p.image(texture.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        p.rect_stroke(all, 8.0, Stroke::new(1.0, colors(ui).line), StrokeKind::Inside);
    }

    fn follow(&mut self, ui: &Ui, look: &Look, all: Rect, tags: [String; 2]) {
        let ctx = ui.ctx();
        let thread = self.thread.get_or_insert_with(|| start(ctx.clone()));
        if let Ok(picture) = thread.1.try_recv() {
            self.waiting = false;
            let texture = match self.picture.take() {
                Some((mut t, _)) => {
                    t.set(picture.image, TextureOptions::LINEAR);
                    t
                }
                None => ctx.load_texture("preview", picture.image, TextureOptions::LINEAR),
            };
            self.picture = Some((texture, picture.at));
        }
        let ppp = ctx.pixels_per_point();
        let size = [all.width(), all.height()].map(|v| (v * ppp).round() as i32);
        let now = Shown { look: look.clone(), size, scale: ppp * SCALE, tags, words: words() };
        let (time, focused) = ui.input(|i| (i.time, i.focused));
        // The wave moves only in the window in use; a change shows in any.
        let due = self.asked.as_ref() != Some(&now) || focused && time - self.at >= FRAME;
        if !self.waiting && due && thread.0.send((now.clone(), time as f32)).is_ok() {
            (self.asked, self.at, self.waiting) = (Some(now), time, true);
        }
        if focused {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(FRAME));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::THEMES;

    /// The picture is the real label, and it fits the box at the usual size wherever it's put.
    #[test]
    fn a_picture_for_every_place() {
        let mut text = Text::new();
        for (theme, place) in (0..THEMES.len()).flat_map(|t| (0..6).map(move |p| (t, p))) {
            let look = Look { theme, place, ..Look::FIRST };
            let of = Shown { look, size: [552, 216], scale: SCALE, tags: ["EN".into(), "Right Ctrl".into()], words: words() };
            let p = draw(&mut text, &of, 3.0);
            assert!(p.image.resolution()[0] <= 553 && p.at.0 >= -1 && p.at.0 + p.image.resolution()[0] as i32 <= 553, "{theme} {place}");
            assert!(p.image.pixels().iter().any(|c| c.a() > 200), "{theme} {place}");
        }
    }
}
