//! The programs the user has open, to choose one for a rule.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationPolicy, NSWorkspace};

/// Their names as `active_app` gives them, each once, in alphabetical order, without this one. Empty if the system
/// can't tell. May take a while: not for a window's frame.
#[allow(dead_code)]
pub fn open_apps() -> Vec<String> {
    // As in `active_app`, for threads of our own.
    let mut apps: Vec<String> = autoreleasepool(|_| {
        let all = NSWorkspace::sharedWorkspace().runningApplications();
        // Those with a place in the Dock; not the ones behind the scenes or in the menu bar.
        let ordinary = all.iter().filter(|a| a.activationPolicy() == NSApplicationActivationPolicy::Regular);
        ordinary.filter_map(|a| a.localizedName().map(|n| n.to_string())).collect()
    });
    apps.retain(|a| !a.trim().is_empty() && !a.to_lowercase().starts_with("hovirka")); // not translated
    apps.sort_by_key(|a| a.to_lowercase());
    apps.dedup_by_key(|a| a.to_lowercase());
    apps
}
