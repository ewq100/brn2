use super::*;
use ratatui::widgets::{BorderType, Scrollbar, ScrollbarState};
use similar::{ChangeTag, DiffTag, TextDiff};
use unicode_segmentation::UnicodeSegmentation;

const HELP: &str = "MY WORK
F2              Tasks and follow-ups · F2 again returns
T               See or add tasks for this document
n / e / d       Add, edit or record completion
Tab             Switch filters or move to the next field
l / h           Compare evidence or see task history
v / p           View the document or receipt on record
Ctrl S / Esc    Save a form or go back

F5 in chat      Keep the selected or latest answer

CATCH UP IN CHAT
F3              See changes · F3 again returns
↑ ↓   Enter     Choose and inspect with an empty prompt
← →             Switch day or move between changes
F4 / F5 / F6    Mark reviewed, refresh or undo a review
F7 / F8 / F9    Before, open or browse individual saves
F10             Quote changed lines in the draft

NAVIGATE
:   Ctrl P      Search commands
Ctrl F          Find in this note or linked revision
/ in a source   Find here · [ and ] move between hits
N in a source   Open the newest revision · Esc returns
@               Open a note by name
b               Hide or show the sidebar
t               Switch light / dark theme
Drag            Copy visible text on macOS
Right click     Paste in a field on macOS
y               Copy whole note or answer on macOS
M               Toggle mouse for native selection
m               Toggle Markdown preview
1  2  3         Note, sources, revision history
l               Links and backlinks · Esc returns
h               Browse history · [ older · ] newer
↑ ↓   j k       Browse notes
Enter   Tab     Switch focus between list and document
PgUp   PgDn     Scroll text from either pane
Home   End      Jump to first or last
/               Search all notes · blank lists everything
[ ]             Previous or next match in note
Esc             Back · leave search · clear marks
R               Reload from disk

WRITE
i               Import a file or scan a folder
I               Inbox location and latest results
v               View PDF or next inspected page on macOS
p               Open a PDF page by number on macOS
c               Capture a note or resume a draft
Ctrl S          Save capture
Ctrl D twice    Discard draft
n               Create in $EDITOR
e               Edit in $EDITOR
s               Compare sources · f toggles full text
r               Review changed sources and edit
U               Update an article from its current sources
S / D           Apply or discard an article update
u               Undo last revision in this session

ASK  ·  macOS
Q               Return to the conversation
Ctrl E          Edit a passage from the conversation
Ctrl R          Draft a rewrite request in Edit
Ctrl Q          Review a chat suggestion
Ctrl Z          Review undo of the last chat edit
e   a           Refine or apply on the review screen
Space           Mark or unmark a note for the agent
a               Ask about marked notes or the active one
w               Write a cited article from those notes
F               Check facts against original sources
d               Writing details for this article revision
A               Set each agent's model and effort
Ctrl O          Pick evidence while composing
Ctrl N          New line in agent prompt
Ctrl A / E      Line start / end
Ctrl U / K      Erase to line start / end
Ctrl W          Delete previous word
Tab             Switch agent while composing
g               Show the latest question and answer
l               Browse notes opened for this answer
x               Stop the active agent
E               Edit a failed or stopped request

?               Toggle this guide
q               Quit";

