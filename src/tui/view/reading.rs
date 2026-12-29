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
    matches: Vec<MatchedLine>,
}

// Only lines with hits need a search index. A very long logical line
// can be split for rendering, so track its displayed prefix separately.
struct MatchedLine {
    row: usize,
    first: usize,
    source: usize,
    prefix: usize,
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
                .map(|q| search::fold(q))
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

    fn active(&self) -> Option<(&MatchedLine, &str, std::ops::Range<usize>)> {
        let doc = self.layout.as_ref()?;
        let i = doc.matches.partition_point(|m| m.first <= self.hit);
        let m = doc.matches.get(i.checked_sub(1)?)?;
        let line = doc.text.starts[m.row].1.spans[0].content.as_ref();
        let hits = search::ranges(line, &self.terms);
        Some((m, line, hits.get(self.hit - m.first)?.clone()))
    }

    pub fn passage(&self) -> Option<String> {
        let (_, line, hit) = self.active()?;
        Some(crate::text::excerpt_at(line, hit.start, 140, 320))
    }

    // Undo tab expansion and hidden controls on the selected line only.
    pub fn edit_offset(&self, raw: &str) -> usize {
        let Some((m, _, hit)) = self.active() else {
            return 0;
        };
        let mut visible = 0;
        for (i, c) in raw[m.source..].char_indices() {
            visible += match c {
                '\t' => 4,
                c if c.is_control() => 0,
                c => c.len_utf8(),
            };
            if visible >= m.prefix + hit.end {
                return m.source + i + c.len_utf8();
            }
        }
        raw.len()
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
            let mut matches = Vec::new();
            self.hits = 0;
            if self.terms.is_empty() {
                for line in reader::markdown(&body(raw), markdown).lines {
                    text.push(line);
                }
            } else {
                let mut source = 0;
                for line in raw.split_inclusive('\n') {
                    let visible = body(line.strip_suffix('\n').unwrap_or(line));
                    let style = if visible.starts_with("# ") || visible.starts_with("## ") {
                        visible.fg(MINT).bold()
                    } else {
                        visible.fg(INK)
                    };
                    let start = text.starts.len();
                    text.push_searchable(Line::from(style), &self.terms);
                    let mut prefix = 0;
                    for (row, (_, part)) in text.starts.iter().enumerate().skip(start) {
                        let chunk = &part.spans[0].content;
                        let count = search::ranges(chunk, &self.terms).len();
                        if count > 0 {
                            matches.push(MatchedLine {
                                row,
                                first: self.hits,
                                source,
                                prefix,
                            });
                            self.hits += count;
                        }
                        prefix += chunk.len();
                    }
                    source += line.len();
                }
            }
            if text.starts.is_empty() {
                text.push(Line::from("Empty note".fg(MUTED)));
            }
            self.layout = Some(Document {
                text,
                markdown,
                matches,
            });
        }
        let layout = self.layout.as_ref().unwrap();
        if self.follow && self.hits > 0 {
            self.hit = self.hit.min(self.hits - 1);
            let (m, line, hit) = self.active().unwrap();
            let start = layout.text.starts[m.row].0;
            let through = wrapped_height(&Line::raw(&line[..hit.end]), area.width);
            *scroll = (start + through).saturating_sub(usize::from(area.height).div_ceil(2));
        }
        layout
            .text
            .viewport(area.height, scroll, (self.hits > 0).then_some(self))
    }

    fn highlight<'a>(&self, i: usize, line: &Line<'a>) -> Line<'a> {
        let matches = &self.layout.as_ref().unwrap().matches;
        let Ok(found) = matches.binary_search_by_key(&i, |m| m.row) else {
            return line.clone();
        };
        let at = matches[found].first;
        let raw = &line.spans[0].content;
        let mut row = Line::default().style(line.spans[0].style);
        let mut pos = 0;
        for (at, hit) in (at..).zip(search::ranges(raw, &self.terms)) {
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

    pub(super) fn draw_changes(&mut self, frame: &mut Frame, area: Rect, scroll: &mut usize) {
        let [signs, text] = Layout::horizontal([Length(2), Min(1)]).areas(area);
        let (page, _) = self.page(text, scroll);
        frame.render_widget(page, text);
        for y in 0..area.height {
            let at = *scroll + usize::from(y);
            if at >= self.rows {
                break;
            }
            let i = self.starts.partition_point(|(start, _)| *start <= at);
            let line = &self.starts[i - 1].1;
            let sign = match line.style.fg {
                Some(MINT) => "+",
                Some(ROSE) => "−",
                _ => continue,
            };
            frame.render_widget(Span::styled(sign, line.style), row(signs, y));
        }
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
        let matches = search::ranges(&span.content, query);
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
