//! Draws the label's text, the same on every system: in Inter, which is part of the program, and in the system's fonts
//! for the scripts that Inter doesn't have.

use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight};

use crate::label::Mask;

static INTER: &[u8] = include_bytes!("../../res/Inter-Medium.ttf");

pub struct Text {
    fonts: FontSystem,
    cache: SwashCache,
}

impl Text {
    pub fn new() -> Text {
        let mut fonts = FontSystem::new();
        fonts.db_mut().load_font_data(INTER.to_vec());
        Text { fonts, cache: SwashCache::new() }
    }

    fn lay_out(&mut self, text: &str, scale: f32) -> Buffer {
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(19.0 * scale, 26.0 * scale));
        buf.set_size(None, None);
        buf.set_text(text, &Attrs::new().family(Family::Name("Inter")).weight(Weight::MEDIUM), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        buf
    }

    pub fn width(&mut self, text: &str, scale: f32) -> f32 {
        self.lay_out(text, scale).layout_runs().map(|r| r.line_w).fold(0.0, f32::max)
    }

    pub fn line(&mut self, text: &str, scale: f32) -> Mask {
        let mut buf = self.lay_out(text, scale);
        let w = buf.layout_runs().map(|r| r.line_w).fold(1.0, f32::max).ceil() as usize;
        let h = (26.0 * scale).ceil() as usize;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_left_to_right_and_right_to_left() {
        let mut t = Text::new();
        for text in ["Привіт", "مرحبا بالعالم"] {
            let m = t.line(text, 1.0);
            assert_eq!(m.w, t.width(text, 1.0).ceil() as usize);
            // On both ends, so nothing is cut off.
            for part in [0..m.w / 3, m.w * 2 / 3..m.w] {
                assert!((0..m.h).any(|y| part.clone().any(|x| m.alpha[y * m.w + x] > 100)), "{text}");
            }
        }
    }
}
