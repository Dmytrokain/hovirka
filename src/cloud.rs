//! Rewriting a text with Claude, with the user's own API key. The only place that sends anything the user said.
#![allow(dead_code)]

pub const MODEL: &str = "claude-haiku-5-5";
/// The key's name in `platform::secret`.
pub const KEY: &str = "Claude API key";

/// The body of the call to the Messages API.
pub fn body(_said: &str, _request: &str) -> String {
    String::new()
}

/// The rewritten text from the API's answer, or what to tell the user.
pub fn answer(_status: u16, _json: &str) -> Result<String, String> {
    Err("not written yet".into())
}

/// What `curl` reads from its standard input: the key mustn't be among its arguments, which other programs can see.
pub fn config(_key: &str, _body: &str) -> String {
    String::new()
}

/// Takes seconds, but never much longer than `cloud::TIMEOUT`.
pub fn rewrite(_key: &str, _said: &str, _request: &str) -> Result<String, String> {
    Err("not written yet".into())
}
