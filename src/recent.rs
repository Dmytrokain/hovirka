//! The last texts, the newest first, for the panel. Kept in memory only.

/// How many.
#[allow(dead_code)]
pub const MOST: usize = 3;

#[allow(dead_code)]
#[derive(Default)]
pub struct Recent {}

#[allow(dead_code)]
impl Recent {
    pub const fn new() -> Recent {
        Recent {}
    }

    pub fn add(&mut self, _text: &str) {
        todo!()
    }

    /// The newest text became another one: it was rewritten, or that was undone.
    pub fn replace(&mut self, _text: &str) {
        todo!()
    }

    pub fn all(&self) -> Vec<String> {
        todo!()
    }
}

/// As one text for the panel's environment, which may not be long: see `unpack`.
#[allow(dead_code)]
pub fn pack(_texts: &[String]) -> String {
    todo!()
}

#[allow(dead_code)]
pub fn unpack(_packed: &str) -> Vec<String> {
    todo!()
}
