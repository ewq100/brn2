use ratatui::{
    crossterm::event::{
        KeyCode::{self, *},
        KeyEvent, KeyModifiers,
    },
    text::Span,
};
use std::ops::Range;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

#[derive(Default)]
pub(super) struct Input {
    pub text: String,
    cursor: usize,
}

fn cells(g: &str) -> usize {
    if g == "\t" { 4 } else { Span::raw(g).width() }
}

impl Input {
    pub fn remove_suffix(&mut self, quote: &str) {
        if let Some(before) = self.text.strip_suffix(quote) {
            self.text.truncate(before.len());
            self.cursor = self.cursor.min(self.text.len());
        }
    }

    pub fn insert(&mut self, text: &str) {
        // Pasted text and Enter arrive with LF. Continue the note's own
        // line ending without rewriting any existing bytes.
        let windows;
        let text = if text.contains('\n')
            && !text.contains('\r')
            && self
                .text
                .split_once('\n')
                .is_some_and(|(first, _)| first.ends_with('\r'))
        {
            windows = text.replace('\n', "\r\n");
            &windows
        } else {
            text
        };
        self.text.insert_str(self.cursor, text);
        self.cursor += text.len();
        // A combining mark or joiner can extend the grapheme at the
        // insertion point. The whole buffer is available for context.
        let mut cursor = GraphemeCursor::new(self.cursor, self.text.len(), true);
        if !cursor.is_boundary(&self.text, 0).unwrap() {
            self.cursor = cursor
                .next_boundary(&self.text, 0)
                .unwrap()
                .unwrap_or(self.text.len());
        }
    }

    fn line_end(&self) -> usize {
        self.cursor + self.text[self.cursor..].lines().next().map_or(0, str::len)
    }

    pub fn erase(&mut self, key: KeyCode) {
        let before = &self.text[..self.cursor];
        if key == Char('k') {
            self.text.drain(self.cursor..self.line_end());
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
            End => self.cursor = self.line_end(),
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

    // A soft continuation has a display-only prefix. Byte offsets still
    // address the original quote for editing, mouse placement and sending.
    fn prefix(line: &str) -> &'static str {
        ["> + ", "> − ", "> "]
            .into_iter()
            .find(|p| line.starts_with(p))
            .unwrap_or("")
    }

    pub fn continuation(&self, start: usize) -> &'static str {
        Self::prefix(self.text[..start].rsplit('\n').next().unwrap())
    }

    pub fn place(&mut self, range: Range<usize>, col: u16) {
        let mut x = self.continuation(range.start).chars().count();
        self.cursor = range.start;
        // A soft row's end is already the first caret of the next row.
        // Clicking past the text or moving up must stay on the target row.
        let tail = &self.text[range.end..];
        let soft = !tail.is_empty() && !tail.starts_with(['\n', '\r']);
        let end = range.end;
        for g in self.text[range].graphemes(true) {
            x += cells(g);
            if x > col as usize || (soft && self.cursor + g.len() == end) {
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
        self.visible_in(width, height, 0..self.text.len())
    }

    pub fn in_title(&self) -> bool {
        !self.text[..self.cursor].contains('\n')
    }

    // Named documents keep one backing string so multiline paste, pausing
    // and saving use the same bytes. Editing must preserve the field break.
    pub fn at_field_break(&self, key: KeyEvent) -> bool {
        let Some(end) = self.text.find('\n') else {
            return false;
        };
        match key.code {
            Delete => self.cursor == end,
            Backspace => self.cursor == end + 1,
            Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) && self.cursor > end => {
                self.text[end + 1..self.cursor].trim().is_empty()
            }
            _ => false,
        }
    }

    pub fn switch_field(&mut self) {
        if self.in_title() {
            self.cursor = self.text.len();
            if !self.text.contains('\n') {
                self.insert("\n");
            }
        } else {
            self.cursor = 0;
            self.edit(End, 1);
        }
    }

    pub fn position(&self) -> (usize, usize) {
        let before = &self.text[..self.cursor];
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap().graphemes(true).count() + 1;
        (line, column)
    }

    pub fn visible_in(
        &self,
        width: usize,
        height: usize,
        field: Range<usize>,
    ) -> (Vec<Range<usize>>, usize, u16) {
        let cursor = self.cursor.clamp(field.start, field.end);
        let n = height.saturating_sub(1);
        let start = self.text[field.start..cursor]
            .rmatch_indices('\n')
            .nth(n)
            .map_or(field.start, |(i, _)| field.start + i + 1);
        let end = self.text[cursor..field.end]
            .match_indices('\n')
            .nth(n)
            .map_or(field.end, |(i, _)| {
                let newline = cursor + i;
                newline - usize::from(self.text[..newline].ends_with('\r'))
            });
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
        let mut word_start = true;
        let text = &self.text[range.clone()];
        let mut indent = Self::prefix(text).chars().count();
        for (offset, g) in text.grapheme_indices(true).chain([(text.len(), "")]) {
            let i = range.start + offset;
            let size = cells(g);
            let line_break = matches!(g, "\n" | "\r\n");
            let newline = line_break || (g.is_empty() && range.end < self.text.len());
            // Look ahead only to the edge of this row. Keep byte ranges
            // intact for mouse placement, vertical movement and saving.
            let space = g.chars().next().is_some_and(char::is_whitespace);
            let wrap_word = word_start && !space && col > 0 && !g.is_empty() && {
                let mut used = col;
                text[offset..]
                    .graphemes(true)
                    .take_while(|part| !part.chars().next().unwrap().is_whitespace())
                    .any(|part| {
                        used += cells(part);
                        used > width
                    })
            };
            word_start = space;
            if !newline && (col == width || col + size > width || wrap_word) {
                rows.push(start..i);
                start = i;
                col = if width >= indent + 2 { indent } else { 0 };
            }
            if self.cursor == i {
                cursor = (rows.len(), col.min(width - 1) as u16);
            }
            if line_break {
                rows.push(start..i);
                start = i + g.len();
                indent = Self::prefix(&self.text[start..]).chars().count();
                col = 0;
            } else {
                col += size;
            }
            if rows.len() >= limit {
                return (rows, cursor.0, cursor.1);
            }
        }
        rows.push(start..range.end);
        (rows, cursor.0, cursor.1)
    }
}
