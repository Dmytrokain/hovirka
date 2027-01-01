//! The saved conversations: a text file for each. Only ever added to, so that nothing said is lost if the app ends,
//! and the window can name or correct a conversation while the app is still writing it.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::sum::{Point, Summary, Task};
use super::tidy::Tidy;
use super::{Line, Who, time};
use crate::clock;
use crate::settings::one_line;
use crate::tr::{fill, tr};

/// How long the texts are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keep {
    #[default]
    Always,
    Month,
    /// Until the app quits.
    Session,
}

impl Keep {
    pub const ALL: [Keep; 3] = [Keep::Always, Keep::Month, Keep::Session];

    /// Its name in the settings file.
    pub fn id(self) -> &'static str {
        match self {
            Keep::Always => "always",
            Keep::Month => "month",
            Keep::Session => "session",
        }
    }
}

/// Something added to a conversation's file.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Said(Line),
    Title(String),
    /// The name of one side.
    Name(Who, String),
    /// What a line should say, by its place.
    Fix(usize, String),
    /// The words put in order by AI, beside those that were said.
    Tidied(Tidy),
    /// What a line of these should say, by its place.
    FixTidied(usize, String),
    Summary(Summary),
    /// Whether something to do, by its place in the summary, is done.
    Done(usize, bool),
    /// Recording is over, after this many seconds.
    Ended(f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// The name of its file, without the ending.
    pub id: String,
    /// The local time it began at, as "2027-01-31 18:05".
    pub began: String,
    /// Empty until the user gives one.
    pub title: String,
    /// What the user calls each side; empty for "me" and "others".
    pub me: String,
    pub others: String,
    /// In the order they were said, whatever order they were written in.
    pub lines: Vec<Line>,
    /// The same words put in order, if the user asked for it.
    pub tidy: Option<Tidy>,
    /// Whether the user has corrected those.
    pub mended: bool,
    pub summary: Option<Summary>,
    /// The places of what is done of its things to do.
    pub done: Vec<usize>,
    /// None while it's being recorded, or if the app ended meanwhile.
    pub ended: Option<f32>,
}

impl Talk {
    /// Everything as text, to copy or save: a line for each, with its time and who said it.
    pub fn text(&self) -> String {
        self.text_of(&self.lines, "")
    }

    /// The same with the tidied words, if there are any, and a line that says AI tidied them up.
    pub fn tidied_text(&self) -> String {
        let Some(t) = &self.tidy else { return self.text() };
        let note = fill("Tidied up by AI: {who}, {when}", &[("who", &t.by), ("when", &t.made)]);
        self.text_of(&t.lines, &(note + "\n"))
    }

    /// Only the summary, with the conversation's name.
    pub fn summary_text(&self) -> String {
        let title = if self.title.is_empty() { String::new() } else { format!("{}\n", self.title) };
        title + &self.summary.as_ref().map_or_else(String::new, Summary::text)
    }

    fn text_of(&self, lines: &[Line], note: &str) -> String {
        let mut t = String::new();
        if !self.title.is_empty() {
            t += &format!("{}\n", self.title);
        }
        if let Some(s) = &self.summary {
            t += &s.text();
        }
        if !t.is_empty() {
            t.push('\n');
        }
        t += note;
        for l in lines {
            t += &format!("[{}] {}: {}\n", time(l.from), self.name(l.who), l.text);
        }
        t
    }

    /// A side's name: the user's own, or the usual one.
    pub fn name(&self, who: Who) -> &str {
        let (own, usual) = match who {
            Who::Me => (&self.me, "Me"),
            Who::Others => (&self.others, "Others"),
        };
        if own.is_empty() { tr(usual) } else { own }
    }

    /// Where a line that was being corrected is now: found again by its side and time, as an earlier one may have been
    /// written meanwhile. `was`: what it said then. `tidied`: whether it's one of the tidied lines.
    pub fn place(&self, tidied: bool, who: Who, from: f32, was: &str) -> Option<usize> {
        let lines = if tidied { &self.tidy.as_ref()?.lines } else { &self.lines };
        let same = |l: &Line| l.who == who && l.from == from;
        lines.iter().position(|l| same(l) && l.text == was).or_else(|| lines.iter().position(same))
    }

