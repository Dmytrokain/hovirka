//! The file of what was dictated: only numbers. Only the running app keeps it, and it's written on a thread of its own,
//! so that neither the keys nor the typing wait for the disk.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::{Sender, channel};

use crate::clock;
use crate::presence::Counts;

/// The day the app was started before this time.
static BEFORE: OnceLock<Option<i64>> = OnceLock::new();

pub(super) fn started_before() -> Option<i64> {
    BEFORE.get().copied().flatten()
}

pub(super) struct Tally {
    counts: Counts,
    save: Sender<String>,
}

impl Tally {
    /// Reads the file, and notes this start in it.
    pub(super) fn start(path: PathBuf, first_run: bool) -> Tally {
        let mut counts = load(&path, first_run);
        _ = BEFORE.set(counts.last);
        counts.last = Some(clock::now().days);
        let (save, saves) = channel::<String>();
        std::thread::spawn(move || {
            for text in saves {
                if let Err(e) = write(&path, &text) {
                    eprintln!("counts: {e}");
                }
            }
        });
        _ = save.send(counts.format());
        Tally { counts, save }
    }

    /// Changes the counts, and saves them if that did anything.
    pub(super) fn change<T>(&mut self, how: impl FnOnce(&mut Counts) -> T) -> T {
        let before = self.counts.clone();
        let out = how(&mut self.counts);
        if self.counts != before {
            _ = self.save.send(self.counts.format());
        }
        out
    }
}

/// A file that can't be made sense of counts from nothing.
fn load(path: &Path, first_run: bool) -> Counts {
    match std::fs::read(path) {
        Ok(text) => Counts::parse(&String::from_utf8_lossy(&text)),
        // Who has used the app already needs no card about the first dictation.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Counts { begun: !first_run, ..Counts::default() },
        Err(_) => Counts::default(),
    }
}

/// In one step, so that half a file is never left.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("new");
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
    std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read_as_it_was_written() {
        let folder = std::env::temp_dir().join(format!("hovirka-counts-{}", std::process::id()));
        let path = folder.join("counts");
        _ = std::fs::remove_dir_all(&folder);
        // Without a file, only a new user still has the first dictation ahead.
        assert!(!load(&path, true).begun);
        assert!(load(&path, false).begun);
        let c = Counts { words: 1234, begun: true, last: Some(20_000) };
        write(&path, &c.format()).unwrap();
        assert_eq!(load(&path, false), c);
        for broken in [&b""[..], b"wor", &[0xFF, 0, 0xFE]] {
            std::fs::write(&path, broken).unwrap();
            assert_eq!(load(&path, false), Counts::default());
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
