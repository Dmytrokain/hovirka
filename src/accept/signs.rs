use crate::label::signs::{Line, POINTS, between, check, spark};

fn far([x, y]: [f32; 2]) -> f32 {
    x.hypot(y)
}

#[ignore = "1.2"]
#[test]
fn a_line_glides_into_another() {
    let wave: Line = std::array::from_fn(|i| [i as f32 * 4.0 - 120.0, (i as f32 * 0.5).sin() * 8.0]);
    for to in [check(), spark(0.0)] {
        let near = |a: &Line, b: &Line| a.iter().zip(b).all(|(a, b)| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01);
        assert!(near(&between(&wave, &to, 0.0), &wave) && near(&between(&wave, &to, 1.0), &to));
        // No point jumps on the way.
        for step in 0..20 {
            let (a, b) = (between(&wave, &to, step as f32 / 20.0), between(&wave, &to, (step + 1) as f32 / 20.0));
            for i in 0..POINTS {
                assert!(far([a[i][0] - b[i][0], a[i][1] - b[i][1]]) < 30.0, "point {i}, step {step}");
            }
        }
    }
}

#[ignore = "1.2"]
#[test]
fn the_spark_is_a_star() {
    for time in [0.0, 0.4, 1.7, 60.0] {
        let s = spark(time);
        assert!(far([s[0][0] - s[POINTS - 1][0], s[0][1] - s[POINTS - 1][1]]) < 0.1, "not closed");
        let r: Vec<f32> = s[..POINTS - 1].iter().map(|p| far(*p)).collect();
        let n = r.len();
        let tips = (0..n).filter(|&i| r[i] > r[(i + n - 1) % n] && r[i] >= r[(i + 1) % n]).count();
        let (most, least) = (r.iter().cloned().fold(0.0, f32::max), r.iter().cloned().fold(f32::MAX, f32::min));
        assert_eq!(tips, 4, "at {time}");
        assert!((9.0..=17.0).contains(&most) && least < most * 0.7, "at {time}: {least} to {most}");
    }
    assert_ne!(spark(0.0), spark(0.4));
}

/// Down to the right, then up further to the right.
#[ignore = "1.2"]
#[test]
fn the_check_is_a_check() {
    let c = check();
    let low = (0..POINTS).max_by(|a, b| c[*a][1].total_cmp(&c[*b][1])).unwrap();
    assert!((5..POINTS / 2 + 5).contains(&low), "{low}");
    assert!(c.windows(2).all(|w| w[0][0] < w[1][0]));
    assert!(c[..low].windows(2).all(|w| w[0][1] <= w[1][1]) && c[low..].windows(2).all(|w| w[0][1] >= w[1][1]));
    assert!(c[POINTS - 1][1] < c[0][1]);
    assert!(c.iter().all(|p| far(*p) < 18.0));
}
