//! Puts the label on screen: on top, click-through, and without ever taking the focus.

use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

use super::Any;
use crate::pill::{Frame, Mask, Place, Screen};
use crate::platform::text::Text;

pub struct Label {
    conn: RustConnection,
    root: Window,
    /// The screen's size.
    size: (i32, i32),
    scale: f32,
    /// Asks whether something draws windows see-through; most desktops do.
    compositor: Atom,
    /// See-through, if the server has such windows, and one with a cut-out shape.
    glass: Option<Canvas>,
    plain: Canvas,
    use_glass: bool,
    /// The part of the screen being worked on: x, y, width, height.
    area: (i32, i32, i32, i32),
    text: Text,
}

struct Canvas {
    win: Window,
    gc: Gcontext,
    depth: u8,
}

impl Canvas {
    fn new(conn: &RustConnection, root: Window, depth: u8, visual: Visualid) -> Any<Canvas> {
        let (win, gc, map) = (conn.generate_id()?, conn.generate_id()?, conn.generate_id()?);
        conn.create_colormap(ColormapAlloc::NONE, map, root, visual)?;
        let aux = CreateWindowAux::new().override_redirect(1).border_pixel(0).colormap(map).bit_gravity(Gravity::CENTER);
        conn.create_window(depth, win, root, 0, 0, 1, 1, 0, WindowClass::INPUT_OUTPUT, visual, &aux)?;
        // Clicks go through: the window has no input area.
        conn.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, win, 0, 0, &[])?;
        conn.create_gc(gc, win, &CreateGCAux::new())?;
        Ok(Canvas { win, gc, depth })
    }
}

impl Label {
    pub fn new() -> Any<Label> {
        let (conn, number) = x11rb::connect(None)?;
        let screen = conn.setup().roots[number].clone();
        let dpi = x11rb::resource_manager::new_from_default(&conn)?.get_value::<f32>("Xft.dpi", "").ok().flatten().unwrap_or(96.0);
        let argb = screen.allowed_depths.iter().filter(|d| d.depth == 32).flat_map(|d| &d.visuals).find(|v| v.class == VisualClass::TRUE_COLOR);
        let glass = argb.map(|v| Canvas::new(&conn, screen.root, 32, v.visual_id)).transpose()?;
        let plain = Canvas::new(&conn, screen.root, screen.root_depth, screen.root_visual)?;
        let compositor = conn.intern_atom(false, format!("_NET_WM_CM_S{number}").as_bytes())?.reply()?.atom;
        let size = (screen.width_in_pixels as i32, screen.height_in_pixels as i32);
        conn.flush()?;
        Ok(Label {
            conn, root: screen.root, size, scale: (dpi / 96.0).clamp(1.0, 4.0), compositor, glass, plain, use_glass: false,
            area: (0, 0, size.0, size.1), text: Text::new(),
        })
    }

    fn find(&mut self) -> Any<()> {
        self.use_glass = self.glass.is_some() && self.conn.get_selection_owner(self.compositor)?.reply()?.owner != x11rb::NONE;
        let at = self.conn.query_pointer(self.root)?.reply()?;
        let monitors = self.conn.randr_get_monitors(self.root, true)?.reply()?.monitors;
        let inside = |p: i16, start: i16, len: u16| (start as i32..start as i32 + len as i32).contains(&(p as i32));
        let m = monitors.iter().find(|m| inside(at.root_x, m.x, m.width) && inside(at.root_y, m.y, m.height)).or(monitors.first());
        // Some servers report monitors that reach beyond the screen.
        let (sw, sh) = self.size;
        self.area = m.map_or((0, 0, sw, sh), |m| {
            let (x, y) = (m.x as i32, m.y as i32);
            (x, y, (m.width as i32).min(sw - x), (m.height as i32).min(sh - y))
        });
        Ok(())
    }

    fn put(&self, f: &Frame) -> Any<()> {
        let conn = &self.conn;
        let (c, other) = match &self.glass {
            Some(g) if self.use_glass => (g, Some(&self.plain)),
            g => (&self.plain, g.as_ref()),
        };
        if let Some(o) = other {
            conn.unmap_window(o.win)?;
        }
        let (mx, my, mw, mh) = self.area;
        let (x, y) = (mx + (mw - f.w as i32) / 2, my + mh - (72.0 * self.scale) as i32 - (f.h - f.margin) as i32 - f.lift);
        conn.configure_window(c.win, &ConfigureWindowAux::new().x(x).y(y).width(f.w as u32).height(f.h as u32).stack_mode(StackMode::ABOVE))?;
        if !self.use_glass {
            conn.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, ClipOrdering::UNSORTED, c.win, 0, 0, &rows(f))?;
        }
        conn.map_window(c.win)?;
        conn.put_image(ImageFormat::Z_PIXMAP, c.win, c.gc, f.w as u16, f.h as u16, 0, 0, 0, c.depth, &f.pixels)?;
        conn.flush()?;
        Ok(())
    }
}

/// The rounded shape, as one rectangle per row.
fn rows(f: &Frame) -> Vec<Rectangle> {
    let h = f.h as f32;
    (0..f.h).map(|y| {
        let d = (f.radius - (y as f32 + 0.5).min(h - y as f32 - 0.5)).max(0.0);
        let inset = (f.radius - (f.radius * f.radius - d * d).max(0.0).sqrt()) as i32;
        Rectangle { x: inset as i16, y: y as i16, width: (f.w as i32 - 2 * inset).max(1) as u16, height: 1 }
    }).collect()
}

impl Screen for Label {
    /// Every picture goes through the X connection.
    const FPS: u32 = 30;

    fn place(&mut self) -> Place {
        if let Err(e) = self.find() {
            eprintln!("label: {e}");
        }
        Place { scale: self.scale, width: self.area.2 as f32, glass: self.use_glass }
    }

    fn lines(&mut self, text: &str, width: f32, scale: f32) -> usize {
        self.text.lines(text, width, scale)
    }

    fn text(&mut self, text: &str, width: f32, scale: f32) -> Mask {
        self.text.draw(text, width, scale)
    }

    fn show(&mut self, f: &Frame) {
        if let Err(e) = self.put(f) {
            eprintln!("label: {e}");
        }
    }

    fn hide(&mut self) {
        for c in self.glass.iter().chain([&self.plain]) {
            _ = self.conn.unmap_window(c.win);
        }
        _ = self.conn.flush();
    }
}
