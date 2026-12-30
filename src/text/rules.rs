//! What is different in some programs. An entry is a program and its rules: "telegram = no-period, lowercase".
//!
//! - `no-period`: no full stop at the end.
//! - `lowercase`: no capital at the start.
//! - `no-breaks`: spaces instead of line breaks.

/// TODO(1.1)
pub fn apply(text: &str, _app: Option<&str>, _entries: &[String]) -> String {
    text.to_string()
}
