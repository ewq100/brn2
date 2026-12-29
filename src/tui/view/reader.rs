use super::evidence::{agent_panel, diff_lines, reply_count, saved_at, writing_details};
use super::*;
use ratatui::widgets::{BorderType, Scrollbar, ScrollbarState};

const HELP: &str = "LIBRARY
Ctrl P then 1–4 Ask, Catch up, My work, Library
F4              Find in the current view
↑ ↓   Enter     Choose a note and read it
/   @           Search text or open by name
a               Ask about this note or marked notes
Q               Resume chat
e   c           Edit or create a note
C   h           Compare versions or open history
:   Ctrl P      Search commands
Esc             Back or clear selection

MY WORK
F2              Open or close My work
T               See or add tasks for this document
n / e / d       Add, edit or record completion
Tab             Switch filters or move to the next field
l / h           Compare evidence or see task history
v / p           View the document or receipt on record
Ctrl S / Esc    Save a form or go back

F4 in chat      Find a passage in this scope
F5 in chat      Keep a cited answer as an article
F8 / F9 in chat Save message / draft as note

CATCH UP IN CHAT
F3              See changes · F3 again returns
↑ ↓   Enter     Choose and inspect a change
Tab             Edit question · Shift Tab browses
← →             Switch day or move between changes
F4 / F5 / F6    Find, refresh or undo a review
F11             Mark the New list reviewed
F7 / F8 / F9    Find, jump between groups or browse saves
F10             Quote changed lines in the draft

NAVIGATE
:   Ctrl P      Search commands
f or Ctrl F     Find here in a note · [ and ] move between hits
/ in a source   Find here · [ and ] move between hits
N in a source   Open the newest revision · Esc returns
@               Open a note by name
* / P           Pin this note or choose pins for Library questions
b               Hide or show the sidebar
t               Switch light / dark theme
Drag            Copy visible text on macOS
Right click     Paste in a field on macOS
y               Copy whole note or answer on macOS
M               Toggle mouse for native selection
m               Toggle Markdown preview
1  2  3         Note, sources, revision history
l               Links and backlinks · Esc returns
L               Used by · articles and tasks relying on this source
K               Review updates · start with changed sources
h               Browse history · [ older · ] newer
C               Compare versions · Q quotes the change in chat
↑ ↓   j k       Browse notes
Enter   Tab     Switch focus between list and document
PgUp   PgDn     Scroll text from either pane
Home   End      Jump to first or last
/               Search all notes · blank lists everything
[ ]             Previous or next match in note
, .             Previous or next match in history
Esc             Back · leave search · clear marks
R               Reload from disk

WRITE
i               Import a file or scan a folder
I               Inbox location and latest results
v               View PDF or next inspected page on macOS
p               Open a PDF page by number on macOS
c               New note or resume a draft · Tab switches fields
Ctrl S          Save capture
Ctrl D twice    Discard draft
n               Create in $EDITOR
e               Edit in BRN · Ctrl S saves
E               Edit in $EDITOR
s               Compare sources · f toggles full text
r               Review changed sources and edit
U / o           Update article / choose its sources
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
F1 or A         Setup · check clients, model and effort
Ctrl O          Pick evidence while composing
Ctrl N          New line in agent prompt
Ctrl A / E      Line start / end
Ctrl U / K      Erase to line start / end
Ctrl W          Delete previous word
Tab / Shift Tab Move between chat controls · Enter selects
F1              Choose agent in a library prompt
g               Show the latest question and answer
l               Browse notes opened for this answer
x               Stop the active agent
E               Edit a failed or stopped request

?               Toggle this guide
q               Quit";

