use super::{App, Page, Prompt, search};
use ratatui::{
    Frame,
    layout::{Constraint::*, Layout, Margin, Rect},
    style::{Color, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Paragraph, Wrap},
};
use similar::{ChangeTag, DiffTag, TextDiff};

const PAPER: Color = Color::Indexed(234);
const RAIL: Color = Color::Indexed(235);
const FOCUS: Color = Color::Indexed(23);
const INK: Color = Color::Indexed(255);
const MUTED: Color = Color::Indexed(146);
const MINT: Color = Color::Indexed(122);
const GOLD: Color = Color::Indexed(222);

const HELP: &str = "NAVIGATE
↑ ↓   j k       Browse notes
Enter   Tab     Switch focus between list and document
PgUp   PgDn     Scroll text from either pane
Home   End      Jump to first or last
/               Search all notes · blank lists everything
[ ]             Previous or next match in note
Esc             Back · leave search · clear marks
R               Reload from disk

WRITE
c               Capture a note or resume a draft
Ctrl S          Save capture
Ctrl D twice    Discard draft
n               Create in $EDITOR
e               Edit in $EDITOR
s               Compare sources · f toggles full text
r               Review changed sources and edit
u               Undo last revision in this session

ASK  ·  macOS
Space           Mark or unmark a note for the agent
a               Ask about marked notes or the active one
w               Write a cited article from those notes
Ctrl N          New line in agent prompt
Tab             Switch agent while composing
g               Show the latest question and answer
x               Stop the active agent

?               Toggle this guide
q               Quit";

fn label(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

fn body(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect::<String>()
        .replace('\t', "    ")
}

fn inset(area: Rect, horizontal: u16, vertical: u16) -> Rect {
    area.inner(Margin::new(horizontal, vertical))
}

pub(super) fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    frame.render_widget(Block::default().bg(PAPER).fg(INK), area);
    if area.width < 42 || area.height < 10 {
        frame.render_widget(
            Paragraph::new(if app.unsaved_capture() {
                "Unsaved capture · Enlarge to 42 × 10"
            } else {
                "BRN 2  ·  Enlarge to 42 × 10 or Ctrl C to quit"
            })
            .wrap(Wrap { trim: true })
            .fg(MINT),
            area,
        );
        return;
    }
    let lines = if app.prompt.is_some() {
        let (rows, _, _) = app.input.rows((area.width - 4).into());
        let min = if matches!(app.prompt, Some(Prompt::Ask | Prompt::Capture)) {
            3
        } else {
            1
        };
        1 + rows.len().clamp(min, 6) as u16
    } else {
        Line::from(label(&app.notice))
            .width()
            .div_ceil((area.width - 4).into())
            .clamp(1, 4) as u16
    }
    .min(area.height - 8);
    let [header, center, prompt, footer] =
        Layout::vertical([Length(1), Min(6), Length(lines), Length(1)]).areas(area);
    let name = label(&app.dir.file_name().unwrap_or_default().to_string_lossy());
    let state = match (app.pending.is_some(), app.marked.len()) {
        (true, _) => "●  Asking  x Stop ".to_owned(),
        (_, 0) => "●  Local  ".to_owned(),
        (_, n) => format!("{n} marked  "),
    };
    frame.render_widget(Block::default().bg(RAIL), header);
    let [title, status] = Layout::horizontal([Min(1), Length(18)]).areas(header);
    frame.render_widget(
        Line::from(vec![
            "  BRN 2  ".fg(PAPER).bg(MINT).bold(),
            "   /   ".fg(MUTED),
            name.fg(INK),
            if app.draft.text.is_empty() {
                Span::raw("")
            } else {
                "   ·   c Resume capture".fg(GOLD)
            },
        ]),
        title,
    );
    frame.render_widget(Line::from(state.fg(MINT)).right_aligned(), status);
    if area.width < 65 && (app.reading || app.prompt == Some(Prompt::Ask)) {
        document(frame, app, center);
    } else {
        let [list, doc] =
            Layout::horizontal([Length((area.width / 3).clamp(17, 34)), Min(1)]).areas(center);
        sidebar(frame, app, list);
        document(frame, app, doc);
    }
    controls(frame, app, prompt, footer);
}

