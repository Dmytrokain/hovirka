//! Speech model files: finding, downloading and deleting them.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use sha2::{Digest, Sha256};

use crate::langs::{MODELS, Model};
use crate::platform;
use crate::tr::{fill, tr};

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

/// Where a model is downloaded from: this project's own copy, put there by `packaging/models.sh`. Each version of a
/// model has a name of its own, so older versions of the program keep finding theirs.
fn url(m: &Model) -> String {
    format!("https://github.com/Dmytrokain/hovirka/releases/download/models/{}-{}.tzf.gz", m.name, &m.sha256[..12])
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
    let url = url(m);
    let mut curl = platform::curl();
    curl.args(["--fail", "--silent", "--show-error", "--location", "--proto", "=https", "--connect-timeout", "20"]);
    // Give up when it's stuck, not when it's slow.
    curl.args(["--speed-limit", "1000", "--speed-time", "30", "--retry", "2", "--output"]).arg(&part).arg(url);
    curl.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
    let mut child = curl.spawn().map_err(|e| fill("curl can't be started: {error}", &[("error", &e.to_string())]))?;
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
        return Err(e.lines().last().unwrap_or(tr("download failed")).trim_start_matches("curl: ").to_string());
    }

    let packed = fs::read(&part).map_err(text)?;
    let sum: String = Sha256::digest(&packed).iter().map(|b| format!("{b:02x}")).collect();
    if sum != m.sha256 {
        return Err(tr("the download is damaged, please try again").into());
    }
    let mut out = File::create(&part).map_err(text)?;
    io::copy(&mut flate2::read::GzDecoder::new(&packed[..]), &mut out).and_then(|_| out.flush()).map_err(text)?;
    drop(out);
    // The recognizer reads the whole file when it loads it, so the file can be swapped at any time.
    fs::rename(&part, file(m)).map_err(text)?;
    fs::write(sum_file(m), m.sha256).map_err(text)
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
    _ = fs::remove_file(sum_file(m));
    fs::remove_file(file(m))
}

/// The record of which version of a model is on disk: the SHA-256 of the download it came from.
fn sum_file(m: &Model) -> PathBuf {
    dir().join(format!("{}.sha256", m.name))
}

/// Whether a downloaded model is the version this program was made with, going by its record.
fn current(m: &Model, record: Option<&str>) -> bool {
    record.is_some_and(|r| r.trim() == m.sha256)
}

/// Brings the downloaded models to the versions this program was made with. Those change only with a new version of the
/// program, never by themselves, and are checked like any download. `updated` is told of each one replaced.
/// Returns when all are done; until then it tries again every hour, and the old ones stay in use.
pub fn update_with_app(updated: impl Fn(&Model)) {
    // Version 1.0.0 took newer models from tinyasr by itself, and kept these.
    _ = fs::remove_file(dir().join(".checked"));
    for m in MODELS {
        _ = fs::remove_file(dir().join(format!("{}.blob", m.name)));
    }
    let old = |m: &&Model| file(m).exists() && !current(m, fs::read_to_string(sum_file(m)).ok().as_deref());
    // Not while the program is still starting.
    std::thread::sleep(Duration::from_secs(90));
    loop {
        for m in MODELS.iter().filter(old) {
            match download(m, |_| {}) {
                Ok(()) => updated(m),
                Err(e) => eprintln!("model update {}: {e}", m.name),
            }
        }
        if !MODELS.iter().any(|m| old(&m)) {
            return;
        }
        std::thread::sleep(Duration::from_secs(60 * 60));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_programs_version_is_current() {
        let m = &MODELS[0];
        assert!(current(m, Some(m.sha256)) && current(m, Some(&format!("{}\n", m.sha256))));
        assert!(!current(m, None) && !current(m, Some("")) && !current(m, Some(MODELS[1].sha256)));
    }
}
