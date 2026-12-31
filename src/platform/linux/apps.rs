//! The programs the user has open, to choose one for a rule.

use x11rb::connection::Connection;
use x11rb::properties::WmClass;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};

/// Their names as `active_app` gives them, each once, in alphabetical order, without this one. Empty if the system
/// can't tell. May take a while: not for a window's frame.
#[allow(dead_code)]
pub fn open_apps() -> Vec<String> {
    let mut apps = classes().unwrap_or_default();
    apps.retain(|a| !a.trim().is_empty() && !a.to_lowercase().starts_with("hovirka")); // not translated
    apps.sort_by_key(|a| a.to_lowercase());
    apps.dedup_by_key(|a| a.to_lowercase());
    apps
}

/// The classes of the windows the window manager lists. Over a connection of its own, as the settings' process
/// doesn't watch the keys.
fn classes() -> Option<Vec<String>> {
    let (conn, screen) = x11rb::connect(None).ok()?;
    let root = conn.setup().roots[screen].root;
    let property = conn.intern_atom(false, b"_NET_CLIENT_LIST").ok()?.reply().ok()?.atom;
    let value = conn.get_property(false, root, property, AtomEnum::WINDOW, 0, u32::MAX).ok()?.reply().ok()?;
    let class = |window| {
        // A window may have closed by now.
        let class = WmClass::get(&conn, window).ok()?.reply().ok()??;
        Some(String::from_utf8_lossy(class.class()).into_owned())
    };
    Some(value.value32()?.filter_map(class).collect())
}
