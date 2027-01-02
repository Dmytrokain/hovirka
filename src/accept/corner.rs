use std::path::PathBuf;

use super::screen::Screen;
use crate::settings;
use crate::settings_window::{Mode, Window, search};
use crate::talk::store::Keep;
#[cfg(not(target_os = "macos"))]
use crate::talk::wire::{self, Now, Order};

struct Corner(Window, Screen, PathBuf);

impl Drop for Corner {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.2);
    }
}

impl Corner {
    fn new(name: &str, mode: Mode, width: f32) -> Corner {
        let folder = std::env::temp_dir().join(format!("hovirka-corner-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut w = Window::new(mode);
        let keys = if cfg!(target_os = "macos") { ["Right Option", "Right Command"] } else { ["Right Alt", "Right Ctrl"] };
        w.take(settings::parse(&format!("hold={}|en\nhold={}|uk", keys[0], keys[1])));
        w.talks = folder.clone();
        Corner(w, Screen::new(width, 700.0), folder)
    }

    fn rest(&mut self) {
        self.1.rest(&mut |ui| self.0.draw(ui));
    }

    fn click(&mut self, text: &str) {
        self.1.click(text, &mut |ui| self.0.draw(ui));
    }
}

#[test]
#[cfg(not(target_os = "macos"))] // the Mac's panel is native
fn the_panel_records_and_ends_it() {
    let mut c = Corner::new("panel", Mode::Panel, 340.0);
    c.rest();
    assert!(c.1.has("Record a conversation") && c.1.has("Start…") && c.1.has("Conversations…"));
    let mut now = Now { id: "x".into(), recording: true, secs: 754.0, levels: [0.7, 0.3], ..Now::default() };
    wire::tell(&c.2, &now).unwrap();
    c.rest();
    assert!(c.1.has("12:34") && c.1.has("Recording a conversation") && c.1.has("Me") && c.1.has("Others") && !c.1.has("Start…"));
    c.click("Pause");
    assert_eq!(wire::take(&c.2), Some(Order::Pause));
    now.paused = true;
    wire::tell(&c.2, &now).unwrap();
    c.rest();
    c.click("Resume");
    assert_eq!(wire::take(&c.2), Some(Order::Resume));
    c.click("Finish");
    assert_eq!(wire::take(&c.2), Some(Order::Finish));
}

#[test]
fn conversations_have_their_settings() {
    let mut c = Corner::new("settings", Mode::Settings, 860.0);
    c.0.go_to("talks");
    c.rest();
    for t in ["Conversation language", "Detect automatically", "Remind me to tell the others", "Remove the echo", "Keep the texts", "Until I delete them"] {
        assert!(c.1.has(t), "{t}");
    }
    for (title, get) in [("Remind me to tell the others", (|w| w.s.talk_remind) as fn(&Window) -> bool), ("Remove the echo", |w| w.s.talk_echo)] {
        assert!(get(&c.0));
        let y = c.1.at(title).y;
        // The switch is at the right end of its row.
        for x in (760..850).step_by(6) {
            if get(&c.0) {
                c.1.click_at(eframe::egui::pos2(x as f32, y), &mut |ui| c.0.draw(ui));
            }
        }
        assert!(!get(&c.0), "{title}");
    }
    c.click("Until I delete them");
    c.click("30 days");
    assert_eq!(c.0.s.talk_keep, Keep::Month);
    // Only the user's own languages.
    c.click("Detect automatically");
    assert!(c.1.has("English") && c.1.has("Ukrainian") && !c.1.has("French"));
    c.click("Ukrainian");
    assert_eq!(c.0.s.talk_lang.as_deref(), Some("uk"));
}

#[test]
fn they_can_be_found() {
    for word in ["echo", "відлуння", "conversation", "розмова", "call", "дзвінок"] {
        assert!(search::find(word).iter().any(|e| e.tab == "talks"), "{word}");
    }
}