fn sidebar(frame: &mut Frame, app: &App, area: Rect) {
    frame.render_widget(Block::default().bg(RAIL), area);
    let area = inset(area, 0, 1);
    let mut rows: Vec<Line> = vec![];
    if let Some(q) = &app.query {
        let caption = if q.is_empty() {
            "ALL".into()
        } else {
            format!("“{}”", label(q))
        };
        rows.push(
            format!("  {caption}  {}", app.keys.len())
                .fg(MINT)
                .bold()
                .into(),
        );
    } else {
        rows.push(
            format!("  ATTENTION  {}", app.attention)
                .fg(if app.attention > 0 { GOLD } else { MUTED })
                .bold()
                .into(),
        );
        if app.attention == 0 {
            rows.push("  All clear".fg(MUTED).into());
        }
    }
    if app.keys.is_empty() {
        rows.push("  No notes".fg(MUTED).into());
    }
    let mut selected = 0;
    for (i, key) in app.keys.iter().enumerate() {
        if i == app.attention && app.query.is_none() {
            rows.push(Line::default());
            rows.push("  RECENT".fg(MUTED).bold().into());
        }
        let current = i == app.index;
        let glyph = if app.marked.contains(key) {
            " ◆ "
        } else if current {
            " › "
        } else {
            "   "
        };
        let mut line = Line::from(vec![glyph.fg(MINT), label(key).fg(INK)]);
        if current {
            selected = rows.len();
            line = line.bg(FOCUS).bold();
        }
        rows.push(line);
    }
    let offset = selected.saturating_sub(area.height as usize - 1);
    for (i, line) in rows
        .into_iter()
        .skip(offset)
        .take(area.height.into())
        .enumerate()
    {
        let row = Rect::new(area.x, area.y + i as u16, area.width, 1);
        if !app.keys.is_empty() && i + offset == selected {
            frame.render_widget(Block::default().bg(FOCUS), row);
        }
        frame.render_widget(line, row);
    }
}