pub(super) fn document(frame: &mut Frame, app: &mut App, area: Rect) {
    let ask = app.prompt == Some(Prompt::Ask) || app.prompt.is_some_and(Prompt::panel);
    let text = navigation(frame, app, area, ask);
    app.page_size = text.height.saturating_sub(1).max(1);
    let mut lines: Text = Text::default();
    let mut warning_rows = 0;
    let mut content = None;
    let mut measured = None;
    let mut subtitle = String::new();
    let mut saved = None;
    let name = if let Some(mode) = app.prompt.filter(|p| p.panel()) {
        let title = agent_panel(app, mode, &mut lines);
        #[cfg(target_os = "macos")]
        if let Some((_, review)) = &mut app.confirmation {
            measured = Some(review);
        }
        title
    } else if ask {
        subtitle = format!("{} selected  ·  PgUp/Dn scroll", app.selection().count());
        evidence_list(app, &mut lines)
    } else if let Some(visit) = app.trail.last() {
        let link = &visit.link;
        use crate::notes::Relation;
        let direction = match link.relation {
            Relation::Reply => "Reply",
            Relation::InReplyTo => "In reply to",
            Relation::Dependent => "Used by",
            Relation::Updated => "Updated",
            Relation::Quoted => "Quoted",
            Relation::Source => "Source",
            Relation::Backlink => "Backlink",
            Relation::Link if matches!(visit.from, Page::Answer | Page::Chat) => "Opened",
            Relation::Link => "Link",
        };
        // An edit starts a new version. The linked revision stays immutable.
        subtitle = format!("v{} of {} · Read only", link.revision, link.current);
        content = Some((&visit.note.text, &link.key, &mut app.find));
        format!("{direction}  /  {}", label(&link.key))
    } else if matches!(app.page, Page::Inbox | Page::Help) {
        guidance(app, &mut lines)
    } else if app.page == Page::Answer {
        if let Some(response) = &mut app.response {
            subtitle = if response.outcome == Outcome::Ready {
                format!("{} opened", app.opened.len())
            } else {
                "No answer saved".into()
            };
            if response.panel.is_none() {
                response.panel = Some(response_lines(response, &app.answer, app.markdown).into());
            }
        } else {
            subtitle = running(app, &mut lines, text);
        }
        measured = app.response.as_mut().and_then(|r| r.panel.as_mut());
        "Agent response".into()
    } else if let Some(note) = &app.note {
        let key = app.key().unwrap();
        let key = if key.starts_with("Work-") && note.work_status.is_some() {
            app.work
                .items
                .iter()
                .find(|r| r.key == key && r.revision == note.revision)
                .map_or_else(|| label(key), |r| label(&r.work.step))
        } else {
            label(key)
        };
        subtitle = note_status(note);
        if app.page == Page::Note && app.query.as_ref().is_some_and(|q| q.dated()) {
            saved = note.saved_local.as_ref();
        }
        if app.page == Page::Sources {
            measured = Some(&mut app.sources);
            let caption = if app.full_sources {
                "Sources"
            } else {
                "Changes"
            };
            format!("{caption}  /  {key}")
        } else if app.page == Page::History {
            let history = app.history.as_mut().unwrap();
            let old = &history.note;
            subtitle = format!("v{} of {} · Read only", old.revision, note.revision);
            lines.push_line(saved_at(old));
            if old.change.is_some() {
                writing_details(old, &mut lines, false);
                lines.push_line("");
            }
            content = Some((&old.text, &app.keys[app.index], &mut history.find));
            format!("History  /  {key}")
        } else {
            warning_rows = note_prefix(note, &mut lines, text.width);
            content = Some((&note.text, &app.keys[app.index], &mut app.find));
            key
        }
    } else if app.query.is_some() {
        lines.push_line("/  Try another search");
        lines.push_line("Esc  Return home");
        "No matches".into()
    } else {
        lines.push_line("Capture your first note".fg(SKY).bold());
        lines.push_line("");
        lines.push_line("c  New note · Write your own text and save with Ctrl+S.");
        lines.push_line("Q  Return to Ask or resume your draft.");
        lines.push_line("");
        lines.push_line("Press i to import a PDF or email, or I to see your automatic Inbox.");
        lines.push_line("");
        lines.push_line("Press : to explore commands.".fg(MUTED));
        "Welcome to BRN 2".into()
    };
    let (page, max) = if let Some((raw, key, find)) = content {
        let page = find.page(lines, raw, app.markdown, text, &mut app.scroll);
        if !find.terms.is_empty() {
            let info = if find.hits > 0 {
                format!("Match {}/{}", find.hit + 1, find.hits)
            } else if find.terms.iter().any(|q| search::fold(key).contains(q)) {
                "Name match".into()
            } else {
                "No match".into()
            };
            subtitle = format!("{info}  ·  {subtitle}");
        }
        page
    } else if let Some(panel) = measured {
        panel.page(text, &mut app.scroll)
    } else {
        reading::viewport(lines, text, &mut app.scroll)
    };
    if let Some(local) = saved {
        subtitle = if usize::from(area.width) >= local.len() + subtitle.len() + 10 {
            format!("{local}  {subtitle}")
        } else {
            local.clone()
        };
    }
    let block = frame_block(app, area, &name, &subtitle, ask, max);
    frame.render_widget(block, area);
    app.targets.push((text, Target::Reader));
    if warning_rows > app.scroll {
        let height = usize::from(text.height);
        let visible = warning_rows - app.scroll;
        frame.render_widget(
            Block::default().bg(WARM),
            Rect::new(text.x, text.y, text.width, visible.min(height) as u16),
        );
        if visible <= height && text.width >= 21 {
            let y = text.y + visible as u16 - 1;
            app.targets
                .push((Rect::new(text.x + 2, y, 9, 1), Target::Key(Char('s'))));
            let (action, width) = if app.changed() { ('r', 8) } else { ('e', 6) };
            app.targets.push((
                Rect::new(text.x + 13, y, width, 1),
                Target::Key(Char(action)),
            ));
        }
    }
    frame.render_widget(page, text);
    if app.prompt.is_none() {
        let hits = if app.page == Page::Answer && app.response.is_some() {
            citations(
                frame,
                text,
                None,
                app.markdown,
                None,
                app.opened.iter().map(|(k, r)| (k.as_str(), *r)),
            )
        } else if let Some(note) = app.reader_note() {
            citations(frame, text, None, false, None, note.citations())
        } else {
            vec![]
        };
        app.targets.extend(hits);
    }
    scrollbar(frame, area, app.scroll, max);
}

