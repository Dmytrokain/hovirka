use super::*;

fn wrapped(text: &str, width: usize) -> Vec<String> {
    let mut l = Lines::default();
    l.set(text, |t| t.chars().count() <= width);
    (0..l.ends.len()).map(|i| l.line(i).to_string()).collect()
}

#[test]
fn wraps_lines() {
    assert_eq!(wrapped("one two three", 20), ["one two three"]);
    assert_eq!(wrapped("one two three", 7), ["one two", "three"]);
    assert_eq!(wrapped("one incomprehensible two", 8), ["one", "incompre", "hensible", "two"]);
    assert_eq!(wrapped("途中で車いすに乗った。はい", 10), ["途中で車いすに乗っ", "た。はい"]);
    assert_eq!(wrapped("", 8), [""; 0]);
    assert_eq!(wrapped("abc", 0), ["a", "b", "c"]);
}

#[test]
fn finished_lines_stay() {
    let words: Vec<String> = (0..3000).map(|i| format!("слово{}", i % 37)).collect();
    let (mut l, mut measured) = (Lines::default(), 0);
    for n in 1..=words.len() {
        let text = words[..n].join(" ");
        let before = l.ends.clone();
        l.set(&text, |t| { measured += 1; t.chars().count() <= 40 });
        let same = before.len().saturating_sub(1);
        assert_eq!(l.ends[..same], before[..same]);
    }
    let mut whole = Lines::default();
    whole.set(&l.text, |t| t.chars().count() <= 40);
    assert_eq!(l.ends, whole.ends);
    assert!(measured < 3000 * 25, "{measured}");
    // Changed words are wrapped anew.
    l.set("зовсім інше", |t| t.chars().count() <= 40);
    assert_eq!(l.ends.len(), 1);
}

struct Fake(Place);
impl Screen for Fake {
    const FPS: u32 = 60;
    fn place(&mut self) -> Place { self.0 }
    fn width(&mut self, text: &str, scale: f32) -> f32 { text.chars().count() as f32 * 9.0 * scale }
    fn line(&mut self, text: &str, scale: f32) -> Mask {
        let (w, h) = (self.width(text, scale) as usize, (25.0 * scale) as usize);
        Mask { w, h, alpha: vec![200; w * h] }
    }
    fn show(&mut self, _: &Frame) {}
    fn hide(&mut self) {}
}

#[test]
fn colors_what_is_marked() {
    // The newest line is "one two three", and the one before it takes the start of the request.
    let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: false });
    let text = format!("{}one two three", "word ".repeat(14));
    let at = text.find("two").unwrap();
    let mut l = Label::default();
    // Blue has much more green than red, unlike white and pale.
    let blue = |l: &mut Label| {
        for _ in 0..60 {
            l.step(0.016, 0.0);
        }
        let f = l.draw();
        let row = &l.rows[l.rows.keys().next_back().unwrap()];
        let left = ((f.w as f32 - row.width) / 2.0).round() as usize;
        // The row of pixels through the middle of the newest line.
        let y = (HARD[1] + l.height * LINE - LINE / 2.0 + 4.0) as usize;
        (0..row.mask.w).map(|x| { let p = &f.pixels[(y * f.w + left + x) * 4..]; p[1] as f32 > 1.7 * p[2] as f32 }).collect::<Vec<_>>()
    };
    // Set twice: the color changes while the text stays.
    l.set(&mut screen, &Look::FIRST, Mood::Live, &text, &[]);
    assert!(blue(&mut l).iter().all(|b| !b));
    l.set(&mut screen, &Look::FIRST, Mood::Live, &text, std::slice::from_ref(&(at..at + 3)));
    let drawn = blue(&mut l);
    let line = l.lines.line(l.lines.ends.len() - 1).to_string();
    let start = line.find("two").unwrap();
    // The fake screen's letters are all 9 wide.
    for (x, b) in drawn.iter().enumerate() {
        let inside = (9 * (start - 1)..9 * (start + 3)).contains(&x);
        assert_eq!(*b, inside, "{x}");
    }
    // A mark that begins in the older line goes on in the newest one.
    l.set(&mut screen, &Look::FIRST, Mood::Live, &text, std::slice::from_ref(&(5..text.len())));
    assert!(l.rows.values().all(|r| !r.colored.is_empty()));
    assert!(blue(&mut l)[..9 * start].iter().all(|b| *b));
    // Right to left, nothing is colored.
    assert!(spans(&mut screen, "שלום עולם", std::slice::from_ref(&(0..8)), 1.0).is_empty());
}

