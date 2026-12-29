//! Draws the label's text on Linux and macOS, with the system's fonts.

use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache};

use crate::pill::Mask;

pub struct Text {
    fonts: FontSystem,
    cache: SwashCache,
}

impl Text {
    pub fn new() -> Text {
        #[allow(unused_mut)]
        let mut fonts = FontSystem::new();
        #[cfg(target_os = "macos")]
        fonts.db_mut().set_sans_serif_family("Helvetica Neue");
        Text { fonts, cache: SwashCache::new() }
    }

    fn lay_out(&mut self, text: &str, width: f32, scale: f32) -> Buffer {
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(18.0 * scale, 25.0 * scale));
        buf.set_size(Some(width), None);
        buf.set_text(text, &Attrs::new(), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        buf
    }

    pub fn lines(&mut self, text: &str, width: f32, scale: f32) -> usize {
        self.lay_out(text, width, scale).layout_runs().count()
    }

    pub fn draw(&mut self, text: &str, width: f32, scale: f32) -> Mask {
        let mut buf = self.lay_out(text, width, scale);
        let (mut tw, mut th) = (1f32, 1f32);
        for r in buf.layout_runs() {
            tw = tw.max(r.line_w);
            th = th.max(r.line_top + r.line_height);
        }
        let (w, h) = (tw.ceil() as usize, th.ceil() as usize);
        let mut alpha = vec![0u8; w * h];
        buf.draw(&mut self.fonts, &mut self.cache, Color::rgb(255, 255, 255), |x, y, dw, dh, c| {
            for yy in y.max(0)..(y + dh as i32).min(h as i32) {
                for xx in x.max(0)..(x + dw as i32).min(w as i32) {
                    let a = &mut alpha[yy as usize * w + xx as usize];
                    *a = (*a).max(c.a());
                }
            }
        });
        Mask { w, h, alpha }
    }
}
