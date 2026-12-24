use ratatui::{
    crossterm::event::KeyCode::{self, *},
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
        if self.cursor == self.text.len() {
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

    pub fn edit(&mut self, key: KeyCode, width: usize) {
        let before = &self.text[..self.cursor];
        let after = &self.text[self.cursor..];
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let end = self.cursor + after.find('\n').unwrap_or(after.len());
        let left = before
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(i, _)| i);
        let right = self.cursor + after.graphemes(true).next().map_or(0, str::len);
        match key {
            Char(c) => self.insert(&c.to_string()),
            Left => self.cursor = left,
            Right => self.cursor = right,
            Backspace => {
                self.text.drain(left..self.cursor);
                self.cursor = left;
            }
            Delete => {
                self.text.drain(self.cursor..right);
            }
            Home => self.cursor = start,
            End => self.cursor = end,
            Up | Down => {
                let (rows, row, col) = self.rows(width);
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

    // Use the same cell widths for wrapping and positioning the terminal cursor.
    pub fn rows(&self, width: usize) -> (Vec<Range<usize>>, usize, u16) {
        let mut rows = vec![];
        let (mut start, mut col) = (0, 0);
        let mut cursor = (0, 0);
        for (i, g) in self
            .text
            .grapheme_indices(true)
            .chain([(self.text.len(), "")])
        {
            let cells = cells(g);
            if g != "\n" && (col == width || col + cells > width) {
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
        }
        rows.push(start..self.text.len());
        (rows, cursor.0, cursor.1)
    }
}