#[test]
fn draws_every_state() {
    for (glass, scale, width) in [(true, 1.0, 1000.0), (true, 2.0, 700.0), (false, 1.25, 1000.0)] {
        for theme in 0..look::THEMES.len() {
            let look = Look { theme, lines: 1 + theme % 3, solid: theme % 2 == 1, place: theme, ..Look::FIRST };
            let mut screen = Fake(Place { scale, width, glass });
            let mut l = Label::default();
            let long = "слово ".repeat(60);
            for (mood, text) in [(Mood::Listening, "Listening"), (Mood::Live, "one"), (Mood::Live, &long), (Mood::Live, "less"), (Mood::Working, "…"), (Mood::Problem, "No"), (Mood::Live, "")] {
                l.set(&mut screen, &look, mood, text, &[]);
                for _ in 0..30 {
                    l.step(0.03, 1.0);
                    let f = l.draw();
                    assert_eq!(f.pixels.len(), f.w * f.h * 4);
                    assert!(f.pixels.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
                }
                assert_eq!(l.height, l.wanted_height());
                assert!(l.rows.len() <= look.lines + 1);
            }
            l.leaving = true;
            l.step(1.0, 0.0);
            assert!(l.idle());
        }
    }
}

#[test]
fn the_check_mark_goes_by_itself() {
    let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: true });
    let lived = |l: &mut Label, seconds: f32| {
        for _ in 0..(seconds * 60.0) as usize {
            l.step(1.0 / 60.0, 0.5);
        }
    };
    let shown = |screen: &mut Fake, look: Look| {
        let mut l = Label::default();
        l.set(screen, &look, Mood::Live, "one", &[]);
        lived(&mut l, 1.0);
        l.finish();
        l
    };
    let mut l = shown(&mut screen, Look::FIRST);
    lived(&mut l, PULL + HELD - 0.05);
    assert!(!l.idle() && l.opacity == 1.0 && l.checked() == 1.0);
    lived(&mut l, FADE + 0.1);
    assert!(l.idle());
    l.set(&mut screen, &Look::FIRST, Mood::Listening, "Listening", &[]);
    assert!(l.done.is_none() && !l.idle());
    // Without a wave there's nothing to turn into one.
    let mut l = shown(&mut screen, Look { wave: false, ..Look::FIRST });
    assert!(l.leaving && l.done.is_none());
    lived(&mut l, FADE + 0.05);
    assert!(l.idle());
    // A new dictation takes its place, with no wait.
    let mut l = shown(&mut screen, Look::FIRST);
    lived(&mut l, 0.2);
    l.set(&mut screen, &Look::FIRST, Mood::Listening, "Listening", &[]);
    assert!(l.done.is_none() && l.opacity == 1.0 && !l.leaving);
}