    /// A name for a file with its text, from the conversation's own name and date, with nothing that a system refuses.
    pub fn file_name(&self) -> String {
        let title = if self.title.is_empty() { tr("Conversation") } else { &self.title };
        let clean: String = title.chars().map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { ' ' } else { c }).take(80).collect();
        let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
        // A name that begins with a dot is hidden on Linux and macOS.
        let clean = clean.trim_start_matches('.').trim();
        let date: String = self.began.chars().take(10).filter(|c| c.is_ascii_digit() || *c == '-').collect();
        format!("{clean} {date}").trim().to_string() + ".txt"
    }

    /// How long it took, in seconds: to the last words if it never properly ended.
    pub fn secs(&self) -> f32 {
        self.ended.unwrap_or_else(|| self.lines.iter().map(|l| l.to).fold(0.0, f32::max))
    }
}

/// A text as one field of a line: a tab parts the fields, and a line break ends the line.
pub(super) fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "\\r")
}

/// The fields of a line, as they were before `escape`.
pub(super) fn fields(line: &str) -> Vec<String> {
    let plain = |f: &str| {
        let mut out = String::with_capacity(f.len());
        let mut chars = f.chars();
        while let Some(c) = chars.next() {
            out.push(match c {
                '\\' => match chars.next() {
                    Some('t') => '\t',
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some(c) => c,
                    None => break,
                },
                c => c,
            });
        }
        out
    };
    line.split('\t').map(plain).collect()
}

/// A time in seconds, if it is one.
pub(super) fn seconds(s: &str) -> Option<f32> {
    s.parse().ok().filter(|x: &f32| x.is_finite() && *x >= 0.0)
}

fn side(who: Who) -> &'static str {
    match who {
        Who::Me => "me",
        Who::Others => "others",
    }
}

fn who(side: &str) -> Option<Who> {
    match side {
        "me" => Some(Who::Me),
        "others" => Some(Who::Others),
        _ => None,
    }
}

fn said(l: &Line) -> [String; 5] {
    [side(l.who).into(), l.from.to_string(), l.to.to_string(), l.lang.clone(), l.text.clone()]
}

fn line_of(fields: &[String]) -> Option<Line> {
    let [side, from, to, lang, text, ..] = fields else { return None };
    Some(Line { who: who(side)?, from: seconds(from)?, to: seconds(to)?, lang: lang.clone(), text: text.clone() })
}

/// One line of the file, with its line break.
pub fn format(change: &Change) -> String {
    let at = |p: &Point| p.at.map_or_else(String::new, |s| s.to_string());
    let (tag, fields): (&str, Vec<String>) = match change {
        Change::Said(l) => ("said", said(l).into()),
        Change::Title(t) => ("title", vec![t.clone()]),
        Change::Name(w, n) => ("name", vec![side(*w).into(), n.clone()]),
        Change::Fix(n, text) => ("fix", vec![n.to_string(), text.clone()]),
        // Five fields for each line.
        Change::Tidied(t) => {
            let mut f = vec![t.by.clone(), t.made.clone()];
            f.extend(t.lines.iter().flat_map(said));
            ("tidy", f)
        }
        Change::FixTidied(n, text) => ("fixtidy", vec![n.to_string(), text.clone()]),
        // Two fields for each key point and each point agreed, after their numbers, and three for each thing to do.
        Change::Summary(s) => {
            let mut f = vec![s.short.clone(), s.by.clone(), s.made.clone(), s.points.len().to_string(), s.agreed.len().to_string()];
            f.extend(s.points.iter().chain(&s.agreed).flat_map(|p| [p.text.clone(), at(p)]));
            f.extend(s.todo.iter().flat_map(|t| [t.who.clone(), t.what.text.clone(), at(&t.what)]));
            ("sum", f)
        }
        Change::Done(n, yes) => ("done", vec![n.to_string(), u8::from(*yes).to_string()]),
        Change::Ended(s) => ("ended", vec![s.to_string()]),
    };
    let mut line = tag.to_string();
    for f in fields {
        line.push('\t');
        line += &escape(&f);
    }
    line + "\n"
}