pub(super) fn document(frame: &mut Frame, app: &mut App, area: Rect) {
    let ask = app.prompt == Some(Prompt::Ask) || app.prompt.is_some_and(Prompt::panel);
    let active = app.reading || !app.sidebar;
    let accent = if ask || app.page == Page::Answer {
        LILAC
    } else if active {
        SKY
    } else {
        EDGE
    };
    let compact = area.height < 9;
    let mut inner = inset(area, 2, 1);
    if !compact
        && !ask
        && app.note.is_some()
        && matches!(app.page, Page::Note | Page::History | Page::Sources)
    {
        let mut x = inner.x;
        for (page, key, title) in [
            (Page::Note, '1', "Note"),
            (Page::Sources, '2', "Sources"),
            (Page::History, '3', "History"),
        ] {
            let width = title.len() as u16 + 4;
            if x + width > inner.right() {
                break;
            }
            let rect = Rect::new(x, inner.y, width, 1);
            let mut line = Line::from(vec![
                format!(" {key} ").fg(SKY),
                format!("{title} ").fg(MUTED),
            ]);
            if app.page == page {
                line = Line::from(format!(" {key} {title} "))
                    .bg(FOCUS)
                    .fg(INK)
                    .bold();
            }
            frame.render_widget(line, rect);
            app.targets.push((rect, Target::Key(Char(key))));
            x += width + 1;
        }
        if app.reader_note().is_some() && x + 9 <= inner.right() {
            let rect = Rect::new(x, inner.y, 9, 1);
            frame.render_widget(Line::from(vec![" l ".fg(SKY), "Links ".fg(MUTED)]), rect);
            app.targets.push((rect, Target::Key(Char('l'))));
            x += 10;
        }
        if app.reader_note().is_some() && x + 9 <= inner.right() {
            let rect = Rect::new(x, inner.y, 9, 1);
            frame.render_widget(Line::from(" T Tasks ".fg(MINT).bold()), rect);
            app.targets.push((rect, Target::Key(Char('T'))));
        }
        let pad = if area.height >= 13 { 2 } else { 1 };
        inner.y += pad;
        inner.height -= pad;
    }
    let text = inner;
    app.page_size = text.height.saturating_sub(1).max(1);
    let mut lines: Text = Text::default();
    let mut warning_rows = 0;
    let mut follow = None;
    let mut subtitle = String::new();
    let name = if let Some(mode) = app.prompt.filter(|p| p.panel()) {
        agent_panel(app, mode, &mut lines)
    } else if ask {
        subtitle = format!("{} selected  ·  PgUp/Dn scroll", app.scope().len());
        lines.push_line(format!("{}  ·  {} effort", app.agent.model, app.agent.effort).fg(LILAC));
        lines.push_line("Evidence    ^O  Change selection".fg(SKY).bold());
        for (key, revision) in app.selected() {
            lines.push_line(format!("  ◆  {}  ·  v{revision}", label(&key)).fg(INK));
        }
        lines.push_line("");
        if app.marked.is_empty() && app.note.as_ref().is_some_and(|n| n.pdf.is_some()) {
            if crate::setup::executable("pdftoppm").is_some() {
                lines.push_line("A selected PDF can share individual page images.".fg(MUTED));
            } else {
                lines.push_line("PDF text only · pdftoppm missing · run brn2 doctor".fg(GOLD));
            }
        } else if !app.marked.is_empty() {
            lines.push_line("Selected PDFs may share page images when available.".fg(MUTED));
        }
        if let Some(key) = &app.article_key {
            lines.push_line(
                "Sends instructions and evidence access. Includes the existing article on update."
                    .fg(GOLD),
            );
            format!("Write with {}  /  {}", app.agent.name, label(key))
        } else {
            lines.push_line(
                "Read only · Sends instructions and allows access to these notes.".fg(MUTED),
            );
            format!("Ask {}", app.agent.name)
        }
    } else if let Some(visit) = app.trail.last() {
        let link = &visit.link;
        let direction = if matches!(visit.from, Page::Answer | Page::Chat) {
            "Opened"
        } else if link.incoming {
            "Backlink"
        } else {
            "Link"
        };
        subtitle = format!("v{} of {}", link.revision, link.current);
        if app.find.query.is_empty() {
            subtitle.push_str("  ·  Read only");
        }
        follow = show_text(
            &mut lines,
            &visit.note.text,
            &mut app.find,
            app.markdown,
            &mut subtitle,
            &link.key,
        );
        if lines.lines.is_empty() {
            lines.push_line("Empty note".fg(MUTED));
        }
        format!("{direction}  /  {}", label(&link.key))
    } else if app.page == Page::Inbox {
        lines.push_line("Watching this folder while BRN is open".fg(SKY).bold());
        lines.push_line(label(&app.inbox.display().to_string()));
        lines.push_line("");
        lines.push_line("Drop in PDF, EML or Send to BRN captures. Originals stay in place.");
        lines.push_line("Press i to import another file or scan a folder.".fg(MUTED));
        lines.push_line("");
        if app.last_import.is_empty() {
            lines.push_line("Waiting for files…".fg(MUTED));
        } else {
            lines.extend(Text::raw(body(&app.last_import)));
        }
        "Inbox".into()
    } else if app.page == Page::Help {
        for line in HELP.lines() {
            if let Some((at, _)) = line.char_indices().nth(16) {
                lines.push_line(Line::from(vec![line[..at].fg(SKY), line[at..].fg(INK)]));
            } else {
                lines.push_line(line.fg(LILAC).bold());
            }
        }
        "Keyboard guide".into()
    } else if app.page == Page::Answer {
        if let Some(response) = &app.response {
            subtitle = if response.outcome == Outcome::Ready {
                format!("{} opened", app.opened.len())
            } else {
                "No answer saved".into()
            };
            if !response.report.is_empty() {
                lines.extend(Text::raw(body(&response.report)).fg(GOLD).bold());
            }
            if response.outcome == Outcome::Ready {
                #[cfg(target_os = "macos")]
                if let Some(update) = &response.update {
                    lines.push_line(
                        format!(
                            "Review update  ·  {}  ·  v{}",
                            label(&update.key),
                            update.base
                        )
                        .fg(GOLD)
                        .bold(),
                    );
                    diff_lines(
                        &mut lines,
                        &body(&update.previous),
                        &body(&update.body),
                        true,
                    );
                    lines.push_line("");
                    lines.push_line("Proposed article".fg(LILAC).bold());
                }
                if response.body.trim().is_empty() {
                    lines.push_line("No answer.".fg(GOLD));
                } else {
                    lines.extend(markdown(&body(&response.body), app.markdown));
                }
                lines.push_line("");
                lines.push_line("Request & evidence".fg(LILAC).bold());
                lines.extend(Text::raw(body(&app.answer)).fg(MUTED));
            } else {
                lines.extend(Text::raw(body(&app.answer)));
            }
        } else {
            lines.push_line(
                format!("{}  ·  {} effort", app.agent.model, app.agent.effort).fg(LILAC),
            );
            lines.push_line("");
            lines.extend(Text::raw(body(&app.answer)));
            use std::sync::atomic::Ordering;
            let opened = app.progress.opened.load(Ordering::Relaxed);
            let pages = app.progress.pages.load(Ordering::Relaxed);
            subtitle = format!("Notes opened  {opened}  ·  PDF pages  {pages}");
            let partial = app.progress.partial.lock().unwrap();
            if !app.stopping()
                && app.submitted.as_ref().is_some_and(|q| q.article.is_none())
                && !partial.is_empty()
            {
                lines.push_line("Answering…".fg(LILAC).bold());
                lines.extend(markdown(&body(&partial), app.markdown));
            } else {
                lines.push_line("You can browse notes while this runs.".fg(MUTED));
            }
        }
        "Agent response".into()
    } else if let Some(note) = &app.note {
        let key = label(app.key().unwrap());
        subtitle = format!("v{}", note.revision);
        if let Some(doc) = note.pdf {
            subtitle.push_str(&format!("  ·  PDF  ·  {} pages", doc.pages));
        }
        if !note.inputs.is_empty() {
            subtitle.push_str(&format!(
                "  ·  {} source{}",
                note.inputs.len(),
                if note.inputs.len() == 1 { "" } else { "s" }
            ));
        }
        if app.page == Page::Sources {
            lines = app.sources.clone();
            let caption = if app.full_sources {
                "Sources"
            } else {
                "Changes"
            };
            format!("{caption}  /  {key}")
        } else if app.page == Page::History {
            let old = app.history.as_ref().unwrap();
            subtitle = format!("v{} of {}  ·  Read only", old.revision, note.revision);
            lines.push_line(saved_at(old));
            if old.change.is_some() {
                writing_details(old, &mut lines, false);
                lines.push_line("");
            }
            lines.extend(markdown(&body(&old.text), app.markdown));
            format!("History  /  {key}")
        } else {
            for i in &note.inputs {
                if i.stale {
                    let warning = if i.used == i.current {
                        format!("▌ Evidence behind {} changed", label(&i.key))
                    } else {
                        format!("▌ {} changed   v{} → v{}", label(&i.key), i.used, i.current)
                    };
                    lines.push_line(warning.fg(GOLD).bg(WARM).bold());
                }
            }
            if !lines.lines.is_empty() {
                lines.push_line(
                    Line::from(vec![
                        "▌ ".fg(GOLD),
                        "s ".fg(GOLD).bold(),
                        "Compare    ".fg(INK),
                        "r ".fg(GOLD).bold(),
                        "Review".fg(INK),
                    ])
                    .bg(WARM),
                );
                warning_rows = Paragraph::new(lines.clone())
                    .wrap(Wrap { trim: false })
                    .line_count(text.width);
                lines.push_line("");
            }
            if let Some(file) = &note.file {
                lines.push_line(label(file).fg(MUTED));
                lines.push_line("");
            }
            follow = show_text(
                &mut lines,
                &note.text,
                &mut app.find,
                app.markdown,
                &mut subtitle,
                &key,
            );
            key
        }
    } else if app.query.is_some() {
        lines.push_line("/  Try another search");
        lines.push_line("Esc  Return home");
        "No matches".into()
    } else {
        lines.push_line("Capture your first note".fg(SKY).bold());
        lines.push_line("");
        lines.push_line("Press c and give it a name. Start writing on the next line, then press Ctrl+S to save.");
        lines.push_line("");
        lines.push_line("Press i to import a PDF or email, or I to see your automatic Inbox.");
        lines.push_line("");
        lines.push_line("Press : to explore commands.".fg(MUTED));
        "Welcome to BRN 2".into()
    };
    let (page, max) = viewport(lines, text, &mut app.scroll, follow);
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(format!(" {name} ").fg(if ask { LILAC } else { INK }).bold());
    if cfg!(target_os = "macos")
        && !compact
        && app.page != Page::Answer
        && app.prompt.is_none()
        && app.copy_body().is_some()
        && Span::raw(&name).width() + 13 <= usize::from(area.width)
    {
        block = block.title(Line::from(" y Copy ".fg(SKY).bold()).right_aligned());
        app.targets.push((
            Rect::new(area.right() - 9, area.y, 8, 1),
            Target::Key(Char('y')),
        ));
    }
    if !subtitle.is_empty() {
        block = block.title_bottom(format!(" {subtitle} ").fg(MUTED));
    }
    if let Some(percent) = (app.scroll * 100).checked_div(max) {
        block = block.title_bottom(Line::from(format!(" {percent}% ").fg(SKY)).right_aligned());
    }
    frame.render_widget(block, area);
    app.targets.push((text, Target::Reader));
    if warning_rows > app.scroll {
        let height = usize::from(text.height);
        let visible = warning_rows - app.scroll;
        frame.render_widget(
            Block::default().bg(WARM),
            Rect::new(text.x, text.y, text.width, visible.min(height) as u16),
        );
        if visible <= height && text.width >= 23 {
            let y = text.y + visible as u16 - 1;
            app.targets
                .push((Rect::new(text.x + 2, y, 9, 1), Target::Key(Char('s'))));
            app.targets
                .push((Rect::new(text.x + 15, y, 8, 1), Target::Key(Char('r'))));
        }
    }
    frame.render_widget(page, text);
    if app.prompt.is_none() {
        let hits = if app.page == Page::Answer && app.response.is_some() {
            citations(
                frame,
                text,
                None,
                app.opened.iter().map(|(k, r)| (k.as_str(), *r)),
            )
        } else if let Some(note) = app.reader_note() {
            citations(
                frame,
                text,
                None,
                note.inputs.iter().map(|i| (i.key.as_str(), i.used)),
            )
        } else {
            vec![]
        };
        app.targets.extend(hits);
    }
    if max > 0 {
        let mut state = ScrollbarState::new(max + 1).position(app.scroll);
        let track = Scrollbar::default()
            .begin_symbol(None)
            .end_symbol(None)
            .track_symbol(Some("│"))
            .track_style(EDGE)
            .thumb_symbol("┃")
            .thumb_style(SKY);
        frame.render_stateful_widget(track, inset(area, 0, 1), &mut state);
    }
}