/// The words and the background close in on the check mark, and only it is left, with a little behind it.
#[test]
fn the_check_mark_draws_everything_in() {
    for (solid, place) in (0..look::PLACES.len()).flat_map(|p| [(false, p), (true, p)]) {
        let look = Look { solid, place, ..Look::FIRST };
        let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
        let mut l = Label::default();
        l.set(&mut screen, &look, Mood::Live, "See you at the office", &[]);
        beside(&mut l, &mut screen, "EN", "Right Ctrl");
        for _ in 0..60 {
            l.step(1.0 / 60.0, 0.5);
        }
        let covered = |f: &Frame| f.pixels.chunks_exact(4).filter(|p| p[3] > 8).count();
        // The words are the only thing that is nearly white. How far they are spread.
        let spread = |f: &Frame| {
            let at: Vec<usize> = f.pixels.chunks_exact(4).enumerate().filter(|(_, p)| p[2] > 150).map(|(i, _)| i % f.w).collect();
            at.iter().max().map_or(0, |m| m - at.iter().min().unwrap())
        };
        let before = l.draw();
        let (mut area, mut wide) = (covered(&before), spread(&before));
        let all = area;
        assert!(wide > 100);
        l.finish();
        for _ in 0..(PULL * 60.0) as usize + 1 {
            l.step(1.0 / 60.0, 0.5);
            let f = l.draw();
            assert!(f.pixels.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
            assert!(covered(&f) <= area + 60 && spread(&f) <= wide + 1, "{solid} {place}: {} after {area}, {} after {wide}", covered(&f), spread(&f));
            (area, wide) = (covered(&f), spread(&f));
        }
        assert!(wide == 0 && area > 300 && area * 8 < all, "{solid} {place}: {wide}, {area} of {all}");
    }
}

/// With the wave off, the words are all that tells of it.
#[test]
fn a_problem_is_told_in_red() {
    for (theme, t) in look::THEMES.iter().enumerate() {
        for wave in [true, false] {
            let look = Look { theme, wave, ..Look::FIRST };
            assert!(look::contrast(look.problem_words(), t.back) >= 4.5, "{}", t.name);
            let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: false });
            let mut l = Label::default();
            l.set(&mut screen, &look, Mood::Problem, "No speech heard", &[]);
            l.step(1.0, 0.0);
            // All that differs from the background: the words, and the line if there is one.
            let f = l.draw();
            let drawn: Vec<_> = f.pixels.chunks_exact(4).zip(l.back.1.chunks_exact(4)).filter(|(a, b)| a != b).map(|(a, _)| a).collect();
            assert!(drawn.len() > 500, "{}", t.name);
            // Blue, green, red. The faintest edges are mostly the background.
            let strongest = drawn.iter().filter(|p| p[2] as u32 > p[1] as u32 + 40 && p[2] as u32 > p[0] as u32 + 30).count();
            assert!(strongest * 2 > drawn.len(), "{} {wave}: {strongest} of {}", t.name, drawn.len());
        }
    }
}

/// The spark and the check mark stay in the part for the contents, even where there is nothing below it.
#[test]
fn signs_stay_in_their_place() {
    for (glass, scale) in [(true, 1.0), (false, 1.25), (false, 2.0)] {
        for place in 0..look::PLACES.len() {
            let look = Look { place, solid: false, ..Look::FIRST };
            let mut screen = Fake(Place { scale, width: 1000.0, glass });
            let mut l = Label::default();
            l.set(&mut screen, &look, Mood::Ai, "", &[]);
            // Without motion, so that the background is where it stays.
            l.still = true;
            l.step(0.1, 0.0);
            for turn in 0..2 {
                // The spark as it breathes and turns, then the check mark.
                for n in 0..100 {
                    // There the background goes too: see `the_check_mark_draws_everything_in`.
                    l.still = turn == 1 && glass;
                    (l.age, l.turned, l.opacity, l.time) = (1.0, 1.0, 1.0, n as f32 * 0.03);
                    l.done = (turn == 1).then_some(n as f32 * 0.01);
                    // With no words and no tags, all that differs from the background is the sign.
                    let with = l.draw();
                    let [_, above, _, below] = with.edges;
                    for (i, (a, b)) in with.pixels.chunks_exact(4).zip(l.back.1.chunks_exact(4)).enumerate() {
                        let y = i / with.w;
                        assert!(a == b || (y + 1 >= above && y <= with.h - below), "{place} {turn} {n}: {y} of {}", with.h);
                    }
                }
            }
        }
    }
}

#[test]
fn still_is_all_there_at_once() {
    let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: true });
    let mut l = Label { still: true, ..Label::default() };
    l.set(&mut screen, &Look::FIRST, Mood::Ai, "Rewriting", &[]);
    l.step(1.0 / 60.0, 0.0);
    let first = l.draw();
    assert_eq!((l.opacity, l.sparked()), (1.0, 1.0));
    // The spark doesn't move.
    l.step(0.3, 0.0);
    let spark = |f: &Frame| f.pixels.chunks_exact(4).enumerate().filter(|(_, p)| p[2] > 200 && p[1] < 180).map(|(i, _)| i).collect::<Vec<_>>();
    let later = l.draw();
    assert!(!spark(&first).is_empty() && spark(&first) == spark(&later) && first.edges == later.edges);
    l.finish();
    assert_eq!(l.checked(), 1.0);
    l.step(HELD, 0.0);
    l.step(0.01, 0.0);
    assert!(l.idle());
}

