use crate::icon::{State, draw};

const ALL: [State; 5] = [State::Idle, State::Listening, State::Thinking, State::Ai, State::Paused];
const WHITE: [u8; 3] = [255; 3];

fn seen(px: &[u8]) -> impl Iterator<Item = [f32; 3]> + '_ {
    px.chunks_exact(4).filter(|p| p[3] > 128).map(|p| [p[0], p[1], p[2]].map(f32::from))
}

#[ignore = "1.2"]
#[test]
fn states_can_be_told_apart() {
    for size in [16, 20, 32, 44] {
        for ink in [WHITE, [0; 3]] {
            let all = ALL.map(|s| draw(size, s, 0.3, ink));
            for (i, a) in all.iter().enumerate() {
                assert_eq!(a.len(), size * size * 4);
                assert!(seen(a).count() > size, "{:?} at {size}", ALL[i]);
                for (j, b) in all.iter().enumerate().skip(i + 1) {
                    let apart = a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 40)).count();
                    assert!(apart * 25 > size * size, "{:?} and {:?} at {size}: {apart}", ALL[i], ALL[j]);
                }
            }
        }
    }
}

#[ignore = "1.2"]
#[test]
fn moves_only_while_something_happens() {
    for s in ALL {
        let moving = (1..12).any(|i| draw(32, s, i as f32 * 0.13, WHITE) != draw(32, s, 0.0, WHITE));
        assert_eq!(moving, s.moves(), "{s:?}");
        assert_eq!(s.moves(), !matches!(s, State::Idle | State::Paused), "{s:?}");
    }
}

#[ignore = "1.2"]
#[test]
fn has_the_colors_of_the_label() {
    for ink in [WHITE, [0; 3]] {
        let any = |s: State, f: fn([f32; 3]) -> bool| seen(&draw(32, s, 0.4, ink)).any(f);
        let blue = |[r, g, b]: [f32; 3]| b > 150.0 && b > r + 60.0 && b >= g;
        let orange = |[r, g, b]: [f32; 3]| r > 180.0 && r > g + 60.0 && g > b;
        assert!(any(State::Listening, blue) && !any(State::Listening, orange));
        assert!(any(State::Ai, orange) && !any(State::Ai, blue));
        assert!(!any(State::Idle, blue) && !any(State::Idle, orange));
        // The brackets keep the color of the bar's other icons.
        for s in [State::Idle, State::Listening, State::Ai] {
            assert!(seen(&draw(32, s, 0.4, ink)).any(|c| c == ink.map(f32::from)), "{s:?}");
        }
    }
}
