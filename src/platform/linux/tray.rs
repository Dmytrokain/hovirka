//! The tray icon. GNOME shows it only with an extension; starting the app again opens the settings anyway.

use std::sync::OnceLock;

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem};

use super::{APP, single};
use crate::controller;
use crate::tr::tr;

struct Tray;

static HANDLE: OnceLock<Handle<Tray>> = OnceLock::new();

pub fn start() {
    match Tray.spawn() {
        Ok(h) => _ = HANDLE.set(h),
        Err(e) => eprintln!("no tray icon: {e}"),
    }
}

/// The desktop keeps the menu as it was built, so this has it built again.
pub fn update() {
    if let Some(h) = HANDLE.get() {
        h.update(|_| {});
    }
}

fn item(label: &str, enabled: bool, activate: fn()) -> MenuItem<Tray> {
    StandardItem { label: label.into(), enabled, activate: Box::new(move |_, _| activate()), ..Default::default() }.into()
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "hovirka".into()
    }

    fn title(&self) -> String {
        APP.into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let png = eframe::icon_data::from_png_bytes(include_bytes!("../../../res/icon.png"));
        let Ok(i) = png else { return Vec::new() };
        let argb = i.rgba.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
        vec![Icon { width: i.width as i32, height: i.height as i32, data: argb }]
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        controller::open_settings();
    }

    fn menu(&self) -> Vec<MenuItem<Tray>> {
        let mut m: Vec<_> = controller::summary().iter().map(|l| item(l, false, || {})).collect();
        m.push(MenuItem::Separator);
        m.push(item(tr("Settings…"), true, controller::open_settings));
        // Always on: the menu isn't rebuilt when there is a first text.
        m.push(item(tr("Type last text again"), true, || {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(300)); // until the focus is back
                controller::type_last_again();
            });
        }));
        m.push(item(tr("Quit"), true, || single::exit()));
        m
    }
}