fn scrollbar(frame: &mut Frame, area: Rect, scroll: usize, max: usize) {
    if max > 0 {
        let mut state = ScrollbarState::new(max + 1).position(scroll);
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

fn navigation(frame: &mut Frame, app: &mut App, area: Rect, ask: bool) -> Rect {
    let mut inner = inset(area, 2, 1);
    if area.height < 9
        || ask
        || app.note.is_none()
        || !matches!(app.page, Page::Note | Page::History | Page::Sources)
    {
        return inner;
    }
    let pinned = app.is_pinned();
    let two_rows = inner.width < 72 && area.height >= 11;
    let mut x = inner.x;
    for (page, key, title) in [
        (
            Page::Note,
            '1',
            if app.note.as_ref().is_some_and(|n| n.is_article) {
                "1 Article"
            } else {
                "1 Note"
            },
        ),
        (Page::Sources, '2', "2 Sources"),
        (Page::History, '3', "3 History"),
    ] {
        controls::button(
            frame,
            &mut app.targets,
            inner,
            &mut x,
            title,
            Target::Key(Char(key)),
            if app.page == page { FOCUS } else { MUTED },
        );
    }
    if app.page != Page::Sources {
        let actions = if two_rows { row(inner, 1) } else { inner };
        let mut show = button_row(
            frame,
            &mut app.targets,
            actions,
            if two_rows { inner.x } else { x },
        );
        show("l Links", Target::Key(Char('l')), SKY);
        if app.page == Page::Note {
            show(
                if pinned { "* Unpin" } else { "* Pin" },
                Target::Key(Char('*')),
                GOLD,
            );
        }
        show("T Tasks", Target::Key(Char('T')), SKY);
        if app.page == Page::Note {
            show("f Find here", Target::Key(Char('f')), SKY);
        }
    }
    let pad = if area.height >= 13 || two_rows { 2 } else { 1 };
    inner.y += pad;
    inner.height -= pad;
    inner
}

fn evidence_list(app: &App, lines: &mut Text<'static>) -> String {
    lines.push_line(format!("{}  ·  {} effort", app.agent.model, app.agent.effort).fg(LILAC));
    lines.push_line("Evidence    ^O  Change selection".fg(SKY).bold());
    if app.inbox_changed {
        lines.push_line("Library updated · Esc to pause, R to reload".fg(GOLD));
    }
    for (key, revision) in app.selection() {
        lines.push_line(format!("  ◆  {}  ·  v{revision}", label(key)).fg(INK));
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
        lines.push_line("The agent can read these notes but cannot edit them.".fg(MUTED));
        format!("Ask {}", app.agent.name)
    }
}

fn guidance(app: &App, lines: &mut Text<'static>) -> String {
    if app.page == Page::Inbox {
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
    } else {
        for line in HELP.lines() {
            if let Some((at, _)) = line.char_indices().nth(16) {
                lines.push_line(Line::from(vec![line[..at].fg(SKY), line[at..].fg(INK)]));
            } else {
                lines.push_line(line.fg(LILAC).bold());
            }
        }
        "Keyboard guide".into()
    }
}

fn running(app: &App, lines: &mut Text<'static>, area: Rect) -> String {
    lines.push_line(format!("{}  ·  {} effort", app.agent.model, app.agent.effort).fg(LILAC));
    lines.push_line("");
    lines.extend(Text::raw(body(&app.answer)));
    use std::sync::atomic::Ordering;
    let opened = app.progress.opened.load(Ordering::Relaxed);
    let pages = app.progress.pages.load(Ordering::Relaxed);
    let subtitle = format!("Notes opened  {opened}  ·  PDF pages  {pages}");
    let answer = app.submitted.as_ref().is_some_and(|q| q.article.is_none());
    chat::live(
        lines,
        &app.progress,
        app.started.elapsed(),
        area,
        app.markdown,
        answer,
    );
    subtitle
}

fn note_status(note: &crate::notes::Note) -> String {
    let kind = if note.is_article {
        "Article"
    } else if note.work_status.is_some() {
        "Task"
    } else if note.pdf.is_some() {
        "PDF"
    } else if note.is_email() {
        "Email"
    } else {
        "Note"
    };
    let mut subtitle = format!("{kind} · v{}", note.revision);
    if !note.later_replies.is_empty() {
        subtitle = format!("{} · {subtitle}", reply_count(note.later_replies.len()));
    }
    if let Some(doc) = note.pdf {
        subtitle.push_str(&format!("  ·  {} pages", doc.pages));
    }
    if !note.inputs.is_empty() {
        subtitle.push_str(&format!(
            "  ·  {} source{}",
            note.inputs.len(),
            if note.inputs.len() == 1 { "" } else { "s" }
        ));
    }
    if note.is_article {
        subtitle.push_str(" · Tracks changes to cited sources");
    }
    subtitle
}

fn note_prefix(note: &crate::notes::Note, lines: &mut Text<'static>, width: u16) -> usize {
    let mut warning_rows = 0;
    if !note.citation_issues.is_empty() {
        lines.push_line("▌ Check citations".fg(GOLD).bg(WARM).bold());
    }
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
        let (sources, key, action) = if note.stale() {
            ("Compare  ", "r ", "Review")
        } else {
            ("Sources  ", "e ", "Edit")
        };
        lines.push_line(
            Line::from(vec![
                "▌ ".fg(GOLD),
                "s ".fg(GOLD).bold(),
                sources.fg(INK),
                key.fg(GOLD).bold(),
                action.fg(INK),
            ])
            .bg(WARM),
        );
        warning_rows = Paragraph::new(lines.clone())
            .wrap(Wrap { trim: false })
            .line_count(width);
        lines.push_line("");
    }
    if let Some(file) = &note.file {
        lines.push_line(label(file).fg(MUTED));
        lines.push_line("");
    }
    warning_rows
}

fn frame_block(
    app: &mut App,
    area: Rect,
    name: &str,
    subtitle: &str,
    ask: bool,
    max: usize,
) -> Block<'static> {
    let accent = if ask || app.page == Page::Answer {
        LILAC
    } else if app.reading || !app.sidebar {
        SKY
    } else {
        EDGE
    };
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(accent)
        .title(format!(" {name} ").fg(if ask { LILAC } else { INK }).bold());
    if cfg!(target_os = "macos")
        && area.height >= 9
        && app.page != Page::Answer
        && app.prompt.is_none()
        && app.copy_body().is_some()
        && Span::raw(name).width() + 13 <= usize::from(area.width)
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
    block
}

