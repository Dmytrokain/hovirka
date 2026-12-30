//! Command line: `--settings` opens the settings window, and `--quit` closes the running app (the installer uses it).
//! The others are checks that run without the hotkeys. On Windows, pipe the output to see it.

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use crate::audio::{self, Resampler};
use crate::keys::Bind;
use crate::recog::{self, Job, Outcome};
use crate::settings::Settings;
use crate::text::{self, Typed};
use crate::{cloud, langs, models, platform, settings, settings_window};

pub fn run(args: &[String]) -> Result<(), String> {
    match args[0].as_str() {
        "--settings" => settings_window::run(settings_window::Mode::Settings),
        "--setup" => settings_window::run(settings_window::Mode::Setup),
        "--panel" => settings_window::run(settings_window::Mode::Panel),
        "--tour" => settings_window::run(settings_window::Mode::Tour),
        "--news" => settings_window::run(settings_window::Mode::News),
        "--languages" => {
            langs::all().iter().for_each(|(code, name)| println!("{code}\t{name}"));
            Ok(())
        }
        "--file" if args.len() > 2 => files(&args[1], &args[2..]),
        "--live" if args.len() == 3 => live(&args[1], &args[2]),
        "--quit" => {
            platform::quit_running();
            Ok(())
        }
        "--type" if args.len() == 2 => {
            println!("typing in 3 seconds");
            std::thread::sleep(Duration::from_secs(3));
            platform::type_text(&args[1]);
            Ok(())
        }
        "--rewrite" if args.len() == 3 => rewrite(&args[1], &args[2]),
        "--mic-test" => mic_test(),
        #[cfg(not(target_os = "macos"))]
        "--label" => {
            crate::label::start(platform::label);
            crate::label::demo(args.get(1).map_or("Оскільки на день можна було здобути лише вісімнадцять медалей, низка країн не змогла піднятися на п'єдестал. Але кожна з них усе одно привезла додому щось важливе, і про це варто розповісти окремо, бо такі історії запам'ятовуються надовше за цифри.", |t| t));
            Ok(())
        }
        _ => Err("usage: --settings | --setup | --panel | --tour | --news | --languages | --file LANGUAGE speech.wav... | --live LANGUAGE speech.wav | --rewrite LANGUAGE TEXT | --type TEXT | --mic-test | --label [TEXT] | --quit".into()),
    }
}

/// What would be typed.
fn finished(t: &str, lang: &str) -> String {
    match text::finish(t, lang, None, &settings::get()) {
        Typed::Text(t) => t,
        Typed::Undo => "(takes back the last text)".into(),
        Typed::Ask { said, request, .. } => format!("{said}\n(asks to rewrite it: {request})"),
    }
}

/// What would be typed if `said` were dictated with rewriting switched on, and how long Claude took.
fn rewrite(lang: &str, said: &str) -> Result<(), String> {
    let s = Settings { cloud: true, ..settings::get() };
    match text::finish(said, lang, None, &s) {
        Typed::Text(t) => println!("{t}\n(nothing is asked, so nothing is sent)"),
        Typed::Undo => println!("(takes back the last text)"),
        Typed::Ask { said, request, original } => {
            let t0 = Instant::now();
            let to = cloud::Target::of(&s);
            let answer = platform::secret(to.service.key())
                .ok_or("there is no API key, add one in the settings".to_string())
                .and_then(|key| cloud::rewrite(&to, Some(&key), &said, &request));
            match answer {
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
    settings::use_for_now(Settings { binds: vec![Bind { key: 0, lang: lang.into() }], live, ..settings::get() });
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
            Outcome::Text(t, l) => println!("[{:.1} s of audio in {:.2} s] {}", x.len() as f32 / rate as f32, t0.elapsed().as_secs_f32(), finished(&t, &l)),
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
        Outcome::Text(t, l) => println!("final, {} ms after the end: {}", ended.get().map_or(0, |e| e.elapsed().as_millis()), finished(&t, &l)),
        Outcome::Problem(e) => println!("problem: {e}"),
        Outcome::Cancelled => {}
    });
    Ok(())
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
