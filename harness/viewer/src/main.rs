//! Shows the harness at work: the orchestrator, its agents, and what each has achieved. It only reads
//! `features.json` and the files in `state/`, twice a second.
#![windows_subsystem = "windows"]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};
use serde_json::Value;

const PAGE: Color32 = Color32::from_rgb(0x14, 0x18, 0x20);
const CARD: Color32 = Color32::from_rgb(0x1E, 0x24, 0x2F);
const LINE: Color32 = Color32::from_rgb(0x33, 0x3C, 0x4B);
const TEXT: Color32 = Color32::from_rgb(0xF2, 0xF4, 0xF8);
const QUIET: Color32 = Color32::from_rgb(0x9A, 0xA5, 0xB6);
const BLUE: Color32 = Color32::from_rgb(0x4C, 0xA6, 0xFF);
const GREEN: Color32 = Color32::from_rgb(0x4F, 0xD0, 0x7B);
const AMBER: Color32 = Color32::from_rgb(0xF5, 0xB9, 0x4A);
const RED: Color32 = Color32::from_rgb(0xFF, 0x7B, 0x7B);
const VIOLET: Color32 = Color32::from_rgb(0xB6, 0x9C, 0xFF);

const REFRESH: Duration = Duration::from_millis(500);
/// Someone who hasn't done anything for this long may be thinking, or gone.
const SILENT: f64 = 180.0;

fn main() -> eframe::Result {
    let dir = std::env::args().nth(1).map_or_else(|| PathBuf::from("harness"), PathBuf::from);
    let viewport = egui::ViewportBuilder::default().with_inner_size([1180.0, 800.0]).with_min_inner_size([820.0, 560.0]).with_title("Hovirka · агенти");
    eframe::run_native("harness-viewer", eframe::NativeOptions { viewport, centered: true, ..Default::default() }, Box::new(|cc| {
        style(&cc.egui_ctx);
        Ok(Box::new(Viewer { dir, data: Data::default(), read: None, chosen: None, followed: None }))
    }))
}

fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

fn style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (family, path) in [(FontFamily::Proportional, r"C:\Windows\Fonts\segoeui.ttf"), (bold(), r"C:\Windows\Fonts\seguisb.ttf")] {
        let mut list = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert(path.into(), FontData::from_owned(data).into());
            list.insert(0, path.into());
        }
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.interaction.selectable_labels = false;
        s.visuals.panel_fill = PAGE;
        // Always visible, so that it's seen that there is more.
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.visuals.override_text_color = Some(TEXT);
    });
}

#[derive(Default)]
struct Data {
    version: String,
    base: String,
    tasks: Vec<Task>,
    orchestrator: String,
    base_ok: Option<bool>,
    events: Vec<(f64, String, String)>,
    problem: Option<String>,
}

struct Task {
    id: String,
    title: String,
    wave: u64,
    research: bool,
    phase: String,
    activity: String,
    problem: String,
    running: bool,
    updated: f64,
    tools: u64,
    checks: u64,
    /// What must be done; None for what only the user can judge.
    criteria: Vec<(String, Option<bool>)>,
}

impl Task {
    fn done(&self) -> (usize, usize) {
        let auto = || self.criteria.iter().filter_map(|c| c.1);
        (auto().filter(|ok| *ok).count(), auto().count())
    }

    fn state(&self) -> (&'static str, Color32) {
        match self.phase.as_str() {
            "working" => ("працює", BLUE),
            "checking" => ("перевірка", AMBER),
            "review" => ("на рев'ю", VIOLET),
            "stuck" => ("потрібна допомога", RED),
            "merged" => ("готово", GREEN),
            _ => ("чекає", QUIET),
        }
    }
}

fn json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