fn show_text(
    lines: &mut Text<'static>,
    raw: &str,
    find: &mut crate::tui::links::Find,
    markdown_enabled: bool,
    subtitle: &mut String,
    key: &str,
) -> Option<(usize, Line<'static>)> {
    let mut follow = None;
    let query = &find.query;
    find.hits = 0;
    if query.is_empty() {
        lines
            .lines
            .extend(markdown(&body(raw), markdown_enabled).lines);
    } else {
        for line in body(raw).lines() {
            let mut row = Line::default();
            let mut pos = 0;
            for hit in search::ranges(line, query) {
                row.push_span(line[pos..hit.start].to_owned());
                let active = find.hits == find.hit;
                row.push_span(
                    line[hit.clone()]
                        .to_owned()
                        .bg(if active { GOLD } else { MINT })
                        .fg(PAPER)
                        .bold(),
                );
                if active && find.follow {
                    follow = Some((lines.lines.len(), row.clone()));
                }
                find.hits += 1;
                pos = hit.end;
            }
            row.push_span(line[pos..].to_owned());
            lines.push_line(if line.starts_with("# ") || line.starts_with("## ") {
                row.fg(MINT).bold()
            } else {
                row.fg(INK)
            });
        }
        if find.hits > 0 {
            *subtitle = format!("Match {}/{}   ·   {subtitle}", find.hit + 1, find.hits);
        } else if key.to_lowercase().contains(query.as_str()) {
            *subtitle = format!("Name match   ·   {subtitle}");
        } else {
            *subtitle = format!("No match  ·  {subtitle}");
        }
    }
    follow
}