// A finished turn changes only when the owner resolves a proposal or
// toggles Markdown. Keep its diff and wrapped lines for keyboard and wheel.
fn response_lines(
    response: &super::super::Response,
    request: &str,
    preview: bool,
) -> Text<'static> {
    let mut lines = Text::default();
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
            lines.extend(markdown(&body(&response.body), preview));
        }
        lines.push_line("");
        lines.push_line("Request & evidence".fg(LILAC).bold());
        lines.extend(Text::raw(body(request)).fg(MUTED));
    } else {
        lines.extend(Text::raw(body(request)));
    }
    lines
}

// Hit-test complete tokens in the visible rows only. The caller supplies
// real opened revisions or saved inputs. Prose cannot add a target.
pub(super) fn citations<'a>(
    frame: &mut Frame,
    area: Rect,
    turn: Option<usize>,
    preview: bool,
    updates: Option<&crate::tui::chat::Updates>,
    sources: impl Iterator<Item = (&'a str, i64)>,
) -> Targets {
    let mut result = vec![];
    let tokens: Vec<_> = sources
        .map(|(key, revision)| {
            (
                format!("[[{key}@{revision}]]"),
                revision,
                updates
                    .and_then(|u| u.get(key))
                    .and_then(|(v, _)| (*v > revision).then_some(*v)),
            )
        })
        .collect();
    if tokens.is_empty() {
        return result;
    }
    let mut rows = Vec::new();
    for y in area.y..area.bottom() {
        let mut row = String::new();
        let mut x = area.x;
        while x < area.right() {
            let symbol = frame.buffer_mut()[(x, y)].symbol();
            row.push_str(symbol);
            x += Span::raw(symbol).width().max(1) as u16;
        }
        rows.push(row);
    }
    for (n, row) in rows.iter().enumerate() {
        for (start, _) in row.match_indices('[') {
            for (i, (token, revision, newer)) in tokens.iter().enumerate() {
                let Some(mut parts) = citation_rects(area, &rows, n, start, token) else {
                    continue;
                };
                let before = if n > 0 && row[..start].trim().is_empty() {
                    &rows[n - 1]
                } else {
                    &row[..start]
                };
                let words = crate::tui::links::quote(before).map(Box::from);
                if preview {
                    source_label(frame, area, &mut parts, *revision, *newer);
                }
                let action = Target::Citation(turn, i, words);
                result.extend(parts.into_iter().map(|rect| (rect, action.clone())));
            }
        }
    }
    result
}

