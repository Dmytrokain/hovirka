//! The label near the bottom of the screen: on top, click-through, and without ever taking the focus.

use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};

use cosmic_text::{Attrs, Buffer, Color, FontSystem, Metrics, Shaping, SwashCache};
use x11rb::COPY_DEPTH_FROM_PARENT;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;

use super::Any;

/// Long text shows at most this many lines: the latest ones.
const MAX_LINES: usize = 3;
const BACKGROUND: [u8; 3] = [0x28, 0x20, 0x20]; // blue, green, red

static LABEL: OnceLock<Sender<Option<String>>> = OnceLock::new();

pub fn start() {
    let (tx, rx) = channel();
    _ = LABEL.set(tx);
    std::thread::spawn(move || {
        if let Err(e) = run(rx) {
            eprintln!("label: {e}");
        }
    });
}

pub fn show_label(text: &str) {
    _ = LABEL.get().map(|l| l.send(Some(text.into())));
}

pub fn hide_label() {
    _ = LABEL.get().map(|l| l.send(None));
}

fn run(rx: Receiver<Option<String>>) -> Any<()> {
    let (conn, screen) = x11rb::connect(None)?;
    let screen = &conn.setup().roots[screen];
    let dpi = x11rb::resource_manager::new_from_default(&conn)?.get_value::<f32>("Xft.dpi", "").ok().flatten().unwrap_or(96.0);
    let scale = (dpi / 96.0).clamp(1.0, 4.0);
    let win = conn.generate_id()?;
    let aux = CreateWindowAux::new().override_redirect(1).event_mask(EventMask::EXPOSURE);
    conn.create_window(COPY_DEPTH_FROM_PARENT, win, screen.root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, 0, &aux)?;
    // Clicks go through: the window has no input area.
    conn.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, win, 0, 0, &[])?;
    let gc = conn.generate_id()?;
    conn.create_gc(gc, win, &CreateGCAux::new())?;
    conn.flush()?;

    let mut fonts = FontSystem::new();
    let mut cache = SwashCache::new();
    while let Ok(mut label) = rx.recv() {
        // Only the latest matters.
        while let Ok(l) = rx.try_recv() {
            label = l;
        }
        let Some(text) = label else {
            conn.unmap_window(win)?;
            conn.flush()?;
            continue;
        };
        let at = conn.query_pointer(screen.root)?.reply()?;
        let monitors = conn.randr_get_monitors(screen.root, true)?.reply()?.monitors;
        let inside = |p: i16, start: i16, len: u16| (start as i32..start as i32 + len as i32).contains(&(p as i32));
        let area = monitors.iter().find(|m| inside(at.root_x, m.x, m.width) && inside(at.root_y, m.y, m.height)).or(monitors.first());
        // Some servers report monitors that reach beyond the screen.
        let (sw, sh) = (screen.width_in_pixels as i32, screen.height_in_pixels as i32);
        let (mx, my, mw, mh) = area.map_or((0, 0, sw, sh), |m| {
            let (x, y) = (m.x as i32, m.y as i32);
            (x, y, (m.width as i32).min(sw - x), (m.height as i32).min(sh - y))
        });

        let p = draw(&mut fonts, &mut cache, &text, scale, (760.0 * scale).min(mw as f32 * 0.9));
        let (x, y) = (mx + (mw - p.w as i32) / 2, my + mh - p.h as i32 - (72.0 * scale) as i32);
        conn.configure_window(win, &ConfigureWindowAux::new().x(x).y(y).width(p.w).height(p.h).stack_mode(StackMode::ABOVE))?;
        conn.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::UNSORTED, win, 0, 0, &p.rows)?;
        conn.map_window(win)?;
        conn.put_image(ImageFormat::Z_PIXMAP, win, gc, p.w as u16, p.h as u16, 0, 0, 0, screen.root_depth, &p.pixels)?;
        conn.flush()?;
    }
    Ok(())
}

struct Picture {
    w: u32,
    h: u32,
    pixels: Vec<u8>,
    /// Its rounded shape, as one rectangle per row.
    rows: Vec<Rectangle>,
}

/// Draws the text, without its beginning if it's too long.
fn draw(fonts: &mut FontSystem, cache: &mut SwashCache, text: &str, scale: f32, width: f32) -> Picture {
    let line = 25.0 * scale;
    let mut buf = Buffer::new(fonts, Metrics::new(18.0 * scale, line));
    buf.set_size(Some(width), None);
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut shown = text.to_string();
    let mut skip = 1;
    loop {
        buf.set_text(&shown, &Attrs::new(), Shaping::Advanced, None);
        buf.shape_until_scroll(fonts, false);
        if buf.layout_runs().count() <= MAX_LINES || skip + 1 >= words.len() {
            break;
        }
        skip += 1;
        shown = format!("●  …{}", words[skip..].join(" "));
    }
    let (mut tw, mut lines) = (0f32, 0);
    for r in buf.layout_runs() {
        tw = tw.max(r.line_w);
        lines += 1;
    }
    let (px, py) = ((20.0 * scale) as i32, (9.0 * scale) as i32);
    let (w, h) = (tw.ceil() as i32 + 2 * px, (lines.min(MAX_LINES) as f32 * line) as i32 + 2 * py);
    let mut pixels = [BACKGROUND[0], BACKGROUND[1], BACKGROUND[2], 255].repeat((w * h) as usize);
    buf.draw(fonts, cache, Color::rgb(255, 255, 255), |x, y, dw, dh, c| {
        for yy in y..y + dh as i32 {
            for xx in x..x + dw as i32 {
                let (xx, yy) = (xx + px, yy + py);
                if (0..w).contains(&xx) && (0..h).contains(&yy) {
                    let at = ((yy * w + xx) * 4) as usize;
                    for (p, v) in pixels[at..at + 3].iter_mut().zip([c.b(), c.g(), c.r()]) {
                        *p = ((*p as u32 * (255 - c.a() as u32) + v as u32 * c.a() as u32) / 255) as u8;
                    }
                }
            }
        }
    });
    let radius = (line / 2.0 + py as f32).min(h as f32 / 2.0);
    let rows = (0..h).map(|y| {
        let d = (radius - (y as f32 + 0.5).min(h as f32 - y as f32 - 0.5)).max(0.0);
        let inset = (radius - (radius * radius - d * d).max(0.0).sqrt()) as i32;
        Rectangle { x: inset as i16, y: y as i16, width: (w - 2 * inset).max(1) as u16, height: 1 }
    }).collect();
    Picture { w: w as u32, h: h as u32, pixels, rows }
}
