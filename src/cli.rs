//! Command line: `--quit` closes the running app (used by the installer); the others are checks that run without
//! the hotkeys. This is a windowed program, so pipe its output to see it.

use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use crate::{app, settings};
use crate::audio::{self, Resampler};
use crate::keys::LANGS;
use crate::recog::{self, Job, Outcome};

pub fn run(args: &[String]) -> Result<(), String> {
    match args[0].as_str() {
        "--file" if args.len() > 2 => files(&args[1], &args[2..]),
        "--live" if args.len() == 3 => live(&args[1], &args[2]),
        "--quit" => {
            app::quit_running();
            Ok(())
        }
        "--mic-test" => mic_test(),
        _ => Err("usage: --file en|uk speech.wav... | --live en|uk speech.wav | --mic-test | --quit".into()),
    }
}

fn files(lang: &str, paths: &[String]) -> Result<(), String> {
    let lang_index = LANGS.iter().position(|l| l.code == lang).ok_or("language must be en or uk")?;
    let t0 = Instant::now();
    let m = recog::load()?;
    settings::use_for_now(settings::Settings { live: false, ..settings::get() }); // only the final pass
    println!("models loaded in {:.2} s", t0.elapsed().as_secs_f32());
    for p in paths {
        let (rate, x) = read_wav(&std::fs::read(p).map_err(|e| format!("{p}: {e}"))?).ok_or(format!("{p}: unsupported WAV"))?;
        let (tx, rx) = channel();
        let mut rs = Resampler::new(rate);
        _ = tx.send(Job::Begin(lang_index));
        for c in x.chunks(rate as usize / 100) {
            _ = tx.send(Job::Audio(rs.push(c)));
        }
        _ = tx.send(Job::End);
        drop(tx);
        let t0 = Instant::now();
        recog::run(&m, rx, |o| match o {
            Outcome::Text(t) => println!("[{:.1} s of audio in {:.2} s] {t}", x.len() as f32 / rate as f32, t0.elapsed().as_secs_f32()),
            Outcome::Problem(e) => println!("problem: {e}"),
            Outcome::Live(_) | Outcome::Cancelled => {}
        });
    }
    Ok(())
}

/// Plays a recording in at speaking speed, and shows the live text and how long the final text takes after the end.
fn live(lang: &str, path: &str) -> Result<(), String> {
    let lang_index = LANGS.iter().position(|l| l.code == lang).ok_or("language must be en or uk")?;
    let m = recog::load()?;
    let (rate, x) = read_wav(&std::fs::read(path).map_err(|e| e.to_string())?).ok_or("unsupported WAV")?;
    let (tx, rx) = channel();
    let t0 = Instant::now();
    let ended = std::sync::Arc::new(std::sync::OnceLock::new());
    let ended_at = ended.clone();
    std::thread::spawn(move || {
        let mut rs = Resampler::new(rate);
        _ = tx.send(Job::Begin(lang_index));
        for (i, c) in x.chunks(rate as usize / 100).enumerate() {
            std::thread::sleep((t0 + Duration::from_millis(10 * (i as u64 + 1))).saturating_duration_since(Instant::now()));
            _ = tx.send(Job::Audio(rs.push(c)));
        }
        _ = ended_at.set(Instant::now());
        _ = tx.send(Job::End);
    });
    recog::run(&m, rx, |o| match o {
        Outcome::Live(t) => println!("{:5.2} s  {t}", t0.elapsed().as_secs_f32()),
        Outcome::Text(t) => println!("final, {} ms after the end: {t}", ended.get().map_or(0, |e| e.elapsed().as_millis())),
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
    let s = audio::open(tx, 0)?;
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