fn read(dir: &Path) -> Data {
    let state = dir.join("state");
    let Some(spec) = json(&dir.join("features.json")) else {
        return Data { problem: Some(format!("Не можу прочитати {}", dir.join("features.json").display())), ..Data::default() };
    };
    let tasks = spec["tasks"].as_array().into_iter().flatten().map(|t| {
        let s = json(&state.join(format!("{}.json", text(t, "id")))).unwrap_or(Value::Null);
        let criteria = t["criteria"].as_array().into_iter().flatten().map(|c| {
            let name = c["test"].as_str().or(c["file"].as_str());
            (text(c, "text"), name.map(|n| s["passed"][n].as_bool().unwrap_or(false)))
        });
        Task {
            id: text(t, "id"),
            title: text(t, "title"),
            wave: t["wave"].as_u64().unwrap_or(1),
            research: t["agent"] == "researcher",
            phase: text(&s, "phase"),
            activity: text(&s, "activity"),
            problem: text(&s, "problem"),
            // A finished task may still say so.
            running: s["running"].as_bool().unwrap_or(false) && matches!(s["phase"].as_str(), Some("working" | "checking")),
            updated: s["updated"].as_f64().unwrap_or(0.0),
            tools: s["tools"].as_u64().unwrap_or(0),
            checks: s["checks"].as_u64().unwrap_or(0),
            criteria: criteria.collect(),
        }
    });
    let o = json(&state.join("orchestrator.json")).unwrap_or(Value::Null);
    let log = std::fs::read_to_string(state.join("events.jsonl")).unwrap_or_default();
    let events = log.lines().rev().take(60).filter_map(|l| serde_json::from_str::<Value>(l).ok());
    Data {
        version: text(&spec, "version"),
        base: text(&spec, "base"),
        tasks: tasks.collect(),
        orchestrator: text(&o, "activity"),
        base_ok: o["base_ok"].as_bool(),
        events: events.map(|e| (e["at"].as_f64().unwrap_or(0.0), text(&e, "who"), text(&e, "text"))).collect(),
        problem: None,
    }
}

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

fn ago(at: f64) -> String {
    match (now() - at).max(0.0) as u64 {
        s @ 0..60 => format!("{s} с тому"),
        s @ 60..3600 => format!("{} хв тому", s / 60),
        s => format!("{} год тому", s / 3600),
    }
}

struct Viewer {
    dir: PathBuf,
    data: Data,
    read: Option<Instant>,
    /// The task clicked on. Until then, the one being worked on is shown.
    chosen: Option<usize>,
    /// The task last scrolled to.
    followed: Option<usize>,
}

/// One line that ends in "…" if it doesn't fit.
fn line(ui: &mut Ui, t: impl Into<RichText>) {
    ui.add(egui::Label::new(t.into()).truncate());
}

fn bar(ui: &mut Ui, (done, all): (usize, usize), color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    ui.painter().rect_filled(r, 4.0, LINE);
    if done > 0 {
        let w = r.width() * done as f32 / all.max(1) as f32;
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(w, 8.0)), 4.0, color);
    }
}

/// A box drawn at a fixed place.
fn boxed(ui: &mut Ui, r: Rect, border: Stroke, contents: impl FnOnce(&mut Ui)) {
    ui.painter().rect(r, CornerRadius::same(12), CARD, border, egui::StrokeKind::Inside);
    let mut inner = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(16.0, 13.0))).layout(Layout::top_down(Align::Min)));
    inner.set_clip_rect(r.shrink(2.0).intersect(ui.clip_rect()));
    inner.spacing_mut().item_spacing.y = 6.0;
    contents(&mut inner);
}

fn arrow(ui: &Ui, from: Pos2, to: Pos2, color: Color32, moving: bool) {
    let mid = (from.y + to.y) / 2.0;
    let points = [from, pos2(from.x, mid), pos2(to.x, mid), to];
    let p = ui.painter();
    p.add(egui::Shape::line(points.to_vec(), Stroke::new(1.5, color)));
    if moving {
        // A dot on its way to the agent, so that it's seen who works.
        let lengths: Vec<f32> = points.windows(2).map(|w| w[0].distance(w[1])).collect();
        let mut left = (ui.input(|i| i.time) as f32 / 1.6).fract() * lengths.iter().sum::<f32>();
        for (w, l) in points.windows(2).zip(&lengths) {
            if left <= *l {
                p.circle_filled(w[0] + (w[1] - w[0]) * (left / l.max(0.01)), 4.0, color);
                break;
            }
            left -= l;
        }
    }
}

