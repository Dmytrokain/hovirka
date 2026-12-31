//! The last texts, the newest first, for the panel. Kept in memory only.

/// How many.
#[allow(dead_code)]
pub const MOST: usize = 3;

/// The longest that `pack` gives, in UTF-16 units: an environment variable of Windows takes 32 767.
const LONGEST: usize = 30_000;

#[allow(dead_code)]
#[derive(Default)]
pub struct Recent {
    texts: Vec<String>,
}

#[allow(dead_code)]
impl Recent {
    pub const fn new() -> Recent {
        Recent { texts: Vec::new() }
    }

    pub fn add(&mut self, text: &str) {
        if !text.is_empty() {
            self.texts.insert(0, text.into());
            self.texts.truncate(MOST);
        }
    }

    /// The newest text became another one: it was rewritten, or that was undone.
    pub fn replace(&mut self, text: &str) {
        match self.texts.first_mut() {
            Some(newest) if !text.is_empty() => *newest = text.into(),
            _ => self.add(text),
        }
    }

    pub fn all(&self) -> Vec<String> {
        self.texts.clone()
    }
}

/// As one text for the panel's environment, which may not be long: see `unpack`. No text is cut: the oldest are left
/// out, all of them if even the newest is too long.
#[allow(dead_code)]
pub fn pack(texts: &[String]) -> String {
    // JSON, as any character may be in a text, and it writes a zero as letters.
    (0..=texts.len()).rev().filter_map(|n| serde_json::to_string(&texts[..n]).ok()).find(|p| p.encode_utf16().count() <= LONGEST).unwrap_or_default()
}

#[allow(dead_code)]
pub fn unpack(packed: &str) -> Vec<String> {
    serde_json::from_str(packed).unwrap_or_default()
}
