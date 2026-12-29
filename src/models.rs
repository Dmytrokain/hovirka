//! Speech model files: finding, downloading and deleting them.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::langs::{COMMIT, MODELS, Model};
use crate::platform;

fn dir() -> PathBuf {
    platform::data_dir().join("models")
}

fn file(m: &Model) -> PathBuf {
    dir().join(format!("{}.tzf", m.name))
}

/// The model's file, if it's there: downloaded, or in a `models` folder next to the program.
pub fn find(m: &Model) -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("models").join(format!("{}.tzf", m.name))));
    [Some(file(m)), beside].into_iter().flatten().find(|p| p.exists())
}

/// When the model's file was last changed, if it is there.
pub fn changed(m: &Model) -> Option<std::time::SystemTime> {
    find(m).and_then(|p| fs::metadata(p).and_then(|f| f.modified()).ok())
}

/// Downloads a model, checks it and unpacks it. `progress` gets the bytes so far.
///
/// It uses the `curl` program, which Windows, macOS and nearly every Linux come with: it knows the system's
/// certificates and proxies, and this app needs no networking code of its own.
pub fn download(m: &Model, mut progress: impl FnMut(u64)) -> Result<(), String> {
    let text = |e: io::Error| e.to_string();
    fs::create_dir_all(dir()).map_err(text)?;
    // Named by process, so that two windows can't write the same file.
    let part = dir().join(format!("{}.{}.part", m.name, std::process::id()));
    let _remove = RemoveOnDrop(part.clone());
    let url = format!("https://raw.githubusercontent.com/dkaraush/tinyasr/{COMMIT}/models/{}.tzf.gz", m.name);
    let mut curl = platform::curl();
    curl.args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--connect-timeout", "20"]);
    // Give up when it's stuck, not when it's slow.
    curl.args(["--speed-limit", "1000", "--speed-time", "30", "--retry", "2", "--output"]).arg(&part).arg(url);
    curl.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    let mut child = curl.spawn().map_err(|e| format!("curl can't be started: {e}"))?;
    let status = loop {
        if let Some(s) = child.try_wait().map_err(text)? {
            break s;
        }
        progress(fs::metadata(&part).map_or(0, |f| f.len()));
        std::thread::sleep(Duration::from_millis(100));
    };
    if !status.success() {
        let mut e = String::new();
        _ = child.stderr.take().map(|mut s| s.read_to_string(&mut e));
        return Err(e.lines().last().unwrap_or("download failed").trim_start_matches("curl: ").to_string());
    }

    let packed = fs::read(&part).map_err(text)?;
    let sum: String = Sha256::digest(&packed).iter().map(|b| format!("{b:02x}")).collect();
    if sum != m.sha256 {
        return Err("the download is damaged, please try again".into());
    }
    let mut out = File::create(&part).map_err(text)?;
    io::copy(&mut flate2::read::GzDecoder::new(&packed[..]), &mut out).and_then(|_| out.flush()).map_err(text)?;
    drop(out);
    fs::rename(&part, file(m)).map_err(text)
}

struct RemoveOnDrop(PathBuf);

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

/// Downloaded models that aren't in `used`.
pub fn unused(used: &[&Model]) -> Vec<&'static Model> {
    MODELS.iter().filter(|m| !used.iter().any(|u| u.name == m.name) && file(m).exists()).collect()
}

pub fn delete(m: &Model) -> io::Result<()> {
    _ = fs::remove_file(blob_file(m));
    fs::remove_file(file(m))
}

/// How often to look for newer models.
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const REPO: &str = "https://api.github.com/repos/dkaraush/tinyasr";

