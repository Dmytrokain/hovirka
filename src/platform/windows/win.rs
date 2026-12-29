//! Small helpers for calling Windows.

/// Null-terminated UTF-16.
pub fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
