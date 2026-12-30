//! Taking back what was typed. Only safe while nothing else has happened since: no key, no click, the same window.

#[derive(Default)]
pub struct Undo {
    /// The length of each dictation still safe to delete, and its window; the latest last.
    texts: Vec<(usize, Option<u64>)>,
    disturbances: u64,
}

impl Undo {
    pub const fn new() -> Undo {
        Undo { texts: Vec::new(), disturbances: 0 }
    }

    /// This was just typed into the window `focus` (see `platform::focus`).
    pub fn typed(&mut self, text: &str, focus: Option<u64>) {
        // One Backspace takes a whole character, however many bytes or UTF-16 units it has.
        self.texts.push((text.chars().count(), focus));
    }

    /// Like `typed`, for a text that was rewritten: `original` is what the user said.
    #[allow(dead_code)]
    pub fn rewritten(&mut self, text: &str, _original: &str, focus: Option<u64>) {
        self.typed(text, focus);
    }

    /// Like `take`, with the text to type in place of what is deleted, if that was a rewritten one.
    #[allow(dead_code)]
    pub fn take_back(&mut self, focus: Option<u64>) -> (usize, Option<String>) {
        (self.take(focus), None)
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
    pub fn take(&mut self, focus: Option<u64>) -> usize {
        match self.texts.pop() {
            Some((n, window)) if window.is_some() && window == focus => n,
            // Where the system can't tell the window, better nothing than someone else's text.
            _ => {
                self.texts.clear();
                0
            }
        }
    }
}
