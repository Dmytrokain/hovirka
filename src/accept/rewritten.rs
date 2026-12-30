use crate::undo::Undo;

const HERE: Option<u64> = Some(1);

/// The user's own words come back first; undoing again deletes them.
#[test]
#[ignore = "1.1"]
fn undo_brings_back_what_was_said() {
    let mut u = Undo::new();
    u.rewritten("Hi! ", "hello ", HERE);
    assert_eq!(u.take_back(HERE), (4, Some("hello ".into())));
    u.typed("hello ", HERE);
    assert_eq!(u.take_back(HERE), (6, None));
    assert_eq!(u.take_back(HERE), (0, None));
}

#[test]
#[ignore = "1.1"]
fn never_into_another_window() {
    let mut u = Undo::new();
    u.rewritten("Hi! ", "hello ", HERE);
    assert_eq!(u.take_back(Some(2)), (0, None));
    u.rewritten("Hi! ", "hello ", HERE);
    u.disturbed();
    assert_eq!(u.take_back(HERE), (0, None));
}
