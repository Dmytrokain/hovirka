//! The saved conversations: a text file for each. Only ever added to, so that nothing said is lost if the app ends,
//! and the window can name or correct a conversation while the app is still writing it.

use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use super::sum::{Point, Summary, Task};
use super::{Line, Who, time};
use crate::clock;
use crate::settings::one_line;
use crate::tr::tr;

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
    pub summary: Option<Summary>,
    /// The places of what is done of its things to do.
    pub done: Vec<usize>,
    /// None while it's being recorded, or if the app ended meanwhile.
    pub ended: Option<f32>,
}

impl Talk {
    /// Everything as text, to copy or save: a line for each, with its time and who said it.
    pub fn text(&self) -> String {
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
        let name = |own: &str, or: &str| if own.is_empty() { tr(or).to_string() } else { own.to_string() };
        let (me, others) = (name(&self.me, "Me"), name(&self.others, "Others"));
        for l in &self.lines {
            let who = if l.who == Who::Me { &me } else { &others };
            t += &format!("[{}] {who}: {}\n", time(l.from), l.text);
        }
        t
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

/// One line of the file, with its line break.
pub fn format(change: &Change) -> String {
    let at = |p: &Point| p.at.map_or_else(String::new, |s| s.to_string());
    let (tag, fields): (&str, Vec<String>) = match change {
        Change::Said(l) => ("said", vec![side(l.who).into(), l.from.to_string(), l.to.to_string(), l.lang.clone(), l.text.clone()]),
        Change::Title(t) => ("title", vec![t.clone()]),
        Change::Name(w, n) => ("name", vec![side(*w).into(), n.clone()]),
        Change::Fix(n, text) => ("fix", vec![n.to_string(), text.clone()]),
        // Two fields for each point agreed, after their number, and three for each thing to do.
        Change::Summary(s) => {
            let mut f = vec![s.short.clone(), s.by.clone(), s.made.clone(), s.agreed.len().to_string()];
            f.extend(s.agreed.iter().flat_map(|p| [p.text.clone(), at(p)]));
            f.extend(s.todo.iter().flat_map(|t| [t.who.clone(), t.what.text.clone(), at(&t.what)]));
            ("summary", f)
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
        ("said", [side, from, to, lang, text, ..]) => {
            let l = Line { who: who(side)?, from: seconds(from)?, to: seconds(to)?, lang: lang.clone(), text: text.clone() };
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
        ("summary", [short, by, made, agreed, points @ ..]) => {
            let point = |text: &String, at: &String| Point { text: text.clone(), at: seconds(at) };
            let (agreed, todo) = points.split_at_checked(agreed.parse::<usize>().ok()?.checked_mul(2)?)?;
            if todo.len() % 3 != 0 {
                return None;
            }
            talk.done.clear(); // those of another summary
            talk.summary = Some(Summary {
                short: short.clone(),
                agreed: agreed.chunks_exact(2).map(|p| point(&p[0], &p[1])).collect(),
                todo: todo.chunks_exact(3).map(|t| Task { who: t[0].clone(), what: point(&t[1], &t[2]) }).collect(),
                by: by.clone(),
                made: made.clone(),
            });
        }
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
        for t in self.all() {
            let old = match keep {
                Keep::Always => false,
                Keep::Month => day(&t.began).is_some_and(|d| today - d > 30),
                Keep::Session => quitting,
            };
            if old && now != Some(t.id.as_str()) {
                _ = self.delete(&t.id);
            }
        }
    }
}
