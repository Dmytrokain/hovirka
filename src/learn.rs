//! Learning from corrections: the user corrects the last text, and gets entries for their own words (see `words`).

/// Entries for the words that were corrected. TODO(1.1)
#[cfg_attr(not(test), allow(dead_code))]
pub fn suggest(_typed: &str, _corrected: &str) -> Vec<String> {
    Vec::new()
}

/// Entries for the other Ukrainian cases of an entry such as "гітхаб = GitHub". TODO(1.1)
#[cfg_attr(not(test), allow(dead_code))]
pub fn forms(_entry: &str) -> Vec<String> {
    Vec::new()
}
