use ratatui::{
    crossterm::event::{
        KeyCode::{self, *},
        KeyEvent, KeyModifiers,
    },
    text::Span,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(super) struct Input {
    pub text: String,
    cursor: usize,
}

fn cells(g: &str) -> usize {
    if g == "\t" { 4 } else { Span::raw(g).width() }
}

impl Input {
    // Keep the cursor in the question. A quote is ordinary editable text.
    pub fn toggle_quote(&mut self, quote: &str) -> bool {
        if let Some(before) = self.text.strip_suffix(quote) {
            self.text.truncate(before.len());
            self.cursor = self.cursor.min(self.text.len());
            false
        } else {
            self.text.push_str(quote);
            true
        }
    }

    pub fn insert(&mut self, text: &str) {
        self.text.insert_str(self.cursor, text);
        self.cursor += text.len();
        // Inserting before a combining mark can join the two graphemes.
        if self.cursor == self.text.len()
            || (self.cursor > 0 && self.text.as_bytes()[self.cursor - 1..=self.cursor].is_ascii())
        {
            return;
        }
        self.cursor = self
            .text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .find(|&i| i >= self.cursor)
            .unwrap_or(self.text.len());
    }

    pub fn erase(&mut self, key: KeyCode) {
        let before = &self.text[..self.cursor];
        if key == Char('k') {
            let end = self.text[self.cursor..]
                .find('\n')
                .map_or(self.text.len(), |i| self.cursor + i);
            self.text.drain(self.cursor..end);
        } else {
            let start = if key == Char('w') {
                before
                    .trim_end()
                    .rfind(char::is_whitespace)
                    .map_or(0, |i| i + before[i..].chars().next().unwrap().len_utf8())
            } else {
                before.rfind('\n').map_or(0, |i| i + 1)
            };
            self.text.drain(start..self.cursor);
            self.cursor = start;
        }
    }

    // Each editing key either moves, inserts or removes. Only a text
    // change should rerun a search or make a work form dirty.
    pub fn key(&mut self, key: KeyEvent, width: usize) -> bool {
        let before = self.text.len();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            Char('a') if ctrl => self.edit(Home, width),
            Char('e') if ctrl => self.edit(End, width),
            Char('u' | 'w' | 'k') if ctrl => self.erase(key.code),
            Char(_) if ctrl => (),
            code => self.edit(code, width),
        }
        self.text.len() != before
    }

    pub fn edit(&mut self, key: KeyCode, width: usize) {
        let before = &self.text[..self.cursor];
        let after = &self.text[self.cursor..];
        match key {
            Char(c) => self.insert(&c.to_string()),
            Left | Backspace => {
                let left = before
                    .grapheme_indices(true)
                    .next_back()
                    .map_or(0, |(i, _)| i);
                if key == Backspace {
                    self.text.drain(left..self.cursor);
                }
                self.cursor = left;
            }
            Right | Delete => {
                let right = self.cursor + after.graphemes(true).next().map_or(0, str::len);
                if key == Delete {
                    self.text.drain(self.cursor..right);
                } else {
                    self.cursor = right;
                }
            }
            Home => self.cursor = before.rfind('\n').map_or(0, |i| i + 1),
            End => self.cursor += after.find('\n').unwrap_or(after.len()),
            Up | Down => {
                let (rows, row, col) = self.visible(width, 2);
                let target = if key == Up {
                    row.wrapping_sub(1)
                } else {
                    row + 1
                };
                let Some(range) = rows.get(target) else {
                    return;
                };
                self.place(range.clone(), col);
            }
            _ => {}
        }
    }

    pub fn place(&mut self, range: Range<usize>, col: u16) {
        let mut x = 0;
        self.cursor = range.start;
        for g in self.text[range].graphemes(true) {
            x += cells(g);
            if x > col as usize {
                break;
            }
            self.cursor += g.len();
        }
    }

    pub fn height(&self, width: u16, min: usize, max: usize) -> u16 {
        let rows = self
            .measure(usize::from(width - 4), 0..self.text.len(), max)
            .0;
        rows.len().clamp(min, max) as u16
    }

    pub fn rows(&self, width: usize) -> (Vec<Range<usize>>, usize, u16) {
        self.measure(width, 0..self.text.len(), usize::MAX)
    }

    // Soft wrapping restarts after each newline. Lines farther than the
    // editor's height from the cursor cannot contribute any visible rows.
    pub fn visible(&self, width: usize, height: usize) -> (Vec<Range<usize>>, usize, u16) {
        let n = height.saturating_sub(1);
        let start = self.text[..self.cursor]
            .rmatch_indices('\n')
            .nth(n)
            .map_or(0, |(i, _)| i + 1);
        let end = self.text[self.cursor..]
            .match_indices('\n')
            .nth(n)
            .map_or(self.text.len(), |(i, _)| self.cursor + i);
        self.measure(width, start..end, usize::MAX)
    }

    // A height request stops as soon as the input fills its area.
    fn measure(
        &self,
        width: usize,
        range: Range<usize>,
        limit: usize,
    ) -> (Vec<Range<usize>>, usize, u16) {
        let mut rows = vec![];
        let (mut start, mut col) = (range.start, 0);
        let mut cursor = (0, 0);
        let text = &self.text[range.clone()];
        for (offset, g) in text.grapheme_indices(true).chain([(text.len(), "")]) {
            let i = range.start + offset;
            let cells = cells(g);
            let newline = g == "\n" || (g.is_empty() && range.end < self.text.len());
            if !newline && (col == width || col + cells > width) {
                rows.push(start..i);
                start = i;
                col = 0;
            }
            if self.cursor == i {
                cursor = (rows.len(), col.min(width - 1) as u16);
            }
            if g == "\n" {
                rows.push(start..i);
                start = i + 1;
                col = 0;
            } else {
                col += cells;
            }
            if rows.len() >= limit {
                return (rows, cursor.0, cursor.1);
            }
        }
        rows.push(start..range.end);
        (rows, cursor.0, cursor.1)
    }
}
