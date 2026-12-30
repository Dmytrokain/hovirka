//! Passwords in the Secret Service, through the `secret-tool` program.

#[allow(dead_code)]
pub fn secret(_name: &str) -> Option<String> {
    None
}

#[allow(dead_code)]
pub fn set_secret(_name: &str, _value: Option<&str>) -> Result<(), String> {
    Err("not written yet".into())
}
