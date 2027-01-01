//! The conversations as the Mac's window and panel see them. The app records them, and they are asked and watched
//! through the same two files as elsewhere. Reading the saved ones is for a thread beside the main one: see `Talks.swift`.

use std::ffi::c_char;
use std::sync::{LazyLock, Mutex};

use serde_json::{Value, json};

use super::service::KEY;
use super::{arg, change, give, hear};
use crate::cloud::{Service, Target};
use crate::settings::{self, one_line};
use crate::talk::store::{Change, Keep, Listing, Store, Talk, stamp, when};
use crate::talk::sum::{self, Point};
use crate::talk::tidy;
use crate::talk::wire::{self, Order};
use crate::talk::{Line, Who, time};
use crate::tr::{self, fill, tr};
use crate::{clock, controller};

static LISTING: LazyLock<Mutex<Listing>> = LazyLock::new(Default::default);

struct Summaries {
    /// The conversation whose summary is being made.
    making: Option<String>,
    /// The one whose summary couldn't be made, and why.
    failed: Option<(String, String)>,
}

/// The same for tidying up, with the part being made and how many there are.
struct Tidying {
    making: Option<(String, usize, usize)>,
    failed: Option<(String, String)>,
}

static TIDYING: Mutex<Tidying> = Mutex::new(Tidying { making: None, failed: None });

static SUMMARIES: Mutex<Summaries> = Mutex::new(Summaries { making: None, failed: None });

fn store() -> Store {
    Store { folder: controller::talks_folder() }
}

fn who(side: i32) -> Who {
    if side == 0 { Who::Me } else { Who::Others }
}

/// An empty text if all went well.
fn outcome(r: Result<(), String>) -> *mut c_char {
    give(r.err().unwrap_or_default())
}

/// What the app is doing about a conversation, and about a summary. It reads one tiny file.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_now() -> *mut c_char {
    let now = wire::now(&controller::talks_folder());
    let to = Target::of(&settings::get());
    // The user's own server may need no key. An unknown one is taken to be there.
    let able = to.url().is_ok() && (to.service == Service::Server || KEY.lock().unwrap()[to.service as usize].saved != Some(false));
    let summaries = SUMMARIES.lock().unwrap();
    let (failed_id, failed) = summaries.failed.clone().unwrap_or_default();
    let tidying = TIDYING.lock().unwrap();
    let (untidied_id, untidied) = tidying.failed.clone().unwrap_or_default();
    let (tidying_id, n, parts) = tidying.making.clone().unwrap_or_default();
    let all = json!({
        "id": now.id,
        "recording": now.recording,
        "paused": now.paused,
        "finishing": now.finishing,
        "time": time(now.secs),
        "mine": now.levels[0],
        "others": now.levels[1],
        "quiet": now.others_quiet,
        "problem": now.problem,
        "able": able,
        "server": to.service == Service::Server,
        "unencrypted": to.unencrypted(),
        "who": tr(to.service.who()),
        "making": summaries.making.clone().unwrap_or_default(),
        "failedId": failed_id,
        "failed": failed,
        "tidying": tidying_id,
        "tidyPart": fill("Tidying up, part {n} of {all}…", &[("n", &n.to_string()), ("all", &parts.to_string())]),
        "untidiedId": untidied_id,
        "untidied": untidied,
    });
    give(all.to_string())
}

/// The saved conversations, the newest first.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talks() -> *mut c_char {
    let mut list = LISTING.lock().unwrap();
    list.look(&store());
    let all: Vec<Value> = list.all.iter().map(|e| json!({"id": e.id, "title": if e.title.is_empty() { tr("Conversation") } else { &e.title }, "named": e.title, "about": e.about()})).collect();
    give(Value::from(all).to_string())
}