/// Puts a language and a key beside the wave, without the ones that all tests share.
fn beside(l: &mut Label, screen: &mut Fake, language: &str, key: &str) {
    let s = l.unit(screen.0);
    l.tag(screen, s, [language, key]);
}

/// Every way the label can be set up, on a usual screen and on narrow ones: the background stays on the screen, and
/// nothing is drawn outside the place for the contents, so nothing is cut off either.
#[test]
fn nothing_leaves_its_place() {
    let text = "слово ".repeat(60);
    for (glass, scale, width) in [(true, 1.0, 1920.0), (false, 1.25, 1000.0), (true, 2.0, 1400.0), (true, 1.5, 800.0)] {
        for n in 0..look::PLACES.len() * look::SIZES.len() * 3 * 8 {
            let (place, size, lines, on) = (n % 6, n / 6 % 4, 1 + n / 24 % 3, n / 72);
            let look = Look { place, size, lines, solid: on & 1 != 0, wave: on & 2 == 0, tags: on & 4 == 0, ..Look::FIRST };
            let what = format!("{look:?} on {width}");
            let mut screen = Fake(Place { scale, width, glass });
            let mut l = Label::default();
            l.set(&mut screen, &look, Mood::Live, &text, &[]);
            beside(&mut l, &mut screen, "Ukrainian", "Right Ctrl to stop");
            for _ in 0..40 {
                l.step(0.05, 1.0);
            }
            let full = l.draw();
            let area = [-100, 50, width as i32, 1200];
            let (x, y) = position(area, &full, scale);
            assert!(x >= area[0] && x + full.w as i32 <= area[0] + area[2], "{what}: {x} {}", full.w);
            assert!(y >= area[1] && y + full.h as i32 <= area[1] + area[3], "{what}: {y} {}", full.h);
            assert!(l.rows.values().all(|r| r.width <= l.width + 1.0), "{what}");
            // The same without the words, the wave and the tags: what differs is where they are.
            let under = if l.bar() { WAVE / LINE } else { 0.0 };
            l.rows.clear();
            l.tags = Default::default();
            (l.look.wave, l.look.tags) = (false, false);
            // Still as tall as it was.
            l.height += under;
            let empty = l.draw();
            assert_eq!((empty.w, empty.h), (full.w, full.h), "{what}");
            let [left, above, right, below] = full.edges;
            let mut drawn = 0;
            for (i, (a, b)) in full.pixels.chunks_exact(4).zip(empty.pixels.chunks_exact(4)).enumerate() {
                if a != b {
                    let (x, y) = (i % full.w, i / full.w);
                    drawn += 1;
                    assert!(x + 1 >= left && x <= full.w - right, "{what}: {x} of {}", full.w);
                    assert!(y + 1 >= above && y <= full.h - below, "{what}: {y} of {}", full.h);
                }
            }
            assert!(drawn > 1000, "{what}");
        }
    }
}

#[test]
fn the_newest_line_and_what_is_below_it() {
    let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
    let mut tall = |look: Look, language: &str| {
        let mut l = Label::default();
        l.set(&mut screen, &look, Mood::Listening, "Listening", &[]);
        beside(&mut l, &mut screen, language, "");
        l.step(1.0, 0.0);
        let f = l.draw();
        f.h - f.edges[1] - f.edges[3]
    };
    // Only with nothing below the words is there no room for it.
    assert_eq!(tall(Look::FIRST, ""), (LINE + WAVE) as usize);
    assert_eq!(tall(Look { wave: false, ..Look::FIRST }, "Ukrainian"), (LINE + WAVE) as usize);
    assert_eq!(tall(Look { wave: false, ..Look::FIRST }, ""), LINE as usize);
    assert_eq!(tall(Look { wave: false, tags: false, ..Look::FIRST }, "Ukrainian"), LINE as usize);
}

