//! Passwords in the Windows Credential Manager.

#[allow(dead_code)]
pub fn secret(_name: &str) -> Option<String> {
    None
}

#[allow(dead_code)]
pub fn set_secret(_name: &str, _value: Option<&str>) -> Result<(), String> {
    Err("not written yet".into())
}
