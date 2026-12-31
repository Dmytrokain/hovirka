//! The languages, and downloading their models.

use std::collections::HashMap;
use std::ffi::c_char;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use super::{arg, change, give, hotkeys, js};
use crate::keys::Bind;
use crate::langs::{self, Model};
use crate::tr::fill;
use crate::{models, platform, settings};

#[derive(Default)]
struct Download {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}

static DOWNLOADS: Mutex<Option<HashMap<&'static str, Arc<Download>>>> = Mutex::new(None);

pub(super) enum Status {
    Ready,
    Downloading(f64),
    Failed(String),
}

/// Whether the model is there; starts downloading it if not.
pub(super) fn status(m: &'static Model) -> Status {
    if models::find(m).is_some() {
        return Status::Ready;
    }
    let mut all = DOWNLOADS.lock().unwrap();
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(d) = all.get(m.name) {
        match d.result.lock().unwrap().clone() {
            None => return Status::Downloading((d.bytes.load(Relaxed) as f64 / m.bytes as f64).min(1.0)),
            Some(Err(e)) => return Status::Failed(e),
            Some(Ok(())) => {} // deleted since: again
        }
    }
    let d = Arc::new(Download::default());
    all.insert(m.name, d.clone());
    std::thread::spawn(move || {
        let r = models::download(m, |n| d.bytes.store(n, Relaxed));
        *d.result.lock().unwrap() = Some(r);
    });
    Status::Downloading(0.0)
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_languages() -> *mut c_char {
    let all: Vec<String> = langs::all().iter().map(|(code, name)| format!("{{\"code\":{},\"name\":{}}}", js(code), js(name))).collect();
    give(format!("[{}]", all.join(",")))
}

/// Adds a language with the first free key.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_language(code: *const c_char) {
    let code = arg(code);
    change(|s| {
        let free = s.free_key();
        if let (Some(key), Some(_), false) = (free, langs::name(&code), s.binds.iter().any(|b| b.lang == code)) {
            s.binds.push(Bind { key, lang: code });
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_language(index: i32) {
    // The places of the others change, so what was said about a key no longer fits.
    hotkeys::forget();
    change(|s| {
        if (index as usize) < s.binds.len() {
            s.binds.remove(index as usize);
        }
    });
}

/// Tries a failed download again.
#[unsafe(no_mangle)]
pub extern "C" fn tad_retry(index: i32) {
    let s = settings::get();
    let Some(b) = s.binds.get(index as usize) else { return };
    if let Some(m) = langs::models_for(&[b.lang.as_str()])[0] {
        DOWNLOADS.lock().unwrap().get_or_insert_with(HashMap::new).remove(m.name);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_delete_unused() {
    let s = settings::get();
    let wanted = langs::models_for(&s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
    let used: Vec<&Model> = wanted.iter().flatten().copied().collect();
    for m in models::unused(&used) {
        if let Err(e) = models::delete(m) {
            platform::message(&fill("Can't delete a model: {error}", &[("error", &e.to_string())]));
        }
    }
}