#[test]
fn new_words_keep_the_lines_on_screen() {
    for size in 0..look::SIZES.len() {
        let mut screen = Fake(Place { scale: 1.25, width: 1920.0, glass: true });
        let mut l = Label::default();
        let look = Look { size, ..Look::FIRST };
        l.set(&mut screen, &look, Mood::Live, "one two", &[]);
        l.step(1.0, 0.0);
        l.set(&mut screen, &look, Mood::Live, "one two three", &[]);
        assert_eq!(l.rows.values().map(|r| r.opacity).collect::<Vec<_>>(), [1.0], "size {size}");
    }
}

#[test]
fn a_preview_is_what_the_label_draws() {
    let mut screen = Fake(Place { scale: 1.25, width: 900.0, glass: true });
    let (text, marks) = ("We can confirm the date, new line, and I'll send the notes to everyone on the team today", [25..34]);
    for look in [Look::FIRST, Look { theme: 3, size: 3, lines: 3, place: 2, solid: false, ..Look::FIRST }, Look { wave: false, ..Look::FIRST }] {
        let shown = preview(&mut screen, &look, text, &marks, ["EN", "Right Ctrl"], 3.0);
        // As on screen: it appears, and lives for three seconds.
        let mut l = Label::default();
        l.set(&mut screen, &look, Mood::Live, text, &marks);
        beside(&mut l, &mut screen, "EN", "Right Ctrl");
        for _ in 0..192 {
            l.step(PREVIEW_STEP, voice(l.time));
        }
        let f = l.draw();
        assert_eq!((shown.w, shown.h, shown.edges, shown.radius), (f.w, f.h, f.edges, f.radius), "{look:?}");
        assert!(shown.pixels == f.pixels, "{look:?}");
        let later = preview(&mut screen, &look, text, &marks, ["EN", "Right Ctrl"], 3.3);
        assert_eq!(later.pixels != shown.pixels, look.wave, "{look:?}");
    }
}

/// The ends of long lines, on the theme for those who need it most.
#[test]
fn high_contrast_is_dense_under_long_lines() {
    let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
    let text = "слово ".repeat(60);
    // How dense the background is where the newest line can begin, at its middle.
    let mut at_the_end = |theme: usize, lines: usize| {
        let f = preview(&mut screen, &Look { theme, lines, solid: false, ..Look::FIRST }, &text, &[], ["", ""], 3.0);
        let y = f.h - f.edges[3] - (WAVE + LINE / 2.0) as usize;
        f.pixels[(y * f.w + f.edges[0] - 1) * 4 + 3]
    };
    let contrast = look::THEMES.iter().position(|t| t.id == "contrast").unwrap();
    for lines in [1, 2] {
        assert!(at_the_end(contrast, lines) > 230, "{lines}");
        assert!(at_the_end(0, lines) < 100, "{lines}");
    }
}

#[test]
fn keeps_its_look_while_on_screen() {
    let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
    let mut l = Label::default();
    let other = Look { theme: 3, ..Look::FIRST };
    l.set(&mut screen, &Look::FIRST, Mood::Listening, "Listening", &[]);
    l.step(0.1, 0.0);
    l.set(&mut screen, &other, Mood::Live, "one", &[]);
    assert_eq!(l.look, Look::FIRST);
    l.leaving = true;
    l.step(1.0, 0.0);
    l.set(&mut screen, &other, Mood::Live, "one", &[]);
    assert_eq!(l.look, other);
}

/// Dimmed words can still be read on every theme, the light one too.
#[test]
fn dim_words_can_be_read() {
    for t in look::THEMES {
        let light = look::contrast(t.back, [0; 3]) > look::contrast(t.back, [255; 3]);
        let (older, dim) = if light { ([LIGHT, LIGHT - 0.08], LIGHT) } else { (OLDER, UNSURE) };
        for a in [older[0], older[1], dim] {
            let seen = std::array::from_fn(|c| (t.back[c] as f32 + (t.pale[c] as f32 - t.back[c] as f32) * a) as u8);
            assert!(look::contrast(seen, t.back) >= 3.0, "{} at {a}", t.name);
        }
    }
}
