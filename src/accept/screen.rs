//! Draws a window without a screen, and uses it as a person would: by what is written on it.

use eframe::egui::{self, Event, Key, Modifiers, OutputCommand, Pos2, Rect, Shape, Ui, Vec2, vec2};

pub struct Screen {
    ctx: egui::Context,
    size: Vec2,
    /// What was written in the last frame, and where.
    pub texts: Vec<(String, Rect)>,
    pub copied: Option<String>,
}

fn collect(shape: &Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Text(t) => {
            let r = t.visual_bounding_rect();
            if clip.intersects(r) {
                out.push((t.galley.text().to_string(), r));
            }
        }
        Shape::Vec(all) => all.iter().for_each(|s| collect(s, clip, out)),
        _ => {}
    }
}

impl Screen {
    pub fn new(width: f32, height: f32) -> Screen {
        let ctx = egui::Context::default();
        crate::settings_window::style(&ctx);
        Screen { ctx, size: vec2(width, height), texts: Vec::new(), copied: None }
    }

    pub fn frame(&mut self, events: Vec<Event>, draw: &mut dyn FnMut(&mut Ui)) {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), events, focused: true, ..Default::default() };
        let out = self.ctx.run_ui(input, |ui| draw(ui));
        self.texts.clear();
        for s in &out.shapes {
            collect(&s.shape, s.clip_rect, &mut self.texts);
        }
        for c in out.platform_output.commands {
            if let OutputCommand::CopyText(t) = c {
                self.copied = Some(t);
            }
        }
    }

    /// A few frames with nothing done, so that everything has found its place.
    pub fn rest(&mut self, draw: &mut dyn FnMut(&mut Ui)) {
        (0..4).for_each(|_| self.frame(vec![], draw));
    }

    pub fn has(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t.0.contains(text))
    }

    /// Where exactly this is written; the lowest, if it's there more than once.
    pub fn at(&self, text: &str) -> Pos2 {
        let all = self.texts.iter().filter(|t| t.0 == text).map(|t| t.1.center());
        all.max_by(|a, b| a.y.total_cmp(&b.y)).unwrap_or_else(|| panic!("{text:?} isn't among {:?}", self.texts.iter().map(|t| &t.0).collect::<Vec<_>>()))
    }

    pub fn click_at(&mut self, at: Pos2, draw: &mut dyn FnMut(&mut Ui)) {
        let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        self.frame(vec![Event::PointerMoved(at)], draw);
        self.frame(vec![button(true)], draw);
        self.frame(vec![button(false)], draw);
        self.rest(draw);
    }

    pub fn click(&mut self, text: &str, draw: &mut dyn FnMut(&mut Ui)) {
        self.click_at(self.at(text), draw);
    }

    /// Replaces what is in the box with the focus, and presses Enter.
    pub fn write(&mut self, text: &str, draw: &mut dyn FnMut(&mut Ui)) {
        let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        self.frame(vec![key(Key::A, Modifiers::COMMAND)], draw);
        self.frame(vec![Event::Text(text.into())], draw);
        self.frame(vec![key(Key::Enter, Modifiers::NONE)], draw);
        self.rest(draw);
    }
}
