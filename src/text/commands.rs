//! Spoken commands: "new line", "new paragraph", and "undo that".

/// Puts line breaks where the user said to. TODO(1.1)
pub fn apply(text: &str, _lang: &str) -> String {
    text.to_string()
}

/// Whether the whole dictation says to take back the last one. TODO(1.1)
pub fn is_undo(_text: &str, _lang: &str) -> bool {
    false
}