// Hit-test complete tokens in the visible rows only. The caller supplies
// real opened revisions or saved inputs. Prose cannot add a target.
pub(super) fn citations<'a>(
    frame: &mut Frame,
    area: Rect,
    turn: Option<usize>,
    sources: impl Iterator<Item = (&'a str, i64)>,
) -> Targets {
    let mut result = vec![];
    let tokens: Vec<_> = sources
        .map(|(key, revision)| format!("[[{key}@{revision}]]"))
        .collect();
    if tokens.is_empty() {
        return result;
    }
    for y in area.y..area.bottom() {
        let mut row = String::new();
        let mut x = area.x;
        while x < area.right() {
            let symbol = frame.buffer_mut()[(x, y)].symbol();
            row.push_str(symbol);
            x += Span::raw(symbol).width().max(1) as u16;
        }
        if !row.contains("[[") {
            continue;
        }
        for (i, token) in tokens.iter().enumerate() {
            for (offset, _) in row.match_indices(token) {
                let x = area.x + Span::raw(&row[..offset]).width() as u16;
                result.push((
                    Rect::new(x, y, Span::raw(token).width() as u16, 1),
                    Target::Citation(turn, i),
                ));
            }
        }
    }
    result
}

// Ratatui scrolls by u16 rows. Locate the first visible line in document
// coordinates and give the widget only the offset within that line.
pub(super) fn viewport<'a>(
    lines: Text<'a>,
    area: Rect,
    scroll: &mut usize,
    follow: Option<(usize, Line)>,
) -> (Paragraph<'a>, usize) {
    let mut page = Measured::new(area.width);
    for (i, line) in lines.lines.into_iter().enumerate() {
        if let Some((at, prefix)) = &follow
            && *at == i
        {
            *scroll = page.center(prefix, area.height);
        }
        page.push(line);
    }
    page.viewport(area.height, scroll)
}

