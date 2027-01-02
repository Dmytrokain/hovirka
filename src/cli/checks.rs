//! Checks without the hotkeys: `cargo run --release --features checks -- --live uk speech.wav`. Never in a released build.

use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use crate::audio::{self, Resampler};
use crate::keys::{Bind, Hotkey};
use crate::recog::{self, Job, Outcome};
use crate::settings::Settings;
use crate::talk::record::{Event, Recording};
use crate::text::{self, Typed};
use crate::{cloud, langs, models, platform, settings};

/// None if it's none of the checks.
pub fn run(args: &[String]) -> Option<Result<(), String>> {
    Some(match (args[0].as_str(), args.len()) {
        ("--file", 3..) => files(&args[1], &args[2..]),
        ("--live", 3) => live(&args[1], &args[2]),
        ("--asks", 4..) => asks(&args[1], &args[2], &args[3..]),
        ("--talk", 4) => talk(&args[1], &args[2], &args[3]),
        ("--record", 3) => record(&args[1], &args[2]),
        ("--type", 2) => {
            println!("typing in 3 seconds");
            std::thread::sleep(Duration::from_secs(3));
            platform::type_text(&args[1]);
            Ok(())
        }
        ("--rewrite", 3) => rewrite(&args[1], &args[2]),
        ("--mic-test", _) => mic_test(),
        // Fails as the app could, with a text in the error's words.
        ("--fail", _) => {
            crate::crash::watch(args.get(1).is_some_and(|a| a == "window"));
            let said = String::from("Таємні слова");
            println!("{}", &said[..1]);
            Ok(())
        }
        _ => return None,
    })
}

/// What would be typed.
fn finished(t: &str, lang: &str) -> String {
    match text::finish(t, lang, None, &settings::get()) {
        Typed::Text(t) => t,
        Typed::Undo => "(takes back the last text)".into(),
        Typed::Ask { said, request, .. } => format!("{said}\n(asks to rewrite it: {request})"),
    }
}

/// What would be typed if `said` were dictated with rewriting switched on, and how long the service took.
fn rewrite(lang: &str, said: &str) -> Result<(), String> {
    let s = Settings { cloud: true, ..settings::get() };
    match text::finish(said, lang, None, &s) {
        Typed::Text(t) => println!("{t}\n(nothing is asked, so nothing is sent)"),
        Typed::Undo => println!("(takes back the last text)"),
        Typed::Ask { said, request, original } => {
            let t0 = Instant::now();
            let to = cloud::Target::of(&s);
            match cloud::ask(&to, &said, &request) {
                Ok(a) => println!("[{:.2} s] {}", t0.elapsed().as_secs_f32(), text::last(&a, None, &s)),
                Err(e) => {
                    println!("{original}");
                    return Err(format!("not rewritten after {:.2} s: {e}", t0.elapsed().as_secs_f32()));
                }
            }
        }
    }
    Ok(())
}

/// Chooses only this language for now, and downloads its model if needed.
fn prepare(lang: &str, live: bool) -> Result<(), String> {
    let model = langs::models_for(&[lang])[0].ok_or("unknown language: see --languages")?;
    if models::find(model).is_none() {
        println!("downloading {}", model.name);
        models::download(model, |_| {})?;
    }
    settings::use_for_now(Settings { binds: vec![Bind { key: Hotkey::first(0).unwrap(), lang: lang.into() }], live, ..settings::get() });
    Ok(())
}

fn files(lang: &str, paths: &[String]) -> Result<(), String> {
    prepare(lang, false)?;
    for p in paths {
        let (rate, x) = read_wav(&std::fs::read(p).map_err(|e| format!("{p}: {e}"))?).ok_or(format!("{p}: unsupported WAV"))?;
        let (tx, rx) = channel();
        let mut rs = Resampler::new(rate);
        _ = tx.send(Job::Begin(lang.into()));
        for c in x.chunks(rate as usize / 100) {
            _ = tx.send(Job::Audio(rs.push(c)));
        }
        _ = tx.send(Job::End);
        drop(tx);
        let t0 = Instant::now(); // includes loading the model
        recog::run(rx, |o| match o {
            Outcome::Text(t, l, _) => println!("[{:.1} s of audio in {:.2} s] {}", x.len() as f32 / rate as f32, t0.elapsed().as_secs_f32(), finished(&t, &l)),
            Outcome::Problem(e) => println!("problem: {e}"),
            Outcome::Live(_) | Outcome::Cancelled => {}
        });
    }
    Ok(())
}

