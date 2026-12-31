//! A text cut into the label's lines, and where the marked words are in them.

use std::ops::Range;

use super::Screen;

/// Where a line may end: after a space, and between the characters of languages written without spaces.
pub(super) fn may_break(before: char, after: char) -> bool {
    let alone = |c| matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}');
    before == ' ' || ((alone(before) || alone(after)) && !"。、，．！？：；）」』ー々っゃゅょッャュョ.,!?:;)".contains(after))
}

/// A text cut into lines. Finished lines stay as they are when words are added.
#[derive(Default)]
pub(super) struct Lines {
    pub(super) text: String,
    /// Where each line ends.
    pub(super) ends: Vec<usize>,
}

impl Lines {
    pub(super) fn set(&mut self, text: &str, mut fits: impl FnMut(&str) -> bool) {
        let same = self.text.char_indices().zip(text.chars()).find(|((_, a), b)| a != b).map_or(self.text.len().min(text.len()), |((i, _), _)| i);
        // Where a line ends depends on the word after it.
        let keep = self.ends.iter().skip(1).take_while(|e| **e < same).count();
        self.ends.truncate(keep);
        self.text = text.into();
        let mut from = self.ends.last().copied().unwrap_or(0);
        while from < text.len() {
            from += line_length(&text[from..], &mut fits);
            self.ends.push(from);
        }
    }

    /// Where a line's words are in the text, without the spaces around them.
    pub(super) fn range(&self, i: usize) -> Range<usize> {
        let from = if i == 0 { 0 } else { self.ends[i - 1] };
        let line = &self.text[from..self.ends[i]];
        let start = from + line.len() - line.trim_start().len();
        start..start + line.trim().len()
    }

    pub(super) fn line(&self, i: usize) -> &str {
        &self.text[self.range(i)]
    }
}

/// The parts of `marks` that fall into this line of the text, counted from the line's start.
pub fn within(marks: &[Range<usize>], line: Range<usize>) -> Vec<Range<usize>> {
    let cut = marks.iter().map(|m| m.start.max(line.start)..m.end.min(line.end));
    cut.filter(|m| !m.is_empty()).map(|m| m.start - line.start..m.end - line.start).collect()
}

/// Scripts written from right to left. In their lines, the width of what comes before a place doesn't tell where on
/// screen it is.
pub(super) fn right_to_left(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}' | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

/// Where the marked parts of a line are on screen, from the line's left edge.
pub(super) fn spans(screen: &mut impl Screen, text: &str, marks: &[Range<usize>], scale: f32) -> Vec<(f32, f32)> {
    // Better all white than the wrong part blue.
    if marks.is_empty() || text.chars().any(right_to_left) {
        return Vec::new();
    }
    // To the line's end, no matter how the picture was rounded.
    let mut to = |end: usize| match end {
        0 => 0.0,
        n if n == text.len() => f32::MAX,
        n => screen.width(&text[..n], scale),
    };
    // A space before a mark isn't measured: some systems leave it out at the end, and some don't.
    marks.iter().map(|m| (to(text[..m.start].trim_end().len()), to(m.end))).collect()
}

/// How much of the text goes on its first line.
pub(super) fn line_length(text: &str, fits: &mut impl FnMut(&str) -> bool) -> usize {
    // No line holds more than this.
    let part = &text[..text.char_indices().nth(200).map_or(text.len(), |c| c.0)];
    if part.len() == text.len() && fits(text.trim_end()) {
        return text.len();
    }
    let mut longest = |places: &[usize]| places.partition_point(|&p| fits(part[..p].trim_end())).checked_sub(1).map(|i| places[i]);
    let places = || part.char_indices().zip(part.chars().skip(1)).map(|((i, a), b)| (i + a.len_utf8(), a, b));
    let good: Vec<usize> = places().filter(|p| may_break(p.1, p.2)).map(|p| p.0).collect();
    // A word that's too long for a line is cut anywhere.
    longest(&good).or_else(|| longest(&places().map(|p| p.0).collect::<Vec<_>>())).unwrap_or(part.chars().next().map_or(1, char::len_utf8))
}
