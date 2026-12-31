//! How the words on screen look, and the colors of the windows: a theme, and what the user changed in it.

pub type Rgb = [u8; 3];

/// The colors offered besides a theme's own and one of the user's.
pub const SWATCHES: [(&str, Rgb); 6] = [
    ("Sky", [0x5A, 0xC8, 0xFA]),
    ("Green", [0x6F, 0xDC, 0x9A]),
    ("Orange", [0xFF, 0xB0, 0x66]),
    ("Pink", [0xFF, 0x8F, 0xA8]),
    ("Violet", [0xC4, 0xA5, 0xFF]),
    ("Yellow", [0xFF, 0xD6, 0x0A]),
];

/// The colors of `ai` and `problem`, before they are made readable on a theme.
const AI: Rgb = [255, 143, 69];
const PROBLEM: Rgb = [255, 107, 107];
/// The words of a problem on a dark background, lighter than its line.
const PROBLEM_WORDS: Rgb = [255, 143, 143];

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    /// Behind the words on screen.
    pub back: Rgb,
    pub text: Rgb,
    /// For what is less important: the older line, the unsure word, the language and the key.
    pub pale: Rgb,
    /// For the wave, and the words that will be followed, not typed.
    pub accent: Rgb,
    /// For buttons and switches in the windows, with white on it.
    pub button: Rgb,
}

pub const THEMES: &[Theme] = &[
    Theme { id: "night", name: "Night", back: [10, 22, 48], text: [250, 250, 252], pale: [200, 220, 255], accent: [90, 200, 250], button: [0, 103, 192] },
    Theme { id: "ember", name: "Ember", back: [42, 19, 12], text: [255, 246, 238], pale: [236, 206, 188], accent: [255, 176, 102], button: [176, 72, 12] },
    Theme { id: "forest", name: "Forest", back: [11, 36, 25], text: [243, 251, 246], pale: [190, 224, 204], accent: [111, 220, 154], button: [26, 122, 69] },
    Theme { id: "paper", name: "Paper", back: [251, 250, 247], text: [26, 26, 26], pale: [70, 69, 64], accent: [0, 103, 192], button: [0, 103, 192] },
    Theme { id: "contrast", name: "High contrast", back: [0, 0, 0], text: [255, 255, 255], pale: [235, 235, 235], accent: [255, 214, 10], button: [0, 103, 192] },
];

