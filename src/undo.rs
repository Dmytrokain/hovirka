//! Taking back what was typed. Only safe while nothing else has happened since: no key, no click, the same window.

#[derive(Default)]
pub struct Undo {
    /// Each dictation still safe to delete, the latest last.
    texts: Vec<Text>,
    disturbances: u64,
}

struct Text {
    length: usize,
    window: Option<u64>,
    /// What the user said, if something else was typed in its place.
    original: Option<String>,
}

impl Undo {
    pub const fn new() -> Undo {
        Undo { texts: Vec::new(), disturbances: 0 }
    }

    /// This was just typed into the window `focus` (see `platform::focus`).
    pub fn typed(&mut self, text: &str, focus: Option<u64>) {
        self.add(text, None, focus);
    }

    /// Like `typed`, for a text that was rewritten: `original` is what the user said.
    pub fn rewritten(&mut self, text: &str, original: &str, focus: Option<u64>) {
        self.add(text, Some(original.into()), focus);
    }

    fn add(&mut self, text: &str, original: Option<String>, window: Option<u64>) {
        // One Backspace takes a whole character, however many bytes or UTF-16 units it has.
        self.texts.push(Text { length: text.chars().count(), window, original });
    }

    /// The user pressed a key or clicked: the cursor may be anywhere now.
    pub fn disturbed(&mut self) {
        self.texts.clear();
        self.disturbances += 1;
    }

    /// How often that has happened. If it grew while a text was being typed, don't report the text as `typed`.
    pub fn disturbances(&self) -> u64 {
        self.disturbances
    }

    /// How many characters to delete to take back the last dictation; 0 if that isn't safe. The next call is about
    /// the dictation before it.
    #[cfg(test)]
    pub fn take(&mut self, focus: Option<u64>) -> usize {
        self.take_back(focus).0
    }

    /// Like `take`, with the text to type in place of what is deleted, if that was a rewritten one.
    pub fn take_back(&mut self, focus: Option<u64>) -> (usize, Option<String>) {
        match self.texts.pop() {
            Some(t) if t.window.is_some() && t.window == focus => (t.length, t.original),
            // Where the system can't tell the window, better nothing than someone else's text.
            _ => {
                self.texts.clear();
                (0, None)
            }
        }
    }
}