// A completed chat exchange is immutable. Keep its line positions so
// typing, scrolling and incoming tokens need only redraw visible rows.
pub(super) struct Measured<'a> {
    pub width: u16,
    pub rows: usize,
    starts: Vec<(usize, Line<'a>)>,
}

impl<'a> Measured<'a> {
    pub fn new(width: u16) -> Self {
        Self {
            width,
            rows: 0,
            starts: Vec::new(),
        }
    }

    pub fn center(&self, prefix: &Line, height: u16) -> usize {
        let mut through = wrapped_height(prefix, self.width);
        if through > usize::from(u16::MAX) {
            through = chunks(prefix)
                .iter()
                .map(|p| wrapped_height(p, self.width))
                .sum();
        }
        (self.rows + through).saturating_sub(usize::from(height).div_ceil(2))
    }

    pub fn push(&mut self, line: Line<'a>) {
        let size = wrapped_height(&line, self.width);
        if size > usize::from(u16::MAX) {
            for part in chunks(&line) {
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
        let page = self.viewport(height, scroll);
        self.starts.truncate(end);
        self.rows = rows;
        page
    }

    fn viewport(&self, height: u16, scroll: &mut usize) -> (Paragraph<'a>, usize) {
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
            .take(height)
            .map(|(_, line)| line.clone());
        let page = Paragraph::new(Text::from_iter(visible))
            .wrap(Wrap { trim: false })
            .scroll((offset as u16, 0));
        (page, max)
    }
}

// Even one logical line can be taller than Ratatui's scroll range. Bound
// each piece by grapheme count, preferring to break between words.
fn chunks(line: &Line) -> Vec<Line<'static>> {
    let mut parts = Vec::new();
    let mut part = Line::default().style(line.style);
    let mut count = 0;
    for span in &line.spans {
        let mut start = 0;
        for (i, g) in span.content.grapheme_indices(true) {
            count += 1;
            if count == u16::MAX || (count > u16::MAX / 2 && g == " ") {
                let end = i + g.len();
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

pub(super) fn markdown(text: &str, preview: bool) -> Text<'static> {
    if !preview {
        return Text::raw(text.to_owned());
    }
    let mut out = Text::default();
    let mut code = false;
    for line in text.lines() {
        if let Some(language) = line.strip_prefix("```") {
            code = !code;
            out.push_line(format!("── {language}").fg(EDGE));
        } else if code {
            out.push_line(format!("  {line}").fg(MINT).bg(RAIL));
        } else if let Some(title) = line.strip_prefix("# ") {
            out.push_line(format!("◆  {title}").fg(SKY).bold());
        } else if let Some(title) = line
            .strip_prefix("## ")
            .or_else(|| line.strip_prefix("### "))
        {
            out.push_line(title.to_owned().fg(LILAC).bold());
        } else if let Some(quote) = line.strip_prefix("> ") {
            out.push_line(format!("│ {quote}").fg(MUTED).italic());
        } else {
            let mut row = Line::default();
            let mut rest = line;
            for (prefix, glyph, color) in [
                ("- [x] ", "✓  ", MINT),
                ("- [ ] ", "□  ", GOLD),
                ("- ", "•  ", SKY),
                ("* ", "•  ", SKY),
            ] {
                if let Some(value) = rest.strip_prefix(prefix) {
                    row.push_span(glyph.fg(color));
                    rest = value;
                    break;
                }
            }
            while let Some((at, open, close)) = [("**", "**"), ("`", "`"), ("[[", "]]")]
                .into_iter()
                .filter_map(|(a, b)| rest.find(a).map(|pos| (pos, a, b)))
                .min_by_key(|t| t.0)
            {
                let tail = &rest[at + open.len()..];
                let Some(end) = tail.find(close) else {
                    break;
                };
                row.push_span(rest[..at].to_owned());
                let content = tail[..end].to_owned();
                row.push_span(match open {
                    "**" => content.bold().fg(INK),
                    "`" => content.fg(MINT).bg(RAIL),
                    _ => format!("[[{content}]]").fg(LILAC).underlined(),
                });
                rest = &tail[end + close.len()..];
            }
            row.push_span(rest.to_owned());
            out.push_line(row);
        }
    }
    out
}

fn writing_details(note: &crate::notes::Note, lines: &mut Text<'static>, full: bool) {
    let value = |v: &serde_json::Value| label(v.as_str().unwrap_or("?"));
    if let Some(change) = &note.change {
        let action = if change.undo {
            "Undone by you"
        } else {
            "Applied by you"
        };
        lines.push_line(
            format!("{action}  ·  BRN {}", label(&change.app_version))
                .fg(LILAC)
                .bold(),
        );
        if let Some(writer) = &change.writer {
            let refinement = if writer["edited_by_owner"] == true {
                "  ·  edited by you"
            } else {
                ""
            };
            lines.push_line(
                format!(
                    "Suggested by {}  ·  {}  ·  {} effort{refinement}",
                    value(&writer["agent"]),
                    value(&writer["model"]),
                    value(&writer["effort"])
                )
                .fg(MUTED),
            );
        }
        if !change.reason.trim().is_empty() {
            lines.extend(Text::raw(body(&change.reason)).fg(INK));
        }
        if !change.opened.is_empty() {
            let opened = change
                .opened
                .iter()
                .map(|s| format!("{}@{}", label(&s.key), s.revision))
                .collect::<Vec<_>>();
            lines.push_line(format!("Opened for this edit  ·  {}", opened.join("  ·  ")).fg(MUTED));
        }
        if note.provenance.is_none() {
            return;
        }
    }
    let Some(p) = &note.provenance else {
        lines.push_line("Writing details unavailable for this older article.".fg(MUTED));
        return;
    };
    let short = |v: &serde_json::Value| value(v).chars().take(12).collect::<String>();
    if p["origin"] == "conversation" {
        let edited = if p["edited_by_owner"] == true {
            "  ·  edited by you"
        } else {
            ""
        };
        lines.push_line(
            format!(
                "Kept from chat  ·  BRN {}{edited}",
                value(&p["app_version"])
            )
            .fg(LILAC)
            .bold(),
        );
        lines.push_line(format!(
            "{}  ·  {}  ·  {} effort",
            value(&p["agent"]),
            value(&p["model"]),
            value(&p["effort"])
        ));
        if p["answer_app_version"].is_string() {
            lines.push_line(
                format!(
                    "Answer in BRN {}  ·  Instructions {}",
                    value(&p["answer_app_version"]),
                    short(&p["instructions_version"])
                )
                .fg(MUTED),
            );
        }
        return;
    }
    let skill = &p["skill"];
    let instructions = &p["instructions"];
    lines.push_line(
        format!(
            "Written by {}  ·  {}  ·  {} effort",
            value(&p["agent"]),
            value(&p["model"]),
            value(&p["effort"])
        )
        .fg(LILAC)
        .bold(),
    );
    lines.push_line(
        format!(
            "BRN {}  ·  {}  ·  written for v{}",
            value(&p["app_version"]),
            value(&p["route"]),
            p["written_revision"]
        )
        .fg(MUTED),
    );
    lines.push_line(
        format!(
            "Article skill {}  ·  Instructions {}",
            short(&skill["version"]),
            short(&p["instructions_version"])
        )
        .fg(MUTED),
    );
    if full {
        lines.push_line("");
        lines.push_line("Writing skill".fg(SKY).bold());
        lines.extend(Text::raw(body(skill["text"].as_str().unwrap_or_default())));
        lines.push_line("");
        lines.push_line("Agent instructions".fg(SKY).bold());
        if let Some(client) = instructions["client"].as_object() {
            for text in client.values() {
                lines.push_line(value(text));
            }
        }
        lines.extend(Text::raw(body(
            instructions["evidence"].as_str().unwrap_or_default(),
        )));
        lines.push_line("");
        lines.push_line("Available tools".fg(SKY).bold());
        for tool in instructions["tools"].as_array().into_iter().flatten() {
            lines.push_line(format!(
                "{}  ·  {}",
                value(&tool["name"]),
                value(&tool["description"])
            ));
        }
    }
}

fn agent_panel(app: &App, mode: Prompt, lines: &mut Text<'static>) -> String {
    let agent = &app.agent;
    if matches!(mode, Prompt::Agent(_)) {
        lines.push_line(
            format!("{}  ·  {}", agent.model, agent.effort)
                .fg(LILAC)
                .bold(),
        );
        lines.push_line("Edit the model ID and effort below. Leave blank to reset.".fg(INK));
        lines.push_line(format!("Effort  ·  {}", agent.efforts()).fg(SKY));
        lines.push_line("");
        lines.push_line(
            "Saved for this library. BRN checks model access on the next request.".fg(MUTED),
        );
        return format!("Agent settings  /  {}", agent.name);
    }
    let Some((key, note)) = app.visible_article() else {
        return "Article unavailable".to_owned();
    };
    let title = format!("{}  ·  v{}", label(key), note.revision);
    if mode == Prompt::Details {
        writing_details(note, lines, true);
        return format!("Writing details  /  {title}");
    }
    lines.push_line(
        format!(
            "{}  ·  {}  ·  {} effort",
            agent.name, agent.model, agent.effort
        )
        .fg(LILAC)
        .bold(),
    );
    if mode == Prompt::Refresh {
        lines.push_line("Sends this article and only the sources below.".fg(INK));
        lines.push_line("Review the proposed changes before saving.".fg(INK));
        lines.push_line("");
        lines.push_line("Current evidence".fg(SKY).bold());
        for input in &note.inputs {
            let mut line = format!("{}@{}", label(&input.key), input.current);
            if input.used != input.current {
                line.push_str(&format!("  ·  was v{}", input.used));
            } else if input.stale {
                line.push_str("  ·  review this source first");
            }
            lines.push_line(line.fg(if input.stale { GOLD } else { INK }));
        }
        return format!("Update article  /  {title}");
    }
    lines.push_line(
        "Sends this article and gives access to its original sources. No edits.".fg(INK),
    );
    lines.push_line("");
    lines.push_line("Original evidence".fg(SKY).bold());
    for input in &note.inputs {
        let mut line = format!("{}@{}", label(&input.key), input.used);
        if !input.pages.is_empty() {
            line.push_str(&format!("  ·  PDF pages {:?}", input.pages));
        }
        if input.used != input.current {
            line.push_str(&format!("  ·  now v{}", input.current));
        } else if input.stale {
            line.push_str("  ·  underlying evidence changed");
        }
        lines.push_line(line.fg(if input.stale { GOLD } else { INK }));
    }
    lines.push_line("");
    writing_details(note, lines, false);
    format!("Check facts  /  {title}")
}

fn saved_at(note: &crate::notes::Note) -> Line<'static> {
    let text = match &note.saved_local {
        Some(at) => format!("Saved in BRN {at} · local time"),
        None => "Save time unknown".into(),
    };
    Line::from(text.fg(MUTED))
}

pub(in crate::tui) fn sources(app: &mut App) -> Text<'static> {
    let mut lines = Text::default();
    let Some(note) = &app.note else {
        return lines;
    };
    lines.push_line(saved_at(note));
    if note.is_article || note.change.is_some() {
        writing_details(note, &mut lines, false);
        lines.push_line("");
    }
    if let Some(file) = &note.file {
        lines.push_line(label(file).fg(MUTED));
    }
    if note.inputs.is_empty() && note.file.is_none() {
        lines.push_line("No linked sources.".fg(MUTED));
    }
    #[cfg(target_os = "macos")]
    if note.inputs.iter().any(|i| !i.pages.is_empty()) {
        lines.push_line("v  View inspected page · press again for next".fg(SKY));
    }
    let indirect = note.newer_sources.iter().filter(|i| {
        !note
            .inputs
            .iter()
            .any(|direct| direct.key == i.key && direct.used == i.used)
    });
    for input in note.inputs.iter().chain(indirect) {
        let key = label(&input.key);
        if !app.full_sources && !input.pages.is_empty() {
            lines.push_line(
                format!(
                    "Viewed {key}  ·  v{}  ·  pages {:?}",
                    input.used, input.pages
                )
                .fg(SKY),
            );
        }
        if input.stale && input.used == input.current {
            lines.push_line(
                format!("Evidence behind {key} changed. Review {key} before reusing it.").fg(GOLD),
            );
        }
        if !app.full_sources && input.used == input.current {
            continue;
        }
        let mut read = |rev| app.db.read(&input.key, Some(rev)).map(|n| body(&n.text));
        if app.full_sources {
            for (caption, rev, color) in
                [("Used", input.used, GOLD), ("Current", input.current, MINT)]
            {
                if input.used == input.current && caption == "Used" {
                    continue;
                }
                lines.push_line(format!("{caption}   {key}  ·  v{rev}").fg(color).bold());
                if rev == input.used && !input.pages.is_empty() {
                    let pages = input
                        .pages
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    lines.push_line(format!("Inspected pages  {pages}").fg(LILAC));
                }
                match read(rev) {
                    Ok(text) => lines.extend(Text::raw(text)),
                    Err(e) => lines.push_line(crate::storage(e).2.fg(GOLD)),
                }
                lines.push_line("");
            }
            continue;
        }
        lines.push_line(
            format!("{key}   v{} → v{}", input.used, input.current)
                .fg(MINT)
                .bold(),
        );
        match (read(input.used), read(input.current)) {
            (Ok(old), Ok(new)) if old == new => {
                lines.push_line("No visible text changes.".fg(MUTED))
            }
            (Ok(old), Ok(new)) => {
                diff_lines(&mut lines, &old, &new, true);
            }
            (Err(e), _) | (_, Err(e)) => lines.push_line(crate::storage(e).2.fg(GOLD)),
        }
        lines.push_line("");
    }
    lines
}

pub(super) fn diff_lines(lines: &mut Text<'static>, old: &str, new: &str, context: bool) {
    let diff = TextDiff::configure()
        .timeout(std::time::Duration::from_millis(100))
        .diff_lines(old, new);
    for group in diff.grouped_ops(usize::from(context)) {
        let Some(first) = group.iter().find(|op| op.tag() != DiffTag::Equal) else {
            continue;
        };
        let at = if first.tag() == DiffTag::Delete {
            format!("  Previous line {}", first.old_range().start + 1)
        } else {
            format!("  Line {}", first.new_range().start + 1)
        };
        if context || !lines.lines.is_empty() {
            lines.push_line(at.fg(MUTED));
        }
        for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
            let (prefix, color) = match change.tag() {
                ChangeTag::Delete => ("−", ROSE),
                ChangeTag::Insert => ("+", MINT),
                ChangeTag::Equal => (" ", MUTED),
            };
            lines
                .push_line(format!("{prefix} {}", change.value().trim_end_matches('\n')).fg(color));
        }
    }
}