/// Plays a recording in at speaking speed, and shows the live text and how long the final text takes after the end.
fn live(lang: &str, path: &str) -> Result<(), String> {
    prepare(lang, true)?;
    let lang = lang.to_string();
    let (rate, x) = read_wav(&std::fs::read(path).map_err(|e| e.to_string())?).ok_or("unsupported WAV")?;
    let (tx, rx) = channel();
    let t0 = Instant::now();
    let ended = std::sync::Arc::new(std::sync::OnceLock::new());
    let ended_at = ended.clone();
    std::thread::spawn(move || {
        let mut rs = Resampler::new(rate);
        _ = tx.send(Job::Begin(lang));
        for (i, c) in x.chunks(rate as usize / 100).enumerate() {
            std::thread::sleep((t0 + Duration::from_millis(10 * (i as u64 + 1))).saturating_duration_since(Instant::now()));
            _ = tx.send(Job::Audio(rs.push(c)));
        }
        _ = ended_at.set(Instant::now());
        _ = tx.send(Job::End);
    });
    recog::run(rx, |o| match o {
        Outcome::Live(t) => println!("{:5.2} s  {t}", t0.elapsed().as_secs_f32()),
        Outcome::Text(t, l, _) => println!("final, {} ms after the end: {}", ended.get().map_or(0, |e| e.elapsed().as_millis()), finished(&t, &l)),
        Outcome::Problem(e) => println!("problem: {e}"),
        Outcome::Cancelled => {}
    });
    Ok(())
}

/// Plays recordings in at speaking speed, each as if the key was let go `early` ms before the speech ends, and shows
/// the last live text beside the final one, whether each asks for a rewrite, and how long after the key was let go the
/// final text came.
fn asks(lang: &str, early: &str, paths: &[String]) -> Result<(), String> {
    prepare(lang, true)?;
    settings::use_for_now(Settings { cloud: true, ..settings::get() });
    let early: usize = early.parse().map_err(|_| "not a number of ms")?;
    for p in paths {
        let (rate, x) = read_wav(&std::fs::read(p).map_err(|e| format!("{p}: {e}"))?).ok_or(format!("{p}: unsupported WAV"))?;
        let ten = rate as usize / 100;
        let loud = |c: &[f32]| crate::audio::rms(c);
        let most = x.chunks(ten).map(loud).fold(0.0, f32::max);
        let end = x.chunks(ten).rposition(|c| loud(c) > most * 0.03).map_or(0, |i| i + 1);
        let held = end.saturating_sub(early / 10);
        // Silence after the recording, as a microphone would give.
        let x = [x, vec![0.0; rate as usize]].concat();
        let let_go = std::sync::Arc::new(std::sync::OnceLock::new());
        let let_go_at = let_go.clone();
        let (tx, rx) = channel();
        let to = lang.to_string();
        std::thread::spawn(move || {
            let (mut rs, t0) = (Resampler::new(rate), Instant::now());
            _ = tx.send(Job::Begin(to));
            let mut quiet = 0;
            for (i, c) in x.chunks(ten).enumerate() {
                if i == held {
                    _ = let_go_at.set(Instant::now());
                }
                if i >= held && !crate::audio::goes_on(Duration::from_millis(10 * (i - held) as u64), Duration::from_millis(quiet)) {
                    break;
                }
                quiet = if crate::audio::rms(c) < most * 0.03 { quiet + 10 } else { 0 };
                std::thread::sleep((t0 + Duration::from_millis(10 * (i as u64 + 1))).saturating_duration_since(Instant::now()));
                _ = tx.send(Job::Audio(rs.push(c)));
            }
            _ = tx.send(Job::End);
        });
        let asks = |t: Typed| if matches!(t, Typed::Ask { .. }) { "ASKS" } else { "----" };
        let asked = |t: &str| asks(text::finish(t, lang, None, &settings::get()));
        let (mut seen, mut any) = (String::new(), false);
        recog::run(rx, |o| match o {
            Outcome::Live(t) => {
                any |= asked(&t) == "ASKS";
                seen = t;
            }
            Outcome::Text(t, _, live) => println!(
                "{} live {}{} {seen} | final {} {t} | typed {} | {} ms",
                p.rsplit(['/', '\\']).next().unwrap_or(p),
                asked(&seen),
                if any { "+" } else { " " },
                asked(&t),
                asks(text::finish_seen(&t, &live, lang, None, &settings::get())),
                let_go.get().map_or(0, |at| at.elapsed().as_millis())
            ),
            Outcome::Problem(e) => println!("problem: {e}"),
            Outcome::Cancelled => {}
        });
    }
    Ok(())
}