/// A conversation, if its file changed since it had the version `have`: an hour of talk is a thousand lines.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk(id: *const c_char, have: *const c_char) -> *mut c_char {
    let (id, have) = (arg(id), arg(have));
    let store = store();
    // The names and dates in it are in the language of now.
    let version = stamp(&store.folder.join(format!("{id}.talk"))).map(|s| format!("{s:?} {}", tr::now().code()));
    if version.as_ref() == Some(&have) {
        return give(json!({"gone": false, "same": true}).to_string());
    }
    let talk = version.and_then(|v| store.read(&id).map(|t| shown(&t, v)));
    give(json!({"gone": talk.is_none(), "same": false, "talk": talk}).to_string())
}

/// A conversation as the window shows it.
fn shown(talk: &Talk, version: String) -> Value {
    let side = |w: Who| i32::from(w == Who::Others);
    let lines = |all: &[Line]| -> Vec<Value> { all.iter().map(|l| json!({"side": side(l.who), "from": l.from, "time": time(l.from), "text": l.text})).collect() };
    let tidy = talk.tidy.as_ref().map(|t| json!({
        "note": fill("Tidied up by AI: {who}, {when}", &[("who", &t.by), ("when", &when(&t.made))]),
        "lines": lines(&t.lines),
    }));
    let point = |p: &Point| json!({"text": p.text, "at": p.at, "time": p.at.map(time).unwrap_or_default()});
    let summary = talk.summary.as_ref().map(|s| {
        let todo: Vec<Value> = s.todo.iter().enumerate().map(|(i, t)| {
            let mut v = point(&t.what);
            let of = [Who::Me, Who::Others].into_iter().find(|&w| talk.name(w) == t.who);
            v["who"] = json!(t.who);
            v["side"] = json!(of.map_or(-1, side));
            v["done"] = json!(talk.done.contains(&i));
            v
        }).collect();
        json!({
            "note": fill("{who}, {when}. It can be wrong, so check what matters against the conversation.", &[("who", &s.by), ("when", &when(&s.made))]),
            "short": s.short,
            "points": s.points.iter().map(point).collect::<Vec<_>>(),
            "agreed": s.agreed.iter().map(point).collect::<Vec<_>>(),
            "todo": todo,
        })
    });
    json!({
        "id": talk.id,
        "version": version,
        "title": talk.title,
        "me": talk.me,
        "others": talk.others,
        "meName": talk.name(Who::Me),
        "othersName": talk.name(Who::Others),
        "file": talk.file_name(),
        "lines": lines(&talk.lines),
        "tidy": tidy,
        "mended": talk.mended,
        "summary": summary,
    })
}

/// 1 pause, 2 resume, 3 finish. Returns why it couldn't be asked, or an empty text.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_order(order: i32) -> *mut c_char {
    let order = match order {
        1 => Order::Pause,
        2 => Order::Resume,
        _ => Order::Finish,
    };
    controller::order_talk(order);
    outcome(Ok(()))
}

/// Asks the app to record once the devices of the bars are closed, as it opens the same ones.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_start() {
    let closing = hear::close();
    std::thread::spawn(move || {
        closing.into_iter().for_each(|t| _ = t.join());
        controller::order_talk(Order::Start);
    });
}

/// Writes a corrected line, if it changed. `tidied`: whether it's one of the tidied lines. `side`, `from` and `was`: what it was when the typing began.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_fix(id: *const c_char, tidied: bool, side: i32, from: f32, was: *const c_char, text: *const c_char) -> *mut c_char {
    let (id, was, text) = (arg(id), arg(was), arg(text));
    let typed = one_line(&text);
    if typed.is_empty() || text == was {
        return outcome(Ok(()));
    }
    // Read again, as the app may have added to it.
    let store = store();
    let place = store.read(&id).and_then(|t| t.place(tidied, who(side), from, &was));
    outcome(place.map_or(Ok(()), |n| store.add(&id, &if tidied { Change::FixTidied(n, typed) } else { Change::Fix(n, typed) })))
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_title(id: *const c_char, title: *const c_char) -> *mut c_char {
    let typed = one_line(&arg(title));
    outcome(if typed.is_empty() { Ok(()) } else { store().add(&arg(id), &Change::Title(typed)) })
}