fn document(frame: &mut Frame, app: &mut App, area: Rect) {
    let [title, meta, _, text] =
        Layout::vertical([Length(1), Length(1), Length(1), Min(1)]).areas(inset(area, 2, 1));
    let mut lines: Text = Text::default();
    let mut subtitle = String::new();
    let name = if app.prompt == Some(Prompt::Ask) {
        subtitle = format!("{} selected  ·  PgUp/Dn scope", app.scope().len());
        lines.push_line("Send instructions and allow access to".fg(GOLD).bold());
        for key in app.scope() {
            lines.push_line(format!("◆  {}", label(&key)).fg(INK));
        }
        lines.push_line("");
        if let Some(key) = &app.article_key {
            lines.push_line(
                "Includes the previous article if updating. Saves cited Markdown.".fg(GOLD),
            );
            format!("Write with {}  /  {}", app.agent, label(key))
        } else {
            lines.push_line("Read only. Uses the selected account.".fg(MUTED));
            format!("Ask {}", app.agent)
        }
    } else if app.page == Page::Help {
        lines = Text::raw(HELP);
        "Keyboard guide".into()
    } else if app.page == Page::Answer {
        lines = Text::raw(body(&app.answer));
        subtitle = "Esc back to notes".into();
        if app.pending.is_some() {
            lines.push_line("Waiting for agent…".fg(MINT));
        }
        "Agent response".into()
    } else if let Some(note) = &app.note {
        let key = label(app.key().unwrap());
        subtitle = format!("Revision {}", note.revision);
        if !note.inputs.is_empty() {
            subtitle.push_str(&format!(
                "   ·   {} source{}   s",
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
        } else {
            for i in &note.inputs {
                if i.used != i.current {
                    lines.push_line(
                        format!(
                            "↑  {} changed   v{} → v{}",
                            label(&i.key),
                            i.used,
                            i.current
                        )
                        .fg(GOLD)
                        .bold(),
                    );
                }
            }
            if !lines.lines.is_empty() {
                lines.push_line("s  Compare    r  Review".fg(MUTED));
                lines.push_line("");
            }
            if let Some(file) = &note.file {
                lines.push_line(label(file).fg(MUTED));
                lines.push_line("");
            }
            let query = app.query.as_deref().unwrap_or_default().to_lowercase();
            app.hits = 0;
            for line in body(&note.text).lines() {
                let mut row = Line::default();
                let mut pos = 0;
                for hit in search::ranges(line, &query) {
                    row.push_span(line[pos..hit.start].to_owned());
                    let active = app.hits == app.hit;
                    row.push_span(
                        line[hit.clone()]
                            .to_owned()
                            .bg(if active { GOLD } else { MINT })
                            .fg(PAPER)
                            .bold(),
                    );
                    if active && app.follow_hit {
                        let prefix = Paragraph::new(lines.clone()).wrap(Wrap { trim: false });
                        let here = Paragraph::new(row.clone()).wrap(Wrap { trim: false });
                        let end = prefix.line_count(text.width) + here.line_count(text.width);
                        app.scroll = end
                            .saturating_sub(usize::from(text.height).div_ceil(2))
                            .min(u16::MAX as usize) as u16;
                    }
                    app.hits += 1;
                    pos = hit.end;
                }
                row.push_span(line[pos..].to_owned());
                lines.push_line(if line.starts_with("# ") || line.starts_with("## ") {
                    row.fg(MINT).bold()
                } else {
                    row.fg(INK)
                });
            }
            if app.hits > 0 {
                subtitle = format!("Match {}/{}   ·   {subtitle}", app.hit + 1, app.hits);
            } else if !query.is_empty() && key.to_lowercase().contains(&query) {
                subtitle = format!("Name match   ·   {subtitle}");
            }
            key
        }
    } else if app.query.is_some() {
        lines.push_line("/  Try another search");
        lines.push_line("Esc  Return home");
        "No matches".into()
    } else {
        lines.push_line("Press c to capture your first note.");
        lines.push_line("");
        lines.push_line("Call it brief to keep your current plans close at hand.".fg(MUTED));
        "Welcome to BRN 2".into()
    };
    frame.render_widget(
        Line::from(name)
            .fg(if app.reading { MINT } else { INK })
            .bold(),
        title,
    );
    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    let max = paragraph
        .line_count(text.width)
        .saturating_sub(text.height.into())
        .min(u16::MAX as usize) as u16;
    app.scroll = app.scroll.min(max);
    if max > 0 {
        subtitle.push_str(&format!(
            "    ↓ {}/{}",
            app.scroll.saturating_add(1),
            max.saturating_add(1)
        ));
    }
    frame.render_widget(Line::from(subtitle).fg(MUTED), meta);
    frame.render_widget(paragraph.scroll((app.scroll, 0)), text);
}

pub(super) fn sources(app: &mut App) -> Text<'static> {
    let mut lines = Text::default();
    let Some(note) = &app.note else {
        return lines;
    };
    if let Some(file) = &note.file {
        lines.push_line(label(file).fg(MUTED));
    }
    if note.inputs.is_empty() && note.file.is_none() {
        lines.push_line("No linked sources.".fg(MUTED));
    }
    for input in &note.inputs {
        let key = label(&input.key);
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
                let diff = TextDiff::configure()
                    .timeout(std::time::Duration::from_millis(100))
                    .diff_lines(&old, &new);
                for group in diff.grouped_ops(1) {
                    let Some(first) = group.iter().find(|op| op.tag() != DiffTag::Equal) else {
                        continue;
                    };
                    let at = if first.tag() == DiffTag::Delete {
                        format!("  Previous line {}", first.old_range().start + 1)
                    } else {
                        format!("  Line {}", first.new_range().start + 1)
                    };
                    lines.push_line(at.fg(MUTED));
                    for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
                        let (prefix, color) = match change.tag() {
                            ChangeTag::Delete => ("−", GOLD),
                            ChangeTag::Insert => ("+", MINT),
                            ChangeTag::Equal => (" ", MUTED),
                        };
                        lines.push_line(
                            format!("{prefix} {}", change.value().trim_end_matches('\n')).fg(color),
                        );
                    }
                }
            }
            (Err(e), _) | (_, Err(e)) => lines.push_line(crate::storage(e).2.fg(GOLD)),
        }
        lines.push_line("");
    }
    lines
}

