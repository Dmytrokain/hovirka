//! The small pictures of the design: which side a row is about, and the mark of what AI made.

use eframe::egui::{Color32, Painter, Pos2, Sense, Shape, Stroke, Ui, vec2};

use crate::settings_window::colors;
use crate::talk::Who;

/// The microphone for "me", the speaker for the others, in a 16 by 16 square.
pub(super) fn of(ui: &mut Ui, who: Who) {
    let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
    let stroke = Stroke::new(1.3, colors(ui).quiet);
    let point = |x: f32, y: f32| r.min + vec2(x, y);
    let path = |points: Vec<Pos2>| _ = ui.painter().add(Shape::line(points, stroke));
    // Part of a circle, by the angles in turns: 0 is to the right, a quarter is down.
    let arc = |x: f32, y: f32, radius: f32, from: f32, to: f32| {
        let turn = |i: u8| std::f32::consts::TAU * (from + (to - from) * f32::from(i) / 16.0);
        path((0..=16).map(|i| point(x + radius * turn(i).cos(), y + radius * turn(i).sin())).collect());
    };
    match who {
        Who::Me => {
            path([(6.0, 4.0), (7.0, 2.0), (9.0, 2.0), (10.0, 4.0), (10.0, 7.5), (9.0, 9.2), (7.0, 9.2), (6.0, 7.5), (6.0, 4.0)].map(|(x, y)| point(x, y)).into());
            arc(8.0, 7.6, 4.4, 0.0, 0.5);
            path(vec![point(8.0, 12.0), point(8.0, 14.2)]);
        }
        Who::Others => {
            path([(2.5, 6.0), (5.0, 6.0), (8.5, 3.0), (8.5, 13.0), (5.0, 10.0), (2.5, 10.0), (2.5, 6.0)].map(|(x, y)| point(x, y)).into());
            arc(8.4, 8.0, 3.2, -0.14, 0.14);
            arc(8.4, 8.0, 5.8, -0.14, 0.14);
        }
    }
}

/// A four-pointed star, 10 across.
pub(super) fn spark(p: &Painter, at: Pos2, color: Color32) {
    for (x, y) in [(5.0, 1.4), (1.4, 5.0)] {
        // Two thin diamonds, as a star isn't convex.
        let points = vec![at + vec2(0.0, -y), at + vec2(x, 0.0), at + vec2(0.0, y), at + vec2(-x, 0.0)];
        p.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }
}
