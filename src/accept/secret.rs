/// With a name of its own, so that the user's key isn't touched.
#[cfg(windows)]
#[test]
fn windows_keeps_a_secret() {
    use crate::platform::{secret, set_secret};
    // Of this process alone: tests of several folders may run at once.
    let name = &format!("acceptance test {}", std::process::id());
    set_secret(name, None).unwrap(); // deleting what isn't there is fine
    assert_eq!(secret(name), None);
    for value in ["sk-ant-api03-abc_DEF-123", "інший ключ"] {
        set_secret(name, Some(value)).unwrap();
        assert_eq!(secret(name).as_deref(), Some(value));
    }
    set_secret(name, None).unwrap();
    assert_eq!(secret(name), None);
}
