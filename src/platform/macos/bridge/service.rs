//! The service that rewrites: its API key, and trying the user's own server.

use std::ffi::c_char;
use std::sync::Mutex;

use super::{arg, change};
use crate::cloud::{self, Service, Target};
use crate::{api_key, settings};

/// What the window knows of a service's key in the Keychain. The system may ask the user before it answers, so every
/// read and change is on a thread of its own, and the state has only what the last one found. Never the key itself.
pub(super) struct ApiKey {
    /// Whether one is kept; None until the Keychain has answered.
    pub(super) saved: Option<bool>,
    pub(super) busy: bool,
    pub(super) problem: String,
}

pub(super) const NO_KEY: ApiKey = ApiKey { saved: None, busy: false, problem: String::new() };

/// In the order of `Service::ALL`, so that what is found for one service is never shown for another.
pub(super) static KEY: Mutex<[ApiKey; 3]> = Mutex::new([NO_KEY; 3]);

/// Saves or removes the key, if asked, then looks whether there is one.
pub(super) fn ask_store(service: Service, change: Option<Option<String>>) {
    let i = service as usize;
    {
        let mut keys = KEY.lock().unwrap();
        // A look while a change is under way would lose what that one finds.
        if change.is_none() && keys[i].busy {
            return;
        }
        keys[i].busy = true;
    }
    if change.is_some() && service == Service::Server {
        forget_test();
    }
    std::thread::spawn(move || {
        let of = Target { service, ..Target::of(&settings::get()) };
        let r = change.map_or(Ok(()), |v| api_key::save(&of, v.as_deref()));
        let saved = Some(api_key::read(&of).is_some());
        KEY.lock().unwrap()[i] = ApiKey { saved, busy: false, problem: r.err().unwrap_or_default() };
    });
}

pub(super) struct Test {
    /// What was tried; None if nothing was, or it no longer counts.
    pub(super) of: Option<Target>,
    pub(super) result: Option<Result<(), String>>,
    /// So that a late answer to an earlier try is dropped.
    pub(super) round: u64,
}

pub(super) static TEST: Mutex<Test> = Mutex::new(Test { of: None, result: None, round: 0 });

pub(super) fn forget_test() {
    let mut t = TEST.lock().unwrap();
    t.of = None;
    t.round += 1;
}

/// The place in `Service::ALL`; the choice is what the window shows, so a key typed for one never goes to another.
pub(super) fn service(i: i32) -> Service {
    usize::try_from(i).ok().and_then(|i| Service::ALL.get(i).copied()).unwrap_or(Service::Claude)
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_service(i: i32) {
    change(|s| s.service = service(i));
    ask_store(service(i), None);
}

/// Looks whether there is a key, for a window that opens.
#[unsafe(no_mangle)]
pub extern "C" fn tad_read_key() {
    ask_store(settings::get().service, None);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_save_key(of: i32, key: *const c_char) {
    let key = arg(key).trim().to_string();
    if !key.is_empty() {
        ask_store(service(of), Some(Some(key)));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_key(of: i32) {
    ask_store(service(of), Some(None));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_server(address: *const c_char) {
    let address = arg(address).trim().to_string();
    forget_test();
    change(|s| s.server = address);
    // The key is for the address it was given with.
    ask_store(Service::Server, None);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_model(model: *const c_char) {
    let model = arg(model).trim().to_string();
    forget_test();
    change(|s| s.model = model);
}

/// Tries the server with the key just typed, or else the one kept. May take a minute, so on a thread of its own.
#[unsafe(no_mangle)]
pub extern "C" fn tad_test(key: *const c_char) {
    let typed = arg(key).trim().to_string();
    let to = Target::of(&settings::get());
    let round = {
        let mut t = TEST.lock().unwrap();
        t.round += 1;
        (t.of, t.result) = (Some(to.clone()), None);
        t.round
    };
    std::thread::spawn(move || {
        let key = if typed.is_empty() { api_key::read(&to) } else { Some(typed) };
        let r = cloud::test(&to, key.as_deref());
        let mut t = TEST.lock().unwrap();
        if t.round == round {
            t.result = Some(r);
        }
    });
}