/// Reads a file. What can't be understood, such as half a line written as the power went, is skipped.
pub fn parse(id: &str, file: &str) -> Talk {
    let mut talk = Talk { id: id.into(), ..Talk::default() };
    // Without its line break, a line isn't all there yet.
    for line in file.split_inclusive('\n').filter_map(|l| l.strip_suffix('\n')) {
        let line = line.strip_suffix('\r').unwrap_or(line);
        _ = apply(&mut talk, &fields(line));
    }
    talk
}

/// Adds what one line says. None if it makes no sense, and then nothing is changed.
fn apply(talk: &mut Talk, line: &[String]) -> Option<()> {
    let (tag, rest) = line.split_first()?;
    match (tag.as_str(), rest) {
        ("began", [began, ..]) => talk.began = one_line(began),
        ("said", fields) => {
            let l = line_of(fields)?;
            let place = talk.lines.partition_point(|x| x.from <= l.from);
            talk.lines.insert(place, l);
        }
        ("title", [title, ..]) => talk.title = one_line(title),
        ("name", [side, name, ..]) => match who(side)? {
            Who::Me => talk.me = one_line(name),
            Who::Others => talk.others = one_line(name),
        },
        // The place is among the lines there were when this was written.
        ("fix", [n, text, ..]) => talk.lines.get_mut(n.parse::<usize>().ok()?)?.text = text.clone(),
        ("tidy", [by, made, lines @ ..]) if lines.len() % 5 == 0 => {
            let lines = lines.chunks_exact(5).map(line_of).collect::<Option<Vec<Line>>>()?;
            talk.tidy = Some(Tidy { lines, by: by.clone(), made: made.clone() });
            talk.mended = false;
        }
        ("fixtidy", [n, text, ..]) => {
            talk.tidy.as_mut()?.lines.get_mut(n.parse::<usize>().ok()?)?.text = text.clone();
            talk.mended = true;
        }
        // "summary" is from before there were key points.
        ("sum", [short, by, made, points, agreed, all @ ..]) => summarize(talk, [short, by, made], points.parse().ok()?, agreed.parse().ok()?, all)?,
        ("summary", [short, by, made, agreed, all @ ..]) => summarize(talk, [short, by, made], 0, agreed.parse().ok()?, all)?,
        ("done", [n, yes, ..]) => {
            let n = n.parse().ok().filter(|&n| talk.summary.as_ref().is_some_and(|s| n < s.todo.len()))?;
            talk.done.retain(|&d| d != n);
            if yes == "1" {
                talk.done.push(n);
            }
        }
        ("ended", [secs, ..]) => talk.ended = Some(seconds(secs)?),
        // Perhaps from a newer version.
        _ => return None,
    }
    Some(())
}

/// `points` and `agreed`: how many there are of each in `all`, before what is to do.
fn summarize(talk: &mut Talk, [short, by, made]: [&String; 3], points: usize, agreed: usize, all: &[String]) -> Option<()> {
    let (points, rest) = all.split_at_checked(points.checked_mul(2)?)?;
    let (agreed, todo) = rest.split_at_checked(agreed.checked_mul(2)?)?;
    if todo.len() % 3 != 0 {
        return None;
    }
    let point = |text: &String, at: &String| Point { text: text.clone(), at: seconds(at) };
    let list = |all: &[String]| all.chunks_exact(2).map(|p| point(&p[0], &p[1])).collect();
    talk.done.clear(); // those of another summary
    talk.summary = Some(Summary {
        short: short.clone(),
        points: list(points),
        agreed: list(agreed),
        todo: todo.chunks_exact(3).map(|t| Task { who: t[0].clone(), what: point(&t[1], &t[2]) }).collect(),
        by: by.clone(),
        made: made.clone(),
    });
    Some(())
}

/// For this user only, as what was said can be private.
pub(super) fn make_folder(path: &Path) -> io::Result<()> {
    let mut make = fs::DirBuilder::new();
    make.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
    make.create(path)
}

/// Options to make a file that only this user can read.
pub(super) fn private() -> fs::OpenOptions {
    #[allow(unused_mut)]
    let mut open = fs::OpenOptions::new();
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    open
}

