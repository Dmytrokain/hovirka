use crate::label::{Frame, position};
use crate::look::{Look, PLACES, THEMES, contrast};

/// The colors the user chose are kept as they are, if they can be read.
#[test]
fn a_readable_color_stays_as_chosen() {
    for (theme, color) in [(0, [111, 220, 154]), (0, [255, 255, 255]), (3, [0, 80, 160]), (4, [255, 143, 168])] {
        assert_eq!(Look { theme, color: Some(color), ..Look::FIRST }.accent(), color);
    }
    for (theme, t) in THEMES.iter().enumerate() {
        assert_eq!(Look { theme, ..Look::FIRST }.accent(), t.accent);
    }
}

#[test]
fn no_color_makes_the_words_unreadable() {
    for (theme, t) in THEMES.iter().enumerate() {
        for n in 0..512u32 {
            let color = [n >> 6, n >> 3, n].map(|v| ((v & 7) * 36) as u8);
            let seen = Look { theme, color: Some(color), ..Look::FIRST }.accent();
            assert!(contrast(seen, t.back) >= 4.5, "{color:?} on {} became {seen:?}", t.name);
        }
    }
}

/// A dark green on the dark forest is still a green.
#[test]
fn a_corrected_color_keeps_its_hue() {
    let [r, g, b] = Look { theme: 2, color: Some([0, 60, 20]), ..Look::FIRST }.accent();
    assert!(g > r && g > b, "{r} {g} {b}");
}

/// The words are at the same distance from the edges everywhere, and nothing is drawn on the next screen.
#[test]
fn stands_where_it_was_put() {
    for (scale, area) in [(1.0f32, [0, 0, 1920, 1040]), (2.0, [-3840, 100, 3840, 2060])] {
        let gap = (36.0 * scale) as i32;
        let [x, y, w, h] = area;
        for (place, name) in PLACES.iter().enumerate() {
            let (top, left, right) = (name.starts_with("top"), name.ends_with("left"), name.ends_with("right"));
            let edge = |near: bool, far: i32| if near { gap as usize } else { (far as f32 * scale) as usize };
            let edges = [edge(left, 170), edge(top, 110), edge(right, 170), edge(!top, 110)];
            let (iw, ih) = ((640.0 * scale) as usize, (90.0 * scale) as usize);
            let f = Frame { w: iw + edges[0] + edges[2], h: ih + edges[1] + edges[3], pixels: Vec::new(), edges, radius: 0.0, place };
            let (fx, fy) = position(area, &f, scale);
            assert!(fx >= x && fy >= y && fx + f.w as i32 <= x + w && fy + f.h as i32 <= y + h, "{name}: {fx} {fy}");
            let (cx, cy) = (fx + edges[0] as i32, fy + edges[1] as i32);
            assert_eq!(cy, if top { y + gap } else { y + h - gap - ih as i32 }, "{name}");
            let want = if left { x + gap } else if right { x + w - gap - iw as i32 } else { x + (w - iw as i32) / 2 };
            assert_eq!(cx, want, "{name}");
        }
    }
}

/// In every theme, whatever color the user chose, both can be read and told from each other.
#[ignore = "1.2"]
#[test]
fn ai_is_orange_and_problems_are_red() {
    for (theme, t) in THEMES.iter().enumerate() {
        let look = Look { theme, color: Some([90, 200, 250]), ..Look::FIRST };
        let ([r, g, b], red) = (look.ai().map(f32::from), look.problem().map(f32::from));
        assert!(contrast(look.ai(), t.back) >= 4.5 && contrast(look.problem(), t.back) >= 4.5, "{}", t.name);
        assert!(r > g && g > b, "{}: {r} {g} {b}", t.name);
        assert!(red[0] > red[1] + 60.0 && (red[1] - red[2]).abs() < 40.0, "{}: {red:?}", t.name);
        assert!((g - b) > (red[1] - red[2]).abs() + 20.0, "{}: {r} {g} {b} and {red:?}", t.name);
    }
}