fn controls(frame: &mut Frame, app: &App, bar: Rect, footer: Rect) {
    frame.render_widget(Block::default().bg(RAIL), footer);
    let help = if let Some(mode) = app.prompt {
        let (prefix, keys) = match mode {
            Prompt::Article => ("Article key", "Enter  Continue   Esc  Cancel"),
            Prompt::Ask if app.article_key.is_some() => (
                "Write article",
                "Enter  Send & save   Tab  Agent   Esc  Pause   ^N  New line   ^D  Discard",
            ),
            Prompt::Ask => (
                "Ask",
                "Enter  Send   Tab  Agent   Esc  Pause   ^N  New line   ^D  Discard",
            ),
            Prompt::Search => (
                "Find · empty lists all notes",
                "Enter  Search   Esc  Cancel",
            ),
            Prompt::Create => ("New note", "Enter  Open editor   Esc  Cancel"),
            Prompt::Capture => (
                "Capture · line 1 names the note",
                "^S  Save   Esc  Pause   ^D  Discard   Enter  New line",
            ),
        };
        frame.render_widget(Block::default().bg(RAIL), bar);
        let bar = inset(bar, 2, 0);
        let [title, editor] = Layout::vertical([Length(1), Min(1)]).areas(bar);
        let caption = if app.notice.is_empty() {
            prefix.fg(MINT)
        } else {
            label(&app.notice).fg(GOLD)
        };
        frame.render_widget(Line::from(caption.bold()), title);
        let (rows, row, col) = app.input.rows(editor.width.into());
        let top = (row + 1).saturating_sub(editor.height.into());
        for (i, line) in rows.iter().skip(top).take(editor.height.into()).enumerate() {
            let rect = Rect::new(editor.x, editor.y + i as u16, editor.width, 1);
            if i + top == row {
                frame.render_widget(Block::default().bg(FOCUS), rect);
            }
            frame.render_widget(Line::from(body(&app.input.text[line.clone()])), rect);
        }
        frame.set_cursor_position((editor.x + col, editor.y + (row - top) as u16));
        keys
    } else {
        let notice = if !app.notice.is_empty() {
            label(&app.notice).fg(GOLD)
        } else if app.page == Page::Sources && app.changed() {
            if app.full_sources {
                "f  Changes only    r  Review".fg(MINT)
            } else {
                "f  Full sources    r  Review".fg(MINT)
            }
        } else if app.page == Page::Note && app.query.is_some() && app.hits > 1 {
            "[ ]  Previous / next match".fg(MUTED)
        } else if app.reading {
            "PgUp  PgDn  Scroll by page".fg(MUTED)
        } else if app.query.is_some() && app.keys.is_empty() {
            "/  Search again".fg(MUTED)
        } else if app.query.is_some() {
            "Enter  Read    Space  Mark".fg(MUTED)
        } else if !app.draft.text.is_empty() {
            "c  Resume unsaved capture".fg(GOLD)
        } else if app.marked.is_empty() {
            "c  Capture    Space  Mark    w  Write".fg(MUTED)
        } else {
            "a  Ask    w  Write    Esc  Clear marks".fg(MUTED)
        };
        frame.render_widget(
            Paragraph::new(Line::from(notice)).wrap(Wrap { trim: false }),
            inset(bar, 2, 0),
        );
        if app.reading {
            "↑↓  Scroll   Esc  Back   ?  Help   q  Quit"
        } else if app.query.is_some() {
            "↑↓  Move   Esc  Clear search   /  Find   ?  Help   q  Quit"
        } else {
            "↑↓  Move   /  Find   ?  Help   q  Quit   Enter  Read   e  Edit   s  Sources   a  Ask   n  New"
        }
    };
    let footer = inset(footer, 2, 0);
    let mut line = Line::default();
    for pair in help.split("   ") {
        if let Some((key, action)) = pair.split_once("  ") {
            let gap = if line.width() == 0 { "" } else { "   " };
            if line.width() + gap.len() + Span::raw(key).width() + 1 + action.len()
                > footer.width.into()
            {
                break;
            }
            line.push_span(gap);
            line.push_span(key.fg(MINT).bold());
            line.push_span(" ");
            line.push_span(action.fg(INK));
        }
    }
    frame.render_widget(line, footer);
}
