//! Asking for a rewrite at the end of a dictation: "The report is late. Hovirka, make it friendlier."

/// How the app's name may be recognized in this language, for the recognizer to expect and for `split` to find.
#[allow(dead_code)]
pub fn names(_lang: &str) -> &'static [&'static str] {
    &[]
}

/// The text before the request, and the request without the name. None if nothing is asked, or there is nothing to
/// rewrite. Only what this finds is ever sent anywhere, so when in doubt it's None.
pub fn split<'a>(_text: &'a str, _lang: &str) -> Option<(&'a str, &'a str)> {
    None
}
