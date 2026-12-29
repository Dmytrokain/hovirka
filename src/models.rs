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
    fs::remove_file(file(m))
}
