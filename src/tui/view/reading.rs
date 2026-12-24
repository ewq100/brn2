//! Measure immutable text once per width. Scrolling and moving between
//! matches only style the visible lines. A trail remembers positions only.
use super::*;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(in crate::tui) struct Find {
    pub terms: Vec<String>,
    pub hit: usize,
    pub hits: usize,
    pub follow: bool,
    layout: Option<Document>,
}

struct Document {
    text: Measured<'static>,
    markdown: bool,
    // Cumulative number of matches through each row. Empty for normal reading.
    counts: Vec<usize>,
}

// A repeated word or a shorter clue inside another word is one
// highlighted passage. Keep the same ranges for jumps and drawing.
fn matches_in(line: &str, terms: &[String]) -> Vec<std::ops::Range<usize>> {
    if let [term] = terms {
        return search::ranges(line, term);
    }
    let mut hits: Vec<_> = terms
        .iter()
        .flat_map(|term| search::ranges(line, term))
        .collect();
    hits.sort_unstable_by_key(|r| r.start);
    hits.dedup_by(|next, prev| {
        if next.start >= prev.end {
            return false;
        }
        prev.end = prev.end.max(next.end);
        true
    });
    hits
}

impl Find {
    pub fn new(query: &str) -> Self {
        Self::all(&[query.to_owned()])
    }

    pub fn all(terms: &[String]) -> Self {
        Self {
            terms: terms
                .iter()
                .filter(|q| !q.is_empty())
                .map(|q| q.to_lowercase())
                .collect(),
            follow: true,
            ..Self::default()
        }
    }

    pub fn pause(&mut self) -> Self {
        self.layout = None;
        std::mem::take(self)
    }

    pub fn jump(&mut self, forward: bool) {
        if self.hits > 0 {
            let step = if forward { 1 } else { self.hits - 1 };
            self.hit = (self.hit + step) % self.hits;
            self.follow = true;
        }
    }

    pub(super) fn page(
        &mut self,
        prefix: Text<'static>,
        raw: &str,
        markdown: bool,
        area: Rect,
        scroll: &mut usize,
    ) -> (Paragraph<'static>, usize) {
        if self
            .layout
            .as_ref()
            .is_none_or(|v| v.markdown != markdown || v.text.width != area.width)
        {
            let mut text = Measured::new(area.width);
            for line in prefix.lines {
                text.push(line);
            }
            let mut counts = vec![];
            self.hits = 0;
            if self.terms.is_empty() {
                for line in reader::markdown(&body(raw), markdown).lines {
                    text.push(line);
                }
            } else {
                counts.resize(text.starts.len(), 0);
                for line in body(raw).lines() {
                    let style = if line.starts_with("# ") || line.starts_with("## ") {
                        line.to_owned().fg(MINT).bold()
                    } else {
                        line.to_owned().fg(INK)
                    };
                    text.push_searchable(Line::from(style), &self.terms);
                }
                for (_, line) in &text.starts[counts.len()..] {
                    self.hits += matches_in(&line.spans[0].content, &self.terms).len();
                    counts.push(self.hits);
                }
            }
            if text.starts.is_empty() {
                text.push(Line::from("Empty note".fg(MUTED)));
            }
            self.layout = Some(Document {
                text,
                markdown,
                counts,
            });
        }
        let layout = self.layout.as_ref().unwrap();
        if self.follow && self.hits > 0 {
            self.hit = self.hit.min(self.hits - 1);
            let row = layout.counts.partition_point(|&count| count <= self.hit);
            let (start, line) = &layout.text.starts[row];
            let line = &line.spans[0].content;
            let previous = layout.counts[..row].last().copied().unwrap_or(0);
            let end = matches_in(line, &self.terms)[self.hit - previous].end;
            let through = wrapped_height(&Line::raw(&line[..end]), area.width);
            *scroll = (start + through).saturating_sub(usize::from(area.height).div_ceil(2));
        }
        layout
            .text
            .viewport(area.height, scroll, (self.hits > 0).then_some(self))
    }

    fn highlight<'a>(&self, i: usize, line: &Line<'a>) -> Line<'a> {
        let counts = &self.layout.as_ref().unwrap().counts;
        let at = counts[..i].last().copied().unwrap_or(0);
        if counts[i] == at {
            return line.clone();
        }
        let raw = &line.spans[0].content;
        let mut row = Line::default().style(line.spans[0].style);
        let mut pos = 0;
        for (at, hit) in (at..).zip(matches_in(raw, &self.terms)) {
            row.push_span(raw[pos..hit.start].to_owned());
            row.push_span(
                raw[hit.clone()]
                    .to_owned()
                    .bg(if at == self.hit { GOLD } else { MINT })
                    .fg(PAPER)
                    .bold(),
            );
            pos = hit.end;
        }
        row.push_span(raw[pos..].to_owned());
        row
    }
}

// Ratatui scrolls by u16 rows. Locate the first visible line in document
// coordinates and give the widget only the offset within that line.
pub(super) fn viewport<'a>(
    lines: Text<'a>,
    area: Rect,
    scroll: &mut usize,
) -> (Paragraph<'a>, usize) {
    let mut page = Measured::new(area.width);
    for line in lines.lines {
        page.push(line);
    }
    page.viewport(area.height, scroll, None)
}