/// Writes down a conversation from two recordings of the same length: `--talk uk,en me.wav others.wav`.
fn talk(langs: &str, me: &str, others: &str) -> Result<(), String> {
    let read = |p: &str| -> Result<Vec<f32>, String> {
        let (rate, x) = read_wav(&std::fs::read(p).map_err(|e| format!("{p}: {e}"))?).ok_or(format!("{p}: unsupported WAV"))?;
        Ok(Resampler::new(rate).push(&x))
    };
    let (mut me, mut others) = (read(me)?, read(others)?);
    let n = me.len().max(others.len());
    me.resize(n, 0.0);
    others.resize(n, 0.0);
    let t0 = Instant::now();
    let mut l = crate::talk::Listener::new(&langs.split(',').map(String::from).collect::<Vec<_>>(), true)?;
    println!("ready in {:.2} s", t0.elapsed().as_secs_f32());
    let show = |l: &mut crate::talk::Listener| {
        while let Some(line) = l.next_line() {
            match line {
                Ok(x) => println!("[{:6.1} {:6.1}] {:?} {}: {}", x.from, x.to, x.who, x.lang, x.text),
                Err(e) => println!("problem: {e}"),
            }
        }
    };
    let t0 = Instant::now();
    for (m, o) in me.chunks(1600).zip(others.chunks(1600)) {
        l.push(m, o);
        show(&mut l);
    }
    l.finish();
    show(&mut l);
    println!("{:.1} s of talk in {:.2} s", n as f32 / 16000.0, t0.elapsed().as_secs_f32());
    Ok(())
}

/// Records a conversation for so long: `--record 30 uk,en`. Opens the microphone and listens to the computer.
fn record(secs: &str, langs: &str) -> Result<(), String> {
    let secs: u64 = secs.parse().map_err(|_| "how many seconds?")?;
    let (tx, rx) = channel();
    let langs = langs.split(',').map(String::from).collect();
    let recording = Recording::start(langs, settings::get().mic.clone(), true, tx)?;
    let end = Instant::now() + Duration::from_secs(secs);
    let mut finished = false;
    loop {
        if !finished && Instant::now() >= end {
            recording.finish();
            finished = true;
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Event::Line(x)) => println!("[{:6.1} {:6.1}] {:?} {}: {}", x.from, x.to, x.who, x.lang, x.text),
            Ok(Event::Now { secs, levels: [me, others], others_quiet }) => {
                println!("{secs:6.1} s  me {me:.2}  others {others:.2}{}", if others_quiet { "  (others quiet)" } else { "" });
            }
            Ok(Event::Problem(e)) => println!("problem: {e}"),
            Ok(Event::Ended(secs, problem)) => {
                println!("ended after {secs:.1} s");
                return problem.map_or(Ok(()), Err);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("the recording went away without ending".into()),
        }
    }
}

/// Opens the microphone for a second and reports timing and level only; nothing is recognized or kept.
fn mic_test() -> Result<(), String> {
    for (_, name) in audio::microphones() {
        println!("found: {name}");
    }
    let (tx, rx) = channel();
    let t0 = Instant::now();
    let s = audio::open(tx, String::new())?;
    println!("opened in {} ms", t0.elapsed().as_millis());
    let (mut n, mut peak, mut first) = (0, 0f32, None);
    while t0.elapsed() < Duration::from_secs(1) {
        if let Ok(Job::Audio(a)) = rx.recv_timeout(Duration::from_millis(50)) {
            first.get_or_insert_with(|| t0.elapsed().as_millis());
            n += a.len();
            peak = a.iter().fold(peak, |p, s| p.max(s.abs()));
        }
    }
    drop(s);
    println!("first audio after {first:?} ms, {n} samples at 16 kHz, peak level {peak:.4}");
    Ok(())
}

fn read_wav(b: &[u8]) -> Option<(u32, Vec<f32>)> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    let (mut i, mut ch, mut rate, mut bits) = (12, 1, 0, 0);
    loop {
        let len = u32_at(i + 4)? as usize;
        match b.get(i..i + 4)? {
            b"fmt " => (ch, rate, bits) = (u16_at(i + 10)?.max(1) as usize, u32_at(i + 12)?, u16_at(i + 22)?),
            b"data" => {
                let d = &b[i + 8..(i + 8 + len).min(b.len())];
                let s: Vec<f32> = match bits {
                    16 => d.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect(),
                    32 => d.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(),
                    _ => return None,
                };
                return Some((rate, s.chunks_exact(ch).map(|f| f.iter().sum::<f32>() / ch as f32).collect()));
            }
            _ => {}
        }
        i += 8 + len + (len & 1);
    }
}
