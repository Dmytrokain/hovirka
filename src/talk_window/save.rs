//! "Save as…": the system's own dialog for where, and the conversation's text written there.

#[cfg(not(windows))]
use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{self, Ui};

use super::{TalkWindow, trouble};
use crate::settings_window::quiet;
use crate::talk::store::Talk;
use crate::tr::{fill, tr};

#[derive(Default)]
pub(super) struct Saving {
    /// The dialog is open: where it was saved, None if the user thought better of it, or why it couldn't be.
    waiting: Option<Receiver<Result<Option<PathBuf>, String>>>,
    said: Option<Result<String, String>>,
}

/// A file's name from the conversation's own name and date, with nothing that a system refuses.
fn file_name(talk: &Talk) -> String {
    let title = if talk.title.is_empty() { tr("Conversation") } else { &talk.title };
    let clean: String = title.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c }).take(80).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    // A name that begins with a dot is hidden on Linux.
    let clean = clean.trim_start_matches('.').trim();
    let date: String = talk.began.chars().take(10).filter(|c| c.is_ascii_digit() || *c == '-').collect();
    format!("{clean} {date}").trim().to_string() + ".txt"
}

/// The text as the system's editors expect it.
fn contents(talk: &Talk) -> String {
    let text = talk.text();
    if cfg!(windows) { text.replace('\n', "\r\n") } else { text }
}

impl TalkWindow {
    pub(super) fn save_as(&mut self, ctx: &egui::Context, talk: &Talk) {
        if self.saving.waiting.is_some() {
            return;
        }
        self.commit();
        let talk = self.store.read(&talk.id).unwrap_or_else(|| talk.clone());
        let (name, text) = (file_name(&talk), contents(&talk));
        let owner = owner();
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let saved = match ask_where(&name, owner) {
                Some(path) => std::fs::write(&path, text).map(|()| Some(path)).map_err(|e| e.to_string()),
                None => Ok(None),
            };
            _ = tx.send(saved);
            ctx.request_repaint();
        });
        self.saving = Saving { waiting: Some(rx), said: None };
    }

    /// Says where it was saved, as there may have been no dialog to choose.
    pub(super) fn saved_to(&mut self, ui: &mut Ui) {
        if let Some(done) = self.saving.waiting.as_ref().and_then(|w| w.try_recv().ok()) {
            self.saving.waiting = None;
            self.saving.said = match done {
                Ok(path) => path.map(|p| Ok(fill("Saved: {path}", &[("path", &p.display().to_string())]))),
                Err(e) => Some(Err(fill("Can't save the text: {error}", &[("error", &e)]))),
            };
        }
        match &self.saving.said {
            Some(Ok(text)) => _ = quiet(ui, text),
            Some(Err(e)) => trouble(ui, e),
            None => {}
        }
    }
}

/// The window the dialog belongs to: the one in front, which is ours, as its button was just clicked.
fn owner() -> usize {
    #[cfg(windows)]
    // SAFETY: it only returns a handle.
    return unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as usize;
    #[cfg(not(windows))]
    0
}

#[cfg(windows)]
fn ask_where(name: &str, owner: usize) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows_sys::Win32::UI::Controls::Dialogs::{GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};

    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut path = vec![0u16; 1024];
    let typed = wide(name);
    path[..typed.len()].copy_from_slice(&typed);
    // Each filter is its name and its pattern, and an empty one ends the list.
    let filter = wide("*.txt\0*.txt\0");
    let extension = wide("txt");
    // SAFETY: all of it may be zero; what it points to lives until the call returns.
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = owner as _;
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = path.as_mut_ptr();
    dialog.nMaxFile = path.len() as u32;
    dialog.lpstrDefExt = extension.as_ptr();
    dialog.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;
    // SAFETY: the structure is filled as it asks. The dialog needs COM on its thread, for what other programs add to it.
    let chosen = unsafe {
        let com = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let chosen = GetSaveFileNameW(&mut dialog);
        if com >= 0 {
            CoUninitialize();
        }
        chosen
    };
    if chosen == 0 {
        return None;
    }
    let end = path.iter().position(|&c| c == 0).unwrap_or(0);
    Some(PathBuf::from(std::ffi::OsString::from_wide(&path[..end])))
}

/// GNOME's dialog, or KDE's; without either, the file goes to the documents.
#[cfg(not(windows))]
fn ask_where(name: &str, _: usize) -> Option<PathBuf> {
    let at = documents().join(name);
    let start = at.to_string_lossy().into_owned();
    let tries: [&[&str]; 2] = [&["zenity", "--file-selection", "--save", "--confirm-overwrite", "--filename", &start], &["kdialog", "--getsavefilename", &start]];
    for t in tries {
        let Ok(out) = std::process::Command::new(t[0]).args(&t[1..]).output() else { continue };
        let chosen = String::from_utf8_lossy(&out.stdout);
        let chosen = chosen.trim_end_matches('\n');
        return (out.status.success() && !chosen.is_empty()).then(|| Path::new(chosen).into());
    }
    Some(free(&at))
}

/// The user's folder for documents, or their home.
#[cfg(not(windows))]
fn documents() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let named = std::process::Command::new("xdg-user-dir").arg("DOCUMENTS").output().ok().filter(|o| o.status.success());
    let named = named.map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|p| p.is_dir());
    named.unwrap_or_else(|| Some(home.join("Documents")).filter(|d| d.is_dir()).unwrap_or(home))
}

/// The same name with a number, if it's taken: nobody was asked whether to write over it.
#[cfg(not(windows))]
fn free(at: &Path) -> PathBuf {
    let stem = at.with_extension("");
    let numbered = (2..).map(|n| PathBuf::from(format!("{} ({n}).txt", stem.display())));
    std::iter::once(at.to_path_buf()).chain(numbered).find(|p| !p.exists()).unwrap_or_else(|| at.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_name_is_one_the_system_takes() {
        let talk = Talk { title: r#"..Plan: "A/B" <now>?"#.into(), began: "2027-01-01 11:02".into(), ..Talk::default() };
        assert_eq!(file_name(&talk), "Plan A B now 2027-01-01.txt");
        assert_eq!(file_name(&Talk { began: "2027-01-01 11:02".into(), ..Talk::default() }), "Conversation 2027-01-01.txt");
    }
}