// A completed chat exchange is immutable. Keep its line positions so
// typing, scrolling and incoming tokens need only redraw visible rows.
#[derive(Default)]
pub(in crate::tui) struct Measured<'a> {
    pub width: u16,
    pub rows: usize,
    starts: Vec<(usize, Line<'a>)>,
}

// A frozen comparison or source review doesn't know the pane width until
// the first draw. Keep the styled lines once, reflowing only on resize.
impl<'a> From<Text<'a>> for Measured<'a> {
    fn from(text: Text<'a>) -> Self {
        Self {
            starts: text.lines.into_iter().map(|line| (0, line)).collect(),
            ..Self::default()
        }
    }
}

impl<'a> Measured<'a> {
    pub fn new(width: u16) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }

    pub(super) fn page(&mut self, area: Rect, scroll: &mut usize) -> (Paragraph<'a>, usize) {
        if self.width != area.width {
            let previous = std::mem::replace(self, Self::new(area.width));
            self.starts.reserve(previous.starts.len());
            for (_, line) in previous.starts {
                self.push(line);
            }
        }
        self.viewport(area.height, scroll, None)
    }

    pub fn center(&self, prefix: &Line, height: u16) -> usize {
        let mut through = wrapped_height(prefix, self.width);
        if through > usize::from(u16::MAX) {
            through = chunks(prefix, &[])
                .iter()
                .map(|p| wrapped_height(p, self.width))
                .sum();
        }
        (self.rows + through).saturating_sub(usize::from(height).div_ceil(2))
    }

    pub fn push(&mut self, line: Line<'a>) {
        self.push_searchable(line, &[]);
    }

    fn push_searchable(&mut self, line: Line<'a>, query: &[String]) {
        // Adjacent rows of a table or log often differ only in values.
        // For printable ASCII, equal word boundaries mean equal wrapping.
        if let Some((start, previous)) = self.starts.last()
            && let ([a], [b]) = (&line.spans[..], &previous.spans[..])
            && a.content.len() > self.width.into()
            && a.content.len() == b.content.len()
            && a.content.bytes().zip(b.content.bytes()).all(|(a, b)| {
                (b' '..=b'~').contains(&a)
                    && (b' '..=b'~').contains(&b)
                    && (a == b' ') == (b == b' ')
            })
        {
            let size = self.rows - start;
            self.starts.push((self.rows, line));
            self.rows += size;
            return;
        }
        let size = wrapped_height(&line, self.width);
        if size > usize::from(u16::MAX) {
            for part in chunks(&line, query) {
                let size = wrapped_height(&part, self.width);
                self.starts.push((self.rows, part));
                self.rows += size;
            }
        } else {
            self.starts.push((self.rows, line));
            self.rows += size;
        }
    }

    pub fn with_tail(
        &mut self,
        tail: Text<'a>,
        height: u16,
        scroll: &mut usize,
    ) -> (Paragraph<'a>, usize) {
        let (end, rows) = (self.starts.len(), self.rows);
        for line in tail.lines {
            self.push(line);
        }
        let page = self.viewport(height, scroll, None);
        self.starts.truncate(end);
        self.rows = rows;
        page
    }

    fn viewport(
        &self,
        height: u16,
        scroll: &mut usize,
        find: Option<&Find>,
    ) -> (Paragraph<'a>, usize) {
        let height = usize::from(height);
        let max = self.rows.saturating_sub(height);
        *scroll = (*scroll).min(max);
        let first = self
            .starts
            .partition_point(|(start, _)| *start <= *scroll)
            .saturating_sub(1);
        let offset = self
            .starts
            .get(first)
            .map_or(0, |(start, _)| *scroll - start);
        let visible = self.starts[first..]
            .iter()
            .take_while(|(start, _)| *start < *scroll + height)
            .enumerate()
            .map(|(i, (_, line))| match find {
                Some(find) => find.highlight(first + i, line),
                None => line.clone(),
            });
        let page = Paragraph::new(Text::from_iter(visible))
            .wrap(Wrap { trim: false })
            .scroll((offset as u16, 0));
        (page, max)
    }
}

// Even one logical line can be taller than Ratatui's scroll range. Bound
// each piece by grapheme count, preferring to break between words.
fn chunks(line: &Line, query: &[String]) -> Vec<Line<'static>> {
    let mut parts = Vec::new();
    let mut part = Line::default().style(line.style);
    let mut count = 0;
    for span in &line.spans {
        let mut start = 0;
        let matches = matches_in(&span.content, query);
        for (i, g) in span.content.grapheme_indices(true) {
            count += 1;
            if count >= u16::MAX - u16::MAX / 4 || (count > u16::MAX / 2 && g == " ") {
                let end = i + g.len();
                // Keep phrases intact when choosing a visual break.
                let at = matches.partition_point(|m| m.end <= end);
                if count < u16::MAX && matches.get(at).is_some_and(|m| m.start < end) {
                    continue;
                }
                part.push_span(Span::styled(
                    span.content[start..end].to_owned(),
                    span.style,
                ));
                parts.push(part);
                part = Line::default().style(line.style);
                start = end;
                count = 0;
            }
        }
        if start < span.content.len() {
            part.push_span(Span::styled(span.content[start..].to_owned(), span.style));
        }
    }
    if count > 0 {
        parts.push(part);
    }
    parts
}

pub(super) fn wrapped_height(line: &Line, width: u16) -> usize {
    if line.width() <= usize::from(width) {
        return 1;
    }
    Paragraph::new(line.clone())
        .wrap(Wrap { trim: false })
        .line_count(width)
}