// Relabel only after matching the complete reference to a recorded read.
// The delimiters and revision are ASCII. Leave every cell of the name in
// place, including double-width glyphs and names spanning several rows.
fn source_label(
    frame: &mut Frame,
    area: Rect,
    parts: &mut [Rect],
    version: i64,
    newer: Option<i64>,
) {
    let mut suffix = format!(" v{version} ");
    if let Some(latest) = newer {
        // Use trailing space only. Never cover punctuation or another citation.
        let last = parts.last_mut().unwrap();
        let extra = format!("· newer v{latest}");
        let width = Span::raw(&extra).width() as u16;
        if area.right() - last.right() >= width
            && (last.right()..area.right()).all(|x| frame.buffer_mut()[(x, last.y)].symbol() == " ")
        {
            last.width += width;
            suffix.push_str(&extra);
        } else {
            suffix.pop();
            suffix.push('↑');
        }
    }
    let positions = parts
        .iter()
        .flat_map(|r| (r.x..r.right()).map(|x| (x, r.y)));
    let buffer = frame.buffer_mut();
    for pos in positions.clone() {
        let cell = &mut buffer[pos];
        if cell.bg != GOLD {
            cell.fg = if newer.is_some() { GOLD } else { SKY };
            cell.bg = BUTTON;
        }
        cell.modifier.insert(Modifier::BOLD);
        cell.modifier.remove(Modifier::UNDERLINED);
    }
    for (pos, c) in positions.clone().zip(['↗', ' ']) {
        buffer[pos].set_char(c);
    }
    for (pos, c) in positions.rev().zip(suffix.chars().rev()) {
        buffer[pos].set_char(c);
    }
}