impl Viewer {
    /// The task whose details are shown: the one clicked on, or else one that's running, or the first that isn't done.
    fn shown(&self) -> usize {
        let t = &self.data.tasks;
        let current = || t.iter().position(|t| t.running).or_else(|| t.iter().position(|t| t.phase != "merged"));
        self.chosen.or_else(current).unwrap_or(t.len().saturating_sub(1))
    }

    fn agents(&mut self, ui: &mut Ui) {
        const TOP: f32 = 92.0;
        const GAP: f32 = 36.0;
        const HEIGHT: f32 = 128.0;
        const SPACE: f32 = 14.0;
        let (d, shown) = (&self.data, self.shown());
        let waves: Vec<u64> = {
            let mut w: Vec<u64> = d.tasks.iter().map(|t| t.wave).collect();
            w.sort();
            w.dedup();
            w
        };
        let width = ui.available_width();
        let (area, _) = ui.allocate_exact_size(vec2(width, TOP + waves.len() as f32 * (GAP + HEIGHT)), Sense::hover());

        let total = d.tasks.iter().map(Task::done).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let busy = d.tasks.iter().any(|t| t.running);
        let head = Rect::from_center_size(pos2(area.center().x, area.top() + TOP / 2.0), vec2(460f32.min(width), TOP));
        boxed(ui, head, Stroke::new(1.5, if busy || !d.orchestrator.is_empty() { BLUE } else { LINE }), |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Оркестратор").family(bold()).size(16.0));
                ui.label(RichText::new("Opus").size(12.0).color(QUIET));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(format!("{} з {}", total.0, total.1)).family(bold())));
            });
            line(ui, RichText::new(if d.orchestrator.is_empty() { "чекає" } else { &d.orchestrator }).color(QUIET));
            bar(ui, total, GREEN);
        });

        let (mut clicked, mut follow) = (None, None);
        let mut from = head.center_bottom();
        for (row, wave) in waves.iter().enumerate() {
            let tasks: Vec<(usize, &Task)> = d.tasks.iter().enumerate().filter(|(_, t)| t.wave == *wave).collect();
            let top = area.top() + TOP + row as f32 * (GAP + HEIGHT) + GAP;
            let w = ((width - SPACE * (tasks.len() - 1) as f32) / tasks.len() as f32).min(360.0);
            let left = area.center().x - (w * tasks.len() as f32 + SPACE * (tasks.len() - 1) as f32) / 2.0;
            for (k, (i, t)) in tasks.iter().enumerate() {
                let r = Rect::from_min_size(pos2(left + k as f32 * (w + SPACE), top), vec2(w, HEIGHT));
                let (name, color) = t.state();
                arrow(ui, from, r.center_top(), if t.running { color } else { LINE }, t.running);
                let hit = ui.interact(r, ui.scope_id().with(&t.id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if hit.clicked() {
                    clicked = Some(*i);
                }
                let border = if *i == shown { Stroke::new(2.0, color) } else { Stroke::new(1.0, LINE) };
                // Follows the work until the user looks at something.
                if self.chosen.is_none() && self.followed != Some(*i) && *i == shown {
                    ui.scroll_to_rect(r, Some(Align::Center));
                    follow = Some(*i);
                }
                boxed(ui, r, border, |ui| {
                    line(ui, RichText::new(&t.title).family(bold()).size(15.0));
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 4.5, color);
                        ui.label(RichText::new(name).color(color));
                    });
                    bar(ui, t.done(), color);
                    let (done, all) = t.done();
                    line(ui, RichText::new(format!("{done} з {all} · перевірок {} · дій {}", t.checks, t.tools)).size(12.0).color(QUIET));
                    let doing = if t.running && now() - t.updated > SILENT {
                        format!("тихо, остання дія {}", ago(t.updated))
                    } else if !t.activity.is_empty() {
                        t.activity.clone()
                    } else {
                        format!("Sonnet · {}", if t.research { "дослідник" } else { "програміст" })
                    };
                    line(ui, RichText::new(doing).size(12.0).color(QUIET));
                });
            }
            from = pos2(area.center().x, top + HEIGHT);
        }
        if let Some(i) = clicked {
            self.chosen = Some(i);
        }
        if follow.is_some() {
            self.followed = follow;
        }
    }

    fn details(&self, ui: &mut Ui) {
        let Some(t) = self.data.tasks.get(self.shown()) else { return };
        ui.label(RichText::new(&t.title).family(bold()).size(15.0));
        ScrollArea::vertical().id_salt("criteria").auto_shrink(false).show(ui, |ui| {
            for (what, passed) in &t.criteria {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    let (p, c) = (ui.painter(), r.center());
                    match passed {
                        Some(true) => {
                            p.circle_filled(c, 7.0, GREEN);
                            p.add(egui::Shape::line(vec![c + vec2(-3.0, 0.0), c + vec2(-0.8, 2.4), c + vec2(3.2, -2.4)], Stroke::new(1.6, PAGE)));
                        }
                        Some(false) => _ = p.circle_stroke(c, 6.5, Stroke::new(1.4, QUIET)),
                        None => _ = p.text(c, Align2::CENTER_CENTER, "?", FontId::new(13.0, bold()), AMBER),
                    }
                    line(ui, RichText::new(what).color(if *passed == Some(true) { TEXT } else { QUIET }));
                    if passed.is_none() {
                        ui.label(RichText::new("перевіряєш ти").size(12.0).color(AMBER));
                    }
                });
            }
            if !t.problem.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&t.problem).monospace().size(11.5).color(if t.phase == "stuck" { RED } else { QUIET }));
            }
        });
    }

    fn events(&self, ui: &mut Ui) {
        ui.label(RichText::new("Події").family(bold()).size(15.0));
        ScrollArea::vertical().id_salt("events").auto_shrink(false).show(ui, |ui| {
            if self.data.events.is_empty() {
                ui.label(RichText::new("Поки нічого. Агенти ще не запущені.").color(QUIET));
            }
            for (at, who, what) in &self.data.events {
                let name = self.data.tasks.iter().find(|t| t.id == *who).map_or("Оркестратор", |t| &t.title);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(name).family(bold()).size(12.5));
                    ui.label(RichText::new(what).size(12.5));
                    ui.label(RichText::new(ago(*at)).size(11.5).color(QUIET));
                });
            }
        });
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if self.read.is_none_or(|t| t.elapsed() >= REFRESH) {
            self.data = read(&self.dir);
            self.read = Some(Instant::now());
        }
        // Moving dots need more frames; otherwise only new data does.
        let moving = self.data.tasks.iter().any(|t| t.running);
        ui.ctx().request_repaint_after(if moving { Duration::from_millis(33) } else { REFRESH });

        Frame::new().fill(PAGE).inner_margin(Margin::same(20)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if let Some(p) = &self.data.problem {
                ui.label(RichText::new(p).color(RED));
                return;
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("Hovirka {}", self.data.version)).family(bold()).size(20.0));
                ui.label(RichText::new(format!("гілка {}", self.data.base)).color(QUIET));
                match self.data.base_ok {
                    Some(true) => _ = ui.label(RichText::new("спільний результат працює").color(GREEN)),
                    Some(false) => _ = ui.label(RichText::new("спільний результат має помилки").color(RED)),
                    None => {}
                }
            });
            ui.add_space(10.0);
            // The waves scroll, and what is below them stays in view.
            let height = (ui.available_height() - 16.0) * 0.6;
            ScrollArea::vertical().id_salt("agents").max_height(height).auto_shrink(false).show(ui, |ui| self.agents(ui));
            ui.add_space(16.0);
            let r = ui.available_rect_before_wrap();
            let half = (r.width() - 14.0) / 2.0;
            boxed(ui, Rect::from_min_size(r.min, vec2(half, r.height())), Stroke::new(1.0, LINE), |ui| self.details(ui));
            boxed(ui, Rect::from_min_size(pos2(r.left() + half + 14.0, r.top()), vec2(half, r.height())), Stroke::new(1.0, LINE), |ui| self.events(ui));
        });
    }
}
