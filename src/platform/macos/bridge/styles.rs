//! The user's own styles, and trying one.

use std::ffi::c_char;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::{arg, change, give, js, tad_ui_refresh};
use crate::cloud::{self, Target};
use crate::settings::{self, Settings};
use crate::text::{ask, sentence};
use crate::tr::tr;
use crate::words;

pub(super) struct Trial {
    /// The style that was tried, as the window sent it, and who was asked.
    name: String,
    how: String,
    /// The sample, in the language the windows spoke then.
    said: &'static str,
    to: Target,
    result: Option<Result<String, String>>,
    /// So that a late answer to an earlier try is dropped.
    round: u64,
}

pub(super) static TRIAL: Mutex<Option<Trial>> = Mutex::new(None);

pub(super) static ROUNDS: AtomicU64 = AtomicU64::new(0);

/// Rewrites the sample as if the style had been asked for aloud. Takes seconds.
#[unsafe(no_mangle)]
pub extern "C" fn tad_try_style(name: *const c_char, how: *const c_char) {
    let (name, how) = (arg(name), arg(how));
    let s = settings::get();
    let to = Target::of(&s);
    let request = ask::in_style(&name, &how);
    let round = ROUNDS.fetch_add(1, Relaxed) + 1;
    let result = (!s.cloud).then(|| Err(tr("Switch on rewriting with AI above to try it.").to_string()));
    let said = tr(ask::EXAMPLE);
    *TRIAL.lock().unwrap() = Some(Trial { name, how, said, to: to.clone(), result, round });
    if !s.cloud {
        return;
    }
    std::thread::spawn(move || {
        let r = cloud::ask(&to, said, &request).map_err(|e| sentence(&e));
        if let Some(t) = TRIAL.lock().unwrap().as_mut().filter(|t| t.round == round) {
            t.result = Some(r);
        }
        super::super::on_main(|_| unsafe { tad_ui_refresh() });
    });
}

/// What is wrong with a style; empty if nothing is.
#[unsafe(no_mangle)]
pub extern "C" fn tad_style_error(name: *const c_char, how: *const c_char) -> *mut c_char {
    give(tr(ask::style_error(&arg(name), &arg(how)).unwrap_or("")).to_string())
}

/// The user's styles, "name = how" in each line.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_styles(text: *const c_char) {
    let text = arg(text);
    change(|s| s.styles = words::lines(&text));
}

/// What the window shows of them. An answer from another service than `to` isn't.
pub(super) fn state(s: &Settings, to: &Target) -> String {
    let styles: Vec<String> = s
        .styles
        .iter()
        .map(|e| {
            let (name, how) = e.split_once('=').unwrap_or((e, ""));
            format!("{{\"name\":{},\"how\":{}}}", js(name.trim()), js(how.trim()))
        })
        .collect();
    let trial = TRIAL.lock().unwrap().as_ref().filter(|t| t.to == *to).map_or("null".to_string(), |t| {
        let (answer, error) = match &t.result {
            Some(Ok(a)) => (a.as_str(), ""),
            Some(Err(e)) => ("", e.as_str()),
            None => ("", ""),
        };
        format!(
            "{{\"name\":{},\"how\":{},\"said\":{},\"busy\":{},\"answer\":{},\"error\":{}}}",
            js(&t.name), js(&t.how), js(t.said), t.result.is_none(), js(answer), js(error)
        )
    });
    format!("\"styles\":[{}],\"trial\":{trial}", styles.join(","))
}
