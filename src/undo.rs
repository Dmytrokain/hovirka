//! Taking back what was typed. Only safe while nothing else has happened since: no key, no click, the same window.

/// TODO(1.1)
#[derive(Default)]
pub struct Undo {}

impl Undo {
    pub const fn new() -> Undo {
        Undo {}
    }

    /// This was just typed into the window `focus` (see `platform::focus`).
    pub fn typed(&mut self, _text: &str, _focus: Option<u64>) {}

    /// The user pressed a key or clicked: the cursor may be anywhere now.
    pub fn disturbed(&mut self) {}

    /// How many characters to delete to take back the last dictation; 0 if that isn't safe. The next call is about
    /// the dictation before it.
    pub fn take(&mut self, _focus: Option<u64>) -> usize {
        0
    }
}
