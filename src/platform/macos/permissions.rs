//! What the user must allow first: Accessibility and the microphone.

use std::process::Command;

use objc2_application_services::{AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_foundation::{CFBoolean, CFDictionary};

use super::{Access, Need, Permission};
use crate::tr::tr;

/// Whether we have the Accessibility permission. `ask`: show the system's request if not.
pub(super) fn trusted(ask: bool) -> bool {
    unsafe {
        let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(ask)]);
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()))
    }
}

fn microphone() -> AVAuthorizationStatus {
    unsafe { AVMediaTypeAudio.map_or(AVAuthorizationStatus::Authorized, |t| AVCaptureDevice::authorizationStatusForMediaType(t)) }
}

pub fn permissions() -> Vec<Permission> {
    let mic = match microphone() {
        AVAuthorizationStatus::Authorized => Access::Granted,
        AVAuthorizationStatus::NotDetermined => Access::NotAsked,
        _ => Access::Denied,
    };
    vec![
        Permission {
            need: Need::Accessibility,
            name: tr("Accessibility"),
            why: tr("To notice the dictation keys and to type the text"),
            access: if trusted(false) { Access::Granted } else { Access::Denied },
        },
        Permission { need: Need::Microphone, name: tr("Microphone"), why: tr("To hear you while you hold a key"), access: mic },
    ]
}

pub fn ask_permission(need: Need) {
    match need {
        Need::Accessibility => {
            // This puts the app in the list, so that the user only has to switch it on.
            trusted(true);
            open_privacy("Privacy_Accessibility"); // not translated
        }
        Need::Microphone if microphone() == AVAuthorizationStatus::NotDetermined => unsafe {
            let done = block2::RcBlock::new(|_: objc2::runtime::Bool| {});
            AVMediaTypeAudio.map(|t| AVCaptureDevice::requestAccessForMediaType_completionHandler(t, &done));
        },
        // Once refused, macOS doesn't ask again.
        Need::Microphone => open_privacy("Privacy_Microphone"), // not translated
    }
}

fn open_privacy(pane: &str) {
    _ = Command::new("/usr/bin/open").arg(format!("x-apple.systempreferences:com.apple.preference.security?{pane}")).spawn();
}