/// An emptied name goes back to the usual one.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_name(id: *const c_char, side: i32, name: *const c_char) -> *mut c_char {
    outcome(store().add(&arg(id), &Change::Name(who(side), one_line(&arg(name)))))
}

/// Something to do, by its place in the summary.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_done(id: *const c_char, index: i32, done: bool) -> *mut c_char {
    outcome(store().add(&arg(id), &Change::Done(index.max(0) as usize, done)))
}

/// Never the one being recorded.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_delete(id: *const c_char) -> *mut c_char {
    let id = arg(id);
    let now = wire::now(&controller::talks_folder());
    outcome(if now.recording && now.id == id { Ok(()) } else { store().delete(&id) })
}

/// Everything as text, to copy or save; empty if there is no such conversation. `original`: not the tidied words.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_text(id: *const c_char, original: bool) -> *mut c_char {
    give(store().read(&arg(id)).map_or_else(String::new, |t| if original { t.text() } else { t.tidied_text() }))
}

/// Only the summary, to copy.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_summary_text(id: *const c_char) -> *mut c_char {
    give(store().read(&arg(id)).map_or_else(String::new, |t| t.summary_text()))
}

/// Makes the summary of this conversation on a thread of its own, and writes it there. One at a time.
#[unsafe(no_mangle)]
pub extern "C" fn tad_sum_make(id: *const c_char) {
    let id = arg(id);
    {
        let mut s = SUMMARIES.lock().unwrap();
        if s.making.is_some() {
            return;
        }
        (s.making, s.failed) = (Some(id.clone()), None);
    }
    let to = Target::of(&settings::get());
    std::thread::spawn(move || {
        let store = store();
        // A conversation deleted meanwhile stays deleted, and nobody sees what failed then.
        let made = store.read(&id).map_or(Ok(()), |talk| sum::make(&to, &talk, &clock::stamp()).and_then(|m| store.add(&id, &Change::Summary(m))));
        let mut s = SUMMARIES.lock().unwrap();
        (s.making, s.failed) = (None, made.err().map(|e| (id, e)));
    });
}

/// Tidies up the words of this conversation on a thread of its own, and writes them there. One at a time.
#[unsafe(no_mangle)]
pub extern "C" fn tad_tidy_make(id: *const c_char) {
    let id = arg(id);
    {
        let mut t = TIDYING.lock().unwrap();
        if t.making.is_some() {
            return;
        }
        (t.making, t.failed) = (Some((id.clone(), 1, 1)), None);
    }
    let to = Target::of(&settings::get());
    std::thread::spawn(move || {
        let store = store();
        let part = |n, all| {
            TIDYING.lock().unwrap().making = Some((id.clone(), n, all));
            store.has(&id)
        };
        let made = store.read(&id).map_or(Ok(()), |talk| tidy::make(&to, &talk, &clock::stamp(), part).and_then(|t| store.add(&id, &Change::Tidied(t))));
        let mut t = TIDYING.lock().unwrap();
        (t.making, t.failed) = (None, made.err().map(|e| (id, e)));
    });
}

/// How many saved conversations the chosen time to keep them would delete. Reads them all.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talks_doomed() -> i32 {
    let keep = settings::get().talk_keep;
    if keep == Keep::Always {
        return 0;
    }
    let now = wire::now(&controller::talks_folder());
    let recorded = now.recording.then_some(now.id.as_str());
    store().old(keep, clock::now().days, true, recorded).len() as i32
}

/// Empty to detect it for each phrase.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_talk_lang(code: *const c_char) {
    let code = arg(code);
    change(|s| s.talk_lang = (!code.is_empty()).then_some(code));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_talk_remind(on: bool) {
    change(|s| s.talk_remind = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_talk_echo(on: bool) {
    change(|s| s.talk_echo = on);
}

/// The place in `Keep::ALL`.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_talk_keep(i: i32) {
    if let Some(&keep) = usize::try_from(i).ok().and_then(|i| Keep::ALL.get(i)) {
        change(|s| s.talk_keep = keep);
    }
}
