//! The state of the app, as the windows see it.

use std::ffi::c_char;

use super::hotkeys::{self, keep_chosen};
use super::languages::{Status, status};
use super::name::{HEARING, keep_heard};
use super::service::{KEY, TEST};
use super::{give, js, look_tab, slang, styles, words_tab};
use crate::cloud::{Service, Target};
use crate::features::{self, Feature, State};
use crate::keys::Hotkey;
use crate::langs::{self, Model};
use crate::platform::{self, Access};
use crate::settings::{self, NEWS, Settings};
use crate::text::ask;
use crate::tr::{self, tr};
use crate::{controller, models};

fn access(a: Access) -> &'static str {
    match a {
        Access::Granted => "granted",
        Access::NotAsked => "notAsked",
        Access::Denied => "denied",
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_state() -> *mut c_char {
    keep_heard();
    keep_chosen();
    let s = settings::get();
    let permissions = platform::permissions();
    let permitted = permissions.iter().all(|p| p.access == Access::Granted);
    let listening = platform::listening();
    let perms: Vec<String> = permissions
        .iter()
        .map(|p| format!("{{\"need\":{},\"name\":{},\"why\":{},\"access\":{}}}", p.need as i32, js(p.name), js(p.why), js(access(p.access))))
        .collect();
    let wanted = langs::models_for(&s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
    let binds: Vec<String> = s
        .binds
        .iter()
        .zip(&wanted)
        .enumerate()
        .map(|(i, (b, m))| {
            let (st, progress, error) = match m.map(status) {
                Some(Status::Ready) => ("ready", 1.0, String::new()),
                Some(Status::Downloading(p)) => ("downloading", p, String::new()),
                Some(Status::Failed(e)) => ("failed", 0.0, e),
                None => ("failed", 0.0, tr("Unknown language").into()),
            };
            format!(
                "{{\"index\":{i},\"key\":{},\"keyName\":{},\"custom\":{},\"lang\":{},\"langName\":{},\"status\":\"{st}\",\"progress\":{progress:.3},\"error\":{},\"mb\":{}}}",
                js(&b.key.name()),
                js(&b.key.shown()),
                Hotkey::first(i).is_some_and(|first| first != b.key),
                js(&b.lang),
                js(tr(langs::name(&b.lang).unwrap_or("?"))),
                js(&error),
                m.map_or(0, |m| m.bytes / 1_000_000)
            )
        })
        .collect();
    let all_ready = s.binds.len() == wanted.len() && wanted.iter().all(|m| m.is_some_and(|m| models::find(m).is_some()));
    let used: Vec<&Model> = wanted.iter().flatten().copied().collect();
    let more = state_of_new(&s);
    // Only to show them: never to a file or a log.
    let recent: Vec<String> = controller::recent().iter().map(|t| js(t)).collect();
    let keys = KEY.lock().unwrap();
    let key = &keys[s.service as usize];
    let guide = state_of_guide(&s, key.saved);
    let rows = words_tab::state(&s);
    give(format!(
        "{{{},\"ready\":{},\"listening\":{listening},\"permitted\":{permitted},\"languagesReady\":{all_ready},\"paused\":{},\"permissions\":[{}],\"binds\":[{}],\"canAdd\":{},\"live\":{},\"mic\":{},\"autostart\":{},\"greet\":{},\"sounds\":{},\"moving\":{},\"milestones\":{},\"recent\":[{}],\"unused\":{},\"handsFree\":{},\"commands\":{},\"fillers\":{},\"undoName\":{},{rows},{guide},\"cloud\":{},\"keySaved\":{},\"keyBusy\":{},\"keyError\":{},{more}}}",
        state_of_talks(&s),
        listening && permitted && all_ready && !s.binds.is_empty(),
        controller::paused(),
        perms.join(","),
        binds.join(","),
        s.free_key().is_some(),
        s.live,
        js(s.mic.as_deref().unwrap_or("")),
        platform::autostart(),
        s.greet,
        s.sounds as usize,
        s.moving,
        s.milestones,
        recent.join(","),
        models::unused(&used).len(),
        s.hands_free,
        s.commands,
        s.fillers,
        js(&s.undo_key.map_or_else(String::new, |k| k.shown())),
        s.cloud,
        key.saved.map_or("null", |on| if on { "true" } else { "false" }),
        key.busy,
        js(&key.problem)
    ))
}

/// The settings of the conversations.
fn state_of_talks(s: &Settings) -> String {
    format!(
        "\"talkLang\":{},\"talkRemind\":{},\"talkEcho\":{},\"talkKeep\":{}",
        js(s.talk_lang.as_deref().unwrap_or("")),
        s.talk_remind,
        s.talk_echo,
        s.talk_keep as usize
    )
}

/// The language of the windows, the list of features and the tip about one.
fn state_of_guide(s: &Settings, key: Option<bool>) -> String {
    let all: Vec<String> = Feature::ALL
        .iter()
        .map(|&f| {
            let (state, sets) = match f.state(s, key) {
                State::Always => ("", 0),
                State::Off => ("off", 0),
                State::On => ("on", 0),
                State::Sets(n) => ("sets", n),
                State::NeedsKey => ("key", 0),
            };
            let tab = f.section().map_or("null".into(), js);
            format!("{{\"id\":{},\"name\":{},\"about\":{},\"tab\":{tab},\"state\":\"{state}\",\"sets\":{sets}}}", js(f.id()), js(f.name()), js(f.about()))
        })
        .collect();
    let tip = features::tip(s).map_or("null".into(), |(f, text)| format!("{{\"id\":{},\"text\":{},\"tab\":{}}}", js(f.id()), js(text), f.section().map_or("null".into(), js)));
    let chosen = s.ui.map_or("", tr::Ui::code);
    format!("\"ui\":{},\"uiChosen\":{},\"features\":[{}],\"tip\":{tip}", js(tr::now().code()), js(chosen), all.join(","))
}

/// The part of the state for rewriting, the name and the news.
fn state_of_new(s: &Settings) -> String {
    let to = Target::of(s);
    let url_error = if s.server.is_empty() || s.service != Service::Server { String::new() } else { to.url().err().unwrap_or_default() };
    let (testing, ok, error) = {
        let t = TEST.lock().unwrap();
        match (t.of.as_ref() == Some(&to), &t.result) {
            (false, _) => (false, false, String::new()),
            (true, None) => (true, false, String::new()),
            (true, Some(r)) => (false, r.is_ok(), r.clone().err().unwrap_or_default()),
        }
    };
    let letters = s.name.chars().filter(|c| c.is_alphanumeric()).count();
    let h = HEARING.lock().unwrap();
    // Only the languages one can ask in, and only once their model is there.
    let names: Vec<String> = s
        .binds
        .iter()
        .filter(|b| letters >= 3 && !ask::names(&b.lang).is_empty())
        .filter(|b| langs::models_for(&[b.lang.as_str()])[0].is_some_and(|m| models::find(m).is_some()))
        .map(|b| {
            let heard = s.heard.iter().filter_map(|e| e.split_once('=')).find(|(l, _)| l.trim() == b.lang).map_or("", |(_, n)| n);
            let problem = h.problem.as_ref().filter(|p| p.0 == b.lang).map_or("", |p| p.1.as_str());
            format!("{{\"lang\":{},\"langName\":{},\"heard\":{},\"problem\":{}}}", js(&b.lang), js(tr(langs::name(&b.lang).unwrap_or("?"))), js(heard), js(problem))
        })
        .collect();
    let (styles, slang, keys, look) = (styles::state(s, &to), slang::state(s), hotkeys::state(), look_tab::state(&s.look));
    format!(
        "{styles},{slang},{keys},\"look\":{look},\"service\":{},\"server\":{},\"model\":{},\"urlError\":{},\"staysHere\":{},\"unencrypted\":{},\"testing\":{testing},\"testOk\":{ok},\"testError\":{},\"name\":{},\"nameShort\":{},\"names\":[{}],\"saying\":{},\"news\":{}",
        s.service as usize,
        js(&s.server),
        js(&s.model),
        js(&url_error),
        !s.server.is_empty() && to.stays_here(),
        to.unencrypted(),
        js(&error),
        js(&s.name),
        !s.name.is_empty() && letters < 3,
        names.join(","),
        js(h.now.as_ref().map_or("", |n| n.0.as_str())),
        js(NEWS)
    )
}
