use crate::undo::Undo;

const HERE: Option<u64> = Some(1);

#[test]
#[ignore = "1.1"]
fn takes_back_exactly_what_was_typed() {
    let mut u = Undo::new();
    assert_eq!(u.take(HERE), 0);
    u.typed("Привіт 👍 ", HERE);
    assert_eq!(u.take(HERE), 9); // the emoji is one character
    assert_eq!(u.take(HERE), 0);
}

#[test]
#[ignore = "1.1"]
fn then_the_one_before() {
    let mut u = Undo::new();
    u.typed("one ", HERE);
    u.typed("three ", HERE);
    assert_eq!([u.take(HERE), u.take(HERE), u.take(HERE)], [6, 4, 0]);
}

#[test]
#[ignore = "1.1"]
fn not_after_a_key_or_a_click() {
    let mut u = Undo::new();
    u.typed("one ", HERE);
    u.disturbed();
    assert_eq!(u.take(HERE), 0);
    u.typed("two", HERE);
    assert_eq!([u.take(HERE), u.take(HERE)], [3, 0]);
}

#[test]
#[ignore = "1.1"]
fn not_in_another_window() {
    let mut u = Undo::new();
    u.typed("one ", HERE);
    assert_eq!(u.take(HERE), 4);
    u.typed("one ", HERE);
    assert_eq!(u.take(Some(2)), 0);
    // Coming back doesn't help: the cursor may have moved.
    assert_eq!(u.take(HERE), 0);
    // Where the system can't tell the window, better nothing than someone else's text.
    u.typed("one ", None);
    assert_eq!(u.take(None), 0);
}
