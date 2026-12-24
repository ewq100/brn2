//! Copy only the reader cells the owner selected. Never include a neighbouring
//! pane, border or the blank continuation cell of a wide grapheme.
use ratatui::{buffer::Buffer, layout::Rect, style::Style, text::Span};
use std::io::{self, Write};
use std::process::{Command, Stdio};

pub(super) fn copy(value: &str) -> String {
    if value.is_empty() {
        return "Nothing to copy".into();
    }
    fn write(value: &str) -> io::Result<bool> {
        let mut child = Command::new("/usr/bin/pbcopy")
            .env("LC_ALL", "en_US.UTF-8")
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let sent = child.stdin.take().unwrap().write_all(value.as_bytes());
        let status = child.wait()?;
        sent?;
        Ok(status.success())
    }
    if matches!(write(value), Ok(true)) {
        "Copied to clipboard".into()
    } else {
        "Copy failed · M for terminal selection".into()
    }
}

pub(super) fn paste() -> Option<String> {
    let output = Command::new("/usr/bin/pbpaste")
        .env("LC_ALL", "en_US.UTF-8")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

pub(super) struct Drag {
    pub area: Rect,
    pub anchor: (u16, u16),
    pub end: (u16, u16),
}

impl Drag {
    pub fn new(area: Rect, x: u16, y: u16) -> Self {
        Self {
            area,
            anchor: (y, x),
            end: (y, x),
        }
    }

    pub fn extend(&mut self, x: u16, y: u16) {
        self.end = (
            y.clamp(self.area.y, self.area.bottom() - 1),
            x.clamp(self.area.x, self.area.right() - 1),
        );
    }

    fn rows(&self) -> impl Iterator<Item = Rect> {
        let (top, left) = self.anchor.min(self.end);
        let (bottom, right) = self.anchor.max(self.end);
        (top..=bottom).map(move |y| {
            let start = if y == top { left } else { self.area.x };
            let end = if y == bottom {
                right + 1
            } else {
                self.area.right()
            };
            Rect::new(start, y, end - start, 1)
        })
    }

    pub fn highlight(&self, buffer: &mut Buffer, style: Style) {
        if self.anchor != self.end {
            for row in self.rows() {
                buffer.set_style(row, style);
            }
        }
    }

    pub fn text(&self, buffer: &Buffer) -> String {
        let mut text = String::new();
        for row in self.rows() {
            if row.y != self.anchor.0.min(self.end.0) {
                text.push('\n');
            }
            let mut x = self.area.x;
            while x < row.right() {
                let symbol = buffer[(x, row.y)].symbol();
                x += Span::raw(symbol).width().max(1) as u16;
                if x > row.x {
                    text.push_str(symbol);
                }
            }
            text.truncate(text.trim_end_matches(' ').len());
        }
        text
    }
}