fn citation_rects(
    area: Rect,
    rows: &[String],
    first: usize,
    mut start: usize,
    mut token: &str,
) -> Option<Vec<Rect>> {
    let mut parts = Vec::new();
    for (n, row) in rows.iter().enumerate().skip(first) {
        let part = &row[start..];
        let last = part.starts_with(token);
        let chunk = if last { token } else { part.trim_end() };
        if chunk.is_empty() {
            return None;
        }
        let rest = token.strip_prefix(chunk)?;
        let x = area.x + Span::raw(&row[..start]).width() as u16;
        parts.push(Rect::new(
            x,
            area.y + n as u16,
            Span::raw(chunk).width() as u16,
            1,
        ));
        if last {
            return Some(parts);
        }
        // A soft wrap can consume the space between two words.
        token = rest.strip_prefix(' ').unwrap_or(rest);
        start = 0;
    }
    None
}

// Single newlines wrap prose. Keep structured rows, hard breaks and
// fenced code separate. Search and editing still use the original lines.
fn prose(line: &str) -> bool {
    !line.is_empty()
        && !line.starts_with([' ', '#', '>', '|', '-', '+', '~'])
        && !line.starts_with("* ")
        && !line.starts_with("```")
        && !line.contains('|')
        && !matches!(
            line.trim_start_matches(|c: char| c.is_ascii_digit())
                .as_bytes(),
            [b'.' | b')', b' ', ..]
        )
}

pub(super) fn markdown(text: &str, preview: bool) -> Text<'static> {
    if !preview {
        return Text::raw(text.to_owned());
    }
    let mut out = Text::default();
    let mut code = false;
    let mut continuation = false;
    let structured = text
        .lines()
        .any(|line| line.starts_with("# ") || line.starts_with("## "));
    for line in text.lines() {
        let plain = !code && prose(line);
        let join = continuation && plain;
        continuation = plain
            && !line.ends_with(' ')
            && !line.ends_with('\\')
            && line.contains(' ')
            && (structured || line.len() >= 48)
            && !line.ends_with(':');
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
            // Scan once to the next marker. Searching the entire tail for
            // each style became quadratic on a long line of citations.
            while let Some((at, close)) = rest.match_indices(['*', '`', '[']).find_map(|(i, _)| {
                let close = match &rest.as_bytes()[i..] {
                    [b'*', b'*', ..] => "**",
                    [b'`', ..] => "`",
                    [b'[', b'[', ..] => "]]",
                    _ => return None,
                };
                Some((i, close))
            }) {
                let tail = &rest[at + close.len()..];
                let Some(end) = tail.find(close) else {
                    break;
                };
                if at > 0 {
                    row.push_span(rest[..at].to_owned());
                }
                row.push_span(match close {
                    "**" => tail[..end].to_owned().bold().fg(INK),
                    "`" => tail[..end].to_owned().fg(MINT).bg(RAIL),
                    _ => format!("[[{}]]", &tail[..end]).fg(LILAC).underlined(),
                });
                rest = &tail[end + close.len()..];
            }
            row.push_span(rest.to_owned());
            if join && let Some(previous) = out.lines.last_mut() {
                previous.push_span(" ");
                previous.spans.extend(row.spans);
            } else {
                out.push_line(row);
            }
        }
    }
    out
}