/// Keeps the downloaded models up to date with tinyasr's own: once a day it asks GitHub whether a model file changed,
/// and if so downloads it, checks that this program can use it, and puts it in place of the old one. Runs forever.
/// `updated` is told of each one replaced.
pub fn keep_updated(updated: impl Fn(&Model)) {
    // Not while the program is still starting.
    std::thread::sleep(Duration::from_secs(90));
    loop {
        let checked = dir().join(".checked");
        let due = fs::metadata(&checked).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_none_or(|e| e >= EVERY);
        if due {
            for m in MODELS.iter().filter(|m| file(m).exists()) {
                match update(m) {
                    Ok(true) => updated(m),
                    Ok(false) => {}
                    Err(e) => eprintln!("model update {}: {e}", m.name),
                }
            }
            _ = File::create(checked);
        }
        std::thread::sleep(Duration::from_secs(60 * 60));
    }
}

/// The record of which version of a model is on disk: the git blob of its `.tzf.gz` in tinyasr.
fn blob_file(m: &Model) -> PathBuf {
    dir().join(format!("{}.blob", m.name))
}

/// Replaces a model with tinyasr's newest one, if that is different. Returns whether it was.
fn update(m: &'static Model) -> Result<bool, String> {
    let path = format!("models/{}.tzf.gz", m.name);
    let mine = match fs::read_to_string(blob_file(m)) {
        Ok(b) => b.trim().to_string(),
        // Downloaded before versions were recorded: that's the one of the commit this program was made with.
        Err(_) => {
            let b = blob(&path, COMMIT)?;
            _ = fs::write(blob_file(m), &b);
            b
        }
    };
    let newest = blob(&path, "main")?;
    if newest == mine {
        return Ok(false);
    }

    let part = dir().join(format!("{}.{}.update", m.name, std::process::id()));
    let _remove = RemoveOnDrop(part.clone());
    // A blob is fetched by its hash, so what arrives is exactly that version.
    let mut curl = api(&format!("{REPO}/git/blobs/{newest}"), "application/vnd.github.raw");
    curl.args(["--speed-limit", "1000", "--speed-time", "30", "--retry", "2", "--output"]).arg(&part);
    let out = curl.output().map_err(|e| format!("curl can't be started: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let mut tzf = Vec::new();
    flate2::read::GzDecoder::new(File::open(&part).map_err(|e| e.to_string())?).read_to_end(&mut tzf).map_err(|e| e.to_string())?;
    usable(m, &tzf)?;
    fs::write(&part, &tzf).map_err(|e| e.to_string())?;
    // The recognizer reads the whole file when it loads it, so the file can be swapped at any time.
    fs::rename(&part, file(m)).map_err(|e| e.to_string())?;
    fs::write(blob_file(m), &newest).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Whether this program can use a model file: it loads, and it still has every language this program expects of it.
fn usable(m: &Model, tzf: &[u8]) -> Result<(), String> {
    let loaded = tinyasr::Models::load(tinyasr::Files { asr: tzf, vad: crate::recog::VAD }).map_err(|e| format!("the new model doesn't load: {e}"))?;
    let has = loaded.langs();
    match m.langs.iter().find(|(code, _)| !has.contains(code)) {
        Some((code, _)) => Err(format!("the new model has no {code}")),
        None => Ok(()),
    }
}

/// The git blob of a file in tinyasr at a commit or branch.
fn blob(path: &str, at: &str) -> Result<String, String> {
    let out = api(&format!("{REPO}/contents/{path}?ref={at}"), "application/vnd.github+json").output().map_err(|e| format!("curl can't be started: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let json = String::from_utf8_lossy(&out.stdout);
    // The answer has one "sha": that of the file's blob.
    let after = json.split_once("\"sha\"").ok_or("GitHub's answer has no sha")?.1;
    let sha: String = after.split('"').nth(1).unwrap_or("").to_string();
    if sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()) { Ok(sha) } else { Err("GitHub's answer has a strange sha".into()) }
}

/// A request to GitHub's API.
pub fn api(url: &str, accept: &str) -> std::process::Command {
    let mut curl = platform::curl();
    curl.args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--connect-timeout", "20"]);
    curl.args(["--header", &format!("Accept: {accept}"), "--header", "X-GitHub-Api-Version: 2022-11-28", url]);
    curl.stdin(std::process::Stdio::null());
    curl
}
