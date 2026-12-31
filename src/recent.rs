//! The last texts, the newest first, for the panel. Kept in memory only.

/// How many.
pub const MOST: usize = 3;

/// The longest that `pack` gives, in UTF-16 units: an environment variable of Windows takes 32 767.
const LONGEST: usize = 30_000;

#[derive(Default)]
pub struct Recent {
    texts: Vec<String>,
    /// The newest one isn't in any program: it waits for a service, or couldn't be typed.
    untyped: bool,
}

impl Recent {
    pub const fn new() -> Recent {
        Recent { texts: Vec::new(), untyped: false }
    }

    pub fn add(&mut self, text: &str) {
        if !text.is_empty() {
            self.texts.insert(0, text.into());
            self.texts.truncate(MOST);
            self.untyped = false;
        }
    }

    /// The newest text wasn't typed, so nothing may take its place but what becomes of it.
    pub fn not_typed(&mut self) {
        self.untyped = true;
    }

    /// `said` was rewritten as `text`, which was typed or not. It was added before the service was asked.
    pub fn rewritten(&mut self, said: &str, text: &str, typed: bool) {
        match self.texts.first_mut() {
            Some(newest) if newest == said && !text.is_empty() => *newest = text.into(),
            // Something was undone meanwhile.
            Some(newest) if newest == said => {}
            _ => self.add(text),
        }
        self.untyped = !typed;
    }

    /// The newest text became another one, as a rewriting was undone. One that isn't typed is kept beside it.
    pub fn replace(&mut self, text: &str) {
        match self.texts.first_mut() {
            Some(newest) if !text.is_empty() && !self.untyped => *newest = text.into(),
            _ => self.add(text),
        }
    }

    pub fn all(&self) -> Vec<String> {
        self.texts.clone()
    }
}

/// As one text for the panel's environment, which may not be long: see `unpack`. No text is cut: the oldest are left
/// out, all of them if even the newest is too long.
#[cfg_attr(not(windows), allow(dead_code))] // only Windows has the panel as a process of its own
pub fn pack(texts: &[String]) -> String {
    // JSON, as any character may be in a text, and it writes a zero as letters.
    (0..=texts.len()).rev().filter_map(|n| serde_json::to_string(&texts[..n]).ok()).find(|p| p.encode_utf16().count() <= LONGEST).unwrap_or_default()
}

pub fn unpack(packed: &str) -> Vec<String> {
    serde_json::from_str(packed).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_isnt_typed_is_not_lost() {
        let mut r = Recent::new();
        r.add("one");
        r.add("said");
        r.not_typed();
        r.rewritten("said", "rewritten", false);
        assert_eq!(r.all(), ["rewritten", "one"]);
        // Undoing an earlier one leaves it.
        r.replace("original");
        assert_eq!(r.all(), ["original", "rewritten", "one"]);
        // Typed, it gives way to what was said.
        r.rewritten("original", "typed", true);
        r.replace("original");
        assert_eq!(r.all(), ["original", "rewritten", "one"]);
    }
}