/// An id is the name of a file in the folder and nothing else. It begins with a digit, as `begin` makes them, so it is
/// also no name that Windows keeps for a device.
fn valid(id: &str) -> bool {
    id.len() <= 64 && id.starts_with(|c: char| c.is_ascii_digit()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The day of the date that a time begins with.
fn day(began: &str) -> Option<i64> {
    let mut date = began.get(..10)?.split('-').map(|n| n.parse::<u16>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| clock::days(year.into(), month.into(), day.into()))
}

/// When something was, by the local time as "2027-01-31 18:05", as people say it.
pub fn when(at: &str) -> String {
    let date = at.get(..10).and_then(|d| {
        let mut n = d.split('-').map(|n| n.parse::<u32>().ok());
        Some((n.next()??, n.next()??, n.next()??))
    });
    let Some((year, month, day)) = date.filter(|d| (1..=12).contains(&d.1) && (1..=31).contains(&d.2)) else { return at.into() };
    let time = at.get(11..).unwrap_or_default();
    let today = clock::now();
    match today.days - clock::days(year.into(), month, day) {
        0 => fill("today, {time}", &[("time", time)]),
        1 => fill("yesterday, {time}", &[("time", time)]),
        ago => {
            const MONTHS: [&str; 12] = [
                "{day} January",
                "{day} February",
                "{day} March",
                "{day} April",
                "{day} May",
                "{day} June",
                "{day} July",
                "{day} August",
                "{day} September",
                "{day} October",
                "{day} November",
                "{day} December",
            ];
            let date = fill(MONTHS[month as usize - 1], &[("day", &day.to_string())]);
            // The year only when the month alone could be taken for this one's.
            let date = if ago > 300 { format!("{date} {year}") } else { date };
            if time.is_empty() { date } else { format!("{date}, {time}") }
        }
    }
}

/// When a file was written and how long it is: a change of either is a change of the file.
pub type Stamp = (Option<SystemTime>, u64);

pub fn stamp(path: &Path) -> Option<Stamp> {
    fs::metadata(path).ok().map(|m| (m.modified().ok(), m.len()))
}

/// A conversation as the list of them shows it.
#[derive(Clone)]
pub struct Entry {
    pub id: String,
    /// Empty until the user gives one.
    pub title: String,
    pub began: String,
    pub secs: f32,
}

impl Entry {
    /// When it was and how long it took.
    pub fn about(&self) -> String {
        let mins = ((self.secs / 60.0).round() as u32).max(1).to_string();
        format!("{} · {}", when(&self.began), fill("{n} min", &[("n", &mins)]))
    }
}

/// The conversations there are, for a list that is looked at again and again. A file is read only when it has changed.
#[derive(Default)]
pub struct Listing {
    seen: HashMap<String, (Stamp, Entry)>,
    /// The newest first.
    pub all: Vec<Entry>,
}

impl Listing {
    pub fn look(&mut self, store: &Store) {
        let mut seen = HashMap::new();
        for file in fs::read_dir(&store.folder).into_iter().flatten().flatten() {
            let Some(id) = file.file_name().to_str().and_then(|n| n.strip_suffix(".talk")).map(String::from) else { continue };
            let Some(now) = stamp(&file.path()) else { continue };
            let old = self.seen.remove(&id).filter(|e| e.0 == now);
            let read = || store.read(&id).map(|t| (now, Entry { id: id.clone(), secs: t.secs(), title: t.title, began: t.began }));
            let Some(entry) = old.or_else(read) else { continue };
            seen.insert(id, entry);
        }
        self.seen = seen;
        self.all = self.seen.values().map(|e| e.1.clone()).collect();
        // As `Store::all` orders them.
        self.all.sort_by(|a, b| (&b.began, b.id.len(), &b.id).cmp(&(&a.began, a.id.len(), &a.id)));
    }
}

/// The folder with the conversations.
#[derive(Clone)]
pub struct Store {
    pub folder: PathBuf,
}

impl Store {
    /// The file of a conversation, if the id is one.
    fn path(&self, id: &str) -> Result<PathBuf, String> {
        if !valid(id) {
            return Err(format!("not an id: {id:?}"));
        }
        Ok(self.folder.join(format!("{id}.talk")))
    }

    /// Begins a conversation at this local time, and returns its id. Two in the same minute are two.
    pub fn begin(&self, began: &str) -> Result<String, String> {
        make_folder(&self.folder).map_err(|e| e.to_string())?;
        // No colon in it, which Windows doesn't allow in a name.
        let mut name: String = began.chars().filter_map(|c| if c == ' ' { Some('_') } else { (c.is_ascii_digit() || c == '-').then_some(c) }).take(32).collect();
        if !name.starts_with(|c: char| c.is_ascii_digit()) {
            name.insert(0, '0');
        }
        let (mut id, mut n) = (name.clone(), 1);
        loop {
            match private().write(true).create_new(true).open(self.path(&id)?) {
                Ok(mut f) => {
                    let line = format!("began\t{}\n", escape(began));
                    f.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
                    return Ok(id);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    n += 1;
                    id = format!("{name}_{n}");
                }
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    pub fn add(&self, id: &str, change: &Change) -> Result<(), String> {
        let path = self.path(id)?;
        let append = || {
            // Never makes the file: a deleted conversation stays deleted.
            let mut f = fs::OpenOptions::new().read(true).append(true).open(&path)?;
            let mut last = [b'\n'];
            if f.seek(SeekFrom::End(0))? > 0 {
                f.seek(SeekFrom::End(-1))?;
                f.read_exact(&mut last)?;
            }
            let mut line = format(change);
            // Half a line left when the power went mustn't take this one with it.
            if last != [b'\n'] {
                line.insert(0, '\n');
            }
            // In one call, as the app and the window may both be writing.
            f.write_all(line.as_bytes())
        };
        append().map_err(|e| e.to_string())
    }

    /// Whether it's still there.
    pub fn has(&self, id: &str) -> bool {
        self.path(id).is_ok_and(|p| p.exists())
    }

    pub fn read(&self, id: &str) -> Option<Talk> {
        let file = fs::read(self.path(id).ok()?).ok()?;
        // The last letter may be cut in half, which mustn't lose the rest.
        Some(parse(id, &String::from_utf8_lossy(&file)))
    }

    /// The newest first.
    pub fn all(&self) -> Vec<Talk> {
        let files = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut all: Vec<Talk> = files.filter_map(|f| self.read(f.file_name().to_str()?.strip_suffix(".talk")?)).collect();
        // By the length of the id too, so that the tenth of a minute comes after the ninth.
        all.sort_by(|a, b| (&b.began, b.id.len(), &b.id).cmp(&(&a.began, a.id.len(), &a.id)));
        all
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        fs::remove_file(self.path(id)?).map_err(|e| e.to_string())
    }

    /// Deletes what is kept no longer, but never the conversation `now`. `today`: see `clock::Now::days`. `quitting`: the app ends.
    pub fn forget(&self, keep: Keep, today: i64, quitting: bool, now: Option<&str>) {
        for t in self.old(keep, today, quitting, now) {
            _ = self.delete(&t.id);
        }
    }

    /// Those that `forget` would delete.
    pub fn old(&self, keep: Keep, today: i64, quitting: bool, now: Option<&str>) -> Vec<Talk> {
        let mut all = self.all();
        all.retain(|t| {
            let old = match keep {
                Keep::Always => false,
                // The id has the date too, if the file is damaged.
                Keep::Month => day(&t.began).or_else(|| day(&t.id)).is_some_and(|d| today - d > 30),
                Keep::Session => quitting,
            };
            old && now != Some(t.id.as_str())
        });
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_name_is_one_the_system_takes() {
        let talk = Talk { title: r#"..Plan: "A/B" <now>?"#.into(), began: "2027-01-01 11:02".into(), ..Talk::default() };
        assert_eq!(talk.file_name(), "Plan A B now 2027-01-01.txt");
        assert_eq!(Talk { began: "2027-01-01 11:02".into(), ..Talk::default() }.file_name(), "Conversation 2027-01-01.txt");
    }
}
