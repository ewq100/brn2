use super::{App, Page, Prompt};
use ratatui::{
    Frame,
    layout::{Constraint::*, Layout, Margin, Rect},
    style::{Color, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Paragraph, Wrap},
};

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
Esc             Back · leave search · clear marks
R               Reload from disk

WRITE
n               Create a note
e               Edit in $EDITOR
s               Compare original and current sources
r               Review changed sources and edit
u               Undo last revision in this session

ASK  ·  macOS
Space           Mark or unmark a note for the agent
a               Ask about marked notes or the active one
w               Write a cited article from those notes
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
            Paragraph::new("BRN 2  ·  Enlarge to 42 × 10 or press q")
                .wrap(Wrap { trim: true })
                .fg(MINT),
            area,
        );
        return;
    }
    let lines = Line::from(label(&app.notice))
        .width()
        .div_ceil((area.width - 4).into())
        .clamp(1, 4) as u16;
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
        subtitle = format!("{} selected  ·  ↑↓ scope", app.scope().len());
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
            if let Some(file) = &note.file {
                lines.push_line(label(file).fg(MUTED));
            }
            if note.inputs.is_empty() && note.file.is_none() {
                lines.push_line("No linked sources.".fg(MUTED));
            }
            for input in &note.inputs {
                for (caption, rev, color) in
                    [("Used", input.used, GOLD), ("Current", input.current, MINT)]
                {
                    if input.used == input.current && caption == "Used" {
                        continue;
                    }
                    lines.push_line(
                        format!("{caption}   {}  ·  v{rev}", label(&input.key))
                            .fg(color)
                            .bold(),
                    );
                    match app.db.read(&input.key, Some(rev)) {
                        Ok(n) => lines.extend(Text::raw(body(&n.text))),
                        Err(e) => lines.push_line(crate::storage(e).2.fg(GOLD)),
                    }
                    lines.push_line("");
                }
            }
            format!("Sources  /  {key}")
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
            for line in body(&note.text).lines() {
                let content = line.to_owned();
                lines.push_line(if line.starts_with("# ") || line.starts_with("## ") {
                    content.fg(MINT).bold()
                } else {
                    content.fg(INK)
                });
            }
            key
        }
    } else if app.query.is_some() {
        lines.push_line("/  Try another search");
        lines.push_line("Esc  Return home");
        "No matches".into()
    } else {
        lines.push_line("Press n to write your first note.");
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

fn controls(frame: &mut Frame, app: &App, bar: Rect, footer: Rect) {
    frame.render_widget(Block::default().bg(RAIL), footer);
    let help = if let Some(mode) = app.prompt {
        let (prefix, keys) = match mode {
            Prompt::Article => ("Article key", "Enter  Continue   Esc  Cancel"),
            Prompt::Ask if app.article_key.is_some() => {
                ("Write", "Enter  Send and save   Tab  Agent   Esc  Cancel")
            }
            Prompt::Ask => ("Ask", "Enter  Send   Tab  Agent   Esc  Cancel"),
            Prompt::Search => ("Find", "Enter  Search   Empty  All   Esc  Cancel"),
            Prompt::Create => ("New note", "Enter  Open editor   Esc  Cancel"),
        };
        let prefix = format!("  {prefix}  › ");
        let width = prefix.chars().count() as u16;
        frame.render_widget(Line::from(prefix.fg(MINT).bold()), bar);
        let input = Line::from(label(&app.input));
        let offset = input
            .width()
            .saturating_sub((bar.width - width - 1) as usize);
        let column = width + (input.width() - offset) as u16;
        frame.render_widget(
            Paragraph::new(input).scroll((0, offset as u16)),
            Rect::new(bar.x + width, bar.y, bar.width - width, 1),
        );
        frame.set_cursor_position((bar.x + column, bar.y));
        keys
    } else {
        let notice = if !app.notice.is_empty() {
            label(&app.notice).fg(GOLD)
        } else if app.query.is_some() {
            "Esc  Clear search".fg(MUTED)
        } else if app.reading {
            "↑↓  Scroll    Esc  Back to notes".fg(MUTED)
        } else if app.marked.is_empty() {
            "Space  Mark for agent    w  Write article".fg(MUTED)
        } else {
            "a  Ask    w  Write article    Esc  Clear marks".fg(MUTED)
        };
        frame.render_widget(
            Paragraph::new(Line::from(notice)).wrap(Wrap { trim: false }),
            inset(bar, 2, 0),
        );
        if footer.width < 75 {
            "↑↓  Move   /  Find   ?  Help   q  Quit"
        } else {
            "↑↓  Move   /  Find   n  New   e  Edit   s  Sources   a  Ask   ?  Help   q  Quit"
        }
    };
    let mut spans = Vec::new();
    for pair in help.split("   ") {
        if let Some((key, action)) = pair.split_once("  ") {
            spans.extend([
                key.fg(MINT).bold(),
                Span::raw(" "),
                action.fg(INK),
                Span::raw("   "),
            ]);
        }
    }
    frame.render_widget(Line::from(spans), inset(footer, 2, 0));
}
