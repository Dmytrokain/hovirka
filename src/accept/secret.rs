/// With a name of its own, so that the user's key isn't touched.
#[cfg(windows)]
#[test]
#[ignore = "1.1"]
fn windows_keeps_a_secret() {
    use crate::platform::{secret, set_secret};
    const NAME: &str = "acceptance test";
    set_secret(NAME, None).unwrap(); // deleting what isn't there is fine
    assert_eq!(secret(NAME), None);
    for value in ["sk-ant-api03-abc_DEF-123", "інший ключ"] {
        set_secret(NAME, Some(value)).unwrap();
        assert_eq!(secret(NAME).as_deref(), Some(value));
    }
    set_secret(NAME, None).unwrap();
    assert_eq!(secret(NAME), None);
}