/// How large the words are, against the usual size.
pub const SIZES: [f32; 4] = [0.82, 1.0, 1.22, 1.5];
/// Where on the screen they are, row by row.
pub const PLACES: [&str; 6] = ["top left", "top", "top right", "bottom left", "bottom", "bottom right"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Windows {
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Its place in `THEMES`.
    pub theme: usize,
    /// The user's own color in place of the theme's accent, as they chose it: see `accent`.
    pub color: Option<Rgb>,
    /// Its place in `SIZES`.
    pub size: usize,
    /// The most lines at a time: 1 to 3.
    pub lines: usize,
    /// A box with edges behind the words, not a soft cloud.
    pub solid: bool,
    /// Its place in `PLACES`.
    pub place: usize,
    pub wave: bool,
    /// The language and the key beside the wave.
    pub tags: bool,
    pub windows: Windows,
}

/// How well two colors can be told apart: 1 for the same, 21 for black and white. As in WCAG.
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let light = |c: Rgb| {
        let [r, g, b] = c.map(|v| v as f32 / 255.0).map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// `color`, or if it can't be read on `back`, the nearest to it of the same hue that can: lighter on a dark
/// background, and darker on a light one.
pub fn readable(color: Rgb, back: Rgb) -> Rgb {
    let to: u32 = if contrast([255; 3], back) > contrast([0; 3], back) { 255 } else { 0 };
    let mixed = |t: u32| color.map(|v| ((v as u32 * (255 - t) + to * t + 127) / 255) as u8);
    (0..=255).map(mixed).find(|&c| contrast(c, back) >= 4.5).unwrap_or([to as u8; 3])
}

impl Default for Look {
    fn default() -> Look {
        Look::FIRST
    }
}

impl Look {
    /// For new users.
    pub const FIRST: Look = Look { theme: 0, color: None, size: 1, lines: 2, solid: true, place: 4, wave: true, tags: true, windows: Windows::System };

    pub fn theme(&self) -> &'static Theme {
        THEMES.get(self.theme).unwrap_or(&THEMES[0])
    }

    /// The color for the wave and the commands: the user's, or as near to it as can be read on the theme's background.
    pub fn accent(&self) -> Rgb {
        readable(self.color.unwrap_or(self.theme().accent), self.theme().back)
    }

    /// For the spark while a service rewrites: orange.
    pub fn ai(&self) -> Rgb {
        readable(AI, self.theme().back)
    }

    /// For problems: red.
    pub fn problem(&self) -> Rgb {
        readable(PROBLEM, self.theme().back)
    }

    /// For the words that tell of a problem.
    pub fn problem_words(&self) -> Rgb {
        let back = self.theme().back;
        // On a light background they're as dark as the line: the lighter red, darkened, would only be dull.
        if contrast([255; 3], back) > contrast([0; 3], back) { readable(PROBLEM_WORDS, back) } else { self.problem() }
    }

    /// As lines of the settings file.
    pub fn save(&self) -> String {
        let color = self.color.map_or(String::new(), |[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"));
        let windows = match self.windows {
            Windows::System => "",
            Windows::Light => "light",
            Windows::Dark => "dark",
        };
        format!(
            "theme={}\ncolor={color}\nsize={}\nlines={}\nsolid={}\nplace={}\nwave={}\ntags={}\nwindows={windows}\n",
            self.theme().id, self.size, self.lines, self.solid as u8, PLACES.get(self.place).unwrap_or(&PLACES[4]), self.wave as u8, self.tags as u8
        )
    }

    /// Reads one of those lines. False if it's another setting; a value it doesn't know changes nothing.
    pub fn read(&mut self, name: &str, value: &str) -> bool {
        match name {
            "theme" => self.theme = THEMES.iter().position(|t| t.id == value).unwrap_or(self.theme),
            "color" => self.color = parse_color(value),
            "size" => self.size = value.parse().ok().filter(|n| *n < SIZES.len()).unwrap_or(self.size),
            "lines" => self.lines = value.parse().ok().filter(|n| (1..=3).contains(n)).unwrap_or(self.lines),
            "solid" => self.solid = value == "1",
            "place" => self.place = PLACES.iter().position(|p| *p == value).unwrap_or(self.place),
            "wave" => self.wave = value != "0",
            "tags" => self.tags = value != "0",
            "windows" => {
                self.windows = match value {
                    "light" => Windows::Light,
                    "dark" => Windows::Dark,
                    _ => Windows::System,
                }
            }
            _ => return false,
        }
        true
    }
}

/// From "#5ac8fa".
pub fn parse_color(s: &str) -> Option<Rgb> {
    let n = s.strip_prefix('#').filter(|h| h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()))?;
    let [_, r, g, b] = u32::from_str_radix(n, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving() {
        let all = Look { theme: 3, color: Some([0, 10, 255]), size: 3, lines: 1, solid: true, place: 2, wave: false, tags: false, windows: Windows::Dark };
        for l in [Look::FIRST, all] {
            let mut read = Look { size: 0, ..Look::FIRST };
            assert!(l.save().lines().all(|line| line.split_once('=').is_some_and(|(n, v)| read.read(n, v))));
            assert_eq!(read, l);
        }
        let mut l = Look::FIRST;
        for (n, v) in [("theme", "nope"), ("size", "9"), ("lines", "0"), ("lines", "x"), ("place", ""), ("color", "#12345é"), ("color", "red")] {
            assert!(l.read(n, v));
        }
        assert_eq!(l, Look::FIRST);
        assert!(!l.read("word", "x"));
    }

    #[test]
    fn themes_can_be_read() {
        for t in THEMES {
            for c in [t.text, t.pale, t.accent] {
                assert!(contrast(c, t.back) >= 4.5, "{}", t.name);
            }
            assert!(contrast([255; 3], t.button) >= 4.5, "{}", t.name);
        }
    }
}
