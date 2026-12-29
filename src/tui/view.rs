use super::{App, Kind, Outcome, Page, Prompt, search};
use ratatui::{
    Frame,
    crossterm::{
        event::KeyCode::{self, *},
        style::Colored,
    },
    layout::{Constraint::*, Layout, Margin, Rect},
    style::{Color, Modifier, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, Paragraph, Wrap},
};
mod catchup;
mod chat;
mod controls;
mod evidence;
mod inspector;
pub(super) use inspector::Answer;
mod navigation;
mod picker;
mod reader;
mod reading;
pub(super) use reading::Find;
pub(super) type Panel = reading::Measured<'static>;
mod review;
mod setup;
mod work;
pub(super) use catchup::{change_detail, comparison};
pub(super) use chat::{Transcript, chat_width};
use controls::{Targets, button, button_row};
#[cfg(target_os = "macos")]
pub(super) use evidence::confirmation;
pub(super) use evidence::sources;

const HOME_WIDTH: u16 = 136;
const PAPER: Color = Color::Rgb(14, 26, 39);
const RAIL: Color = Color::Rgb(23, 42, 61);
const FOCUS: Color = Color::Rgb(26, 84, 98);
const BUTTON: Color = Color::Rgb(34, 60, 84);
const INK: Color = Color::Rgb(233, 241, 250);
const MUTED: Color = Color::Rgb(164, 187, 207);
const MINT: Color = Color::Rgb(127, 231, 207);
const GOLD: Color = Color::Rgb(248, 204, 124);
const SKY: Color = Color::Rgb(132, 215, 249);
const LILAC: Color = Color::Rgb(192, 186, 253);
const EDGE: Color = Color::Rgb(88, 125, 154);
const ROSE: Color = Color::Rgb(255, 150, 139);
const WARM: Color = Color::Rgb(65, 53, 38);

// Keep a single set of semantic colours for the document, overlays and cached diffs.
fn indexed(color: Color, light: bool) -> Color {
    let (dark, bright) = match color {
        PAPER => (233, 231),
        RAIL => (235, 254),
        FOCUS => (24, 159),
        BUTTON => (237, 253),
        INK => (255, 234),
        MUTED => (146, 60),
        MINT => (116, 23),
        GOLD => (222, 94),
        SKY => (117, 24),
        LILAC => (183, 90),
        EDGE => (67, 103),
        ROSE => (210, 124),
        WARM => (236, 230),
        _ => return color,
    };
    Color::Indexed(if light { bright } else { dark })
}

#[derive(Clone)]
pub(super) enum Target {
    Navigate(super::navigation::Destination),
    Chat(char),
    Catch(super::catchup::Action),
    Work(super::work::Action),
    WorkSource { entry: Option<usize>, proof: bool },
    Key(KeyCode),
    Starter(usize),
    Citation(Option<usize>, usize, Option<Box<str>>),
    SuggestionReview(usize),
    Keep(usize),
    CopyAnswer(usize),
    AnswerSources(usize),
    AnswerBody,
    ScrollAnswer(bool),
    ResumeQuestion,
    Words(usize),
    Remembered(usize),
    Control(char),
    Editor(usize, usize),
    Note(usize),
    Read(String),
    Choice(usize),
    Reader,
    Library,
}

fn label(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

// Keep the start of a sentence intact when only a single row is available.
fn excerpt(value: &str, width: u16) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    let value = label(value);
    if Span::raw(&value).width() <= usize::from(width) {
        return value;
    }
    let mut left = usize::from(width.saturating_sub(1));
    let head: String = value
        .graphemes(true)
        .take_while(|g| {
            let Some(n) = left.checked_sub(Span::raw(*g).width()) else {
                return false;
            };
            left = n;
            true
        })
        .collect();
    format!("{}…", head.trim_end())
}

// Attachment numbers often differ only at the end of a key.
fn key_label(key: &str, width: u16, reserved: usize) -> String {
    use unicode_segmentation::UnicodeSegmentation;

    let name = label(key);
    let width = usize::from(width).saturating_sub(reserved);
    if width == 0 {
        return String::new();
    }
    if Span::raw(&name).width() <= width {
        return name;
    }
    let mut head = 0;
    let mut tail = name.len();
    let mut used = 1; // ellipsis
    for g in name.graphemes(true) {
        let cells = Span::raw(g).width();
        if used + cells > width.div_ceil(2) {
            break;
        }
        used += cells;
        head += g.len();
    }
    for g in name[head..].graphemes(true).rev() {
        let cells = Span::raw(g).width();
        if used + cells > width {
            break;
        }
        used += cells;
        tail -= g.len();
    }
    format!("{}…{}", &name[..head], &name[tail..])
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

fn row(area: Rect, i: u16) -> Rect {
    Rect::new(area.x, area.y + i, area.width, 1)
}

pub(super) fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    app.targets.clear();
    frame.render_widget(Block::default().bg(PAPER).fg(INK), area);
    if area.width < 42 || area.height < 10 {
        frame.render_widget(
            Paragraph::new(if app.unsaved_capture() {
                "Unsaved capture · Enlarge to 42 × 10"
            } else {
                "BRN 2  ·  Enlarge to 42 × 10 or Ctrl C to quit"
            })
            .wrap(Wrap { trim: true })
            .fg(SKY),
            area,
        );
        return;
    }
    // A picker owns all input, including Enter and Esc. Only draw its controls.
    if app.picker.is_some() {
        picker::draw(frame, app, area);
    } else {
        draw_page(frame, app, area);
    }
    // Crossterm strips colour escapes under NO_COLOR. Preserve the active
    // destination, keyboard focus and list selection with inverse video.
    if Colored::ansi_color_disabled_memoized() {
        for cell in &mut frame.buffer_mut().content {
            if cell.bg == BUTTON {
                cell.modifier.insert(Modifier::UNDERLINED);
            }
            if matches!(cell.bg, MINT | SKY | GOLD | FOCUS | ROSE) {
                cell.modifier.insert(Modifier::REVERSED);
            }
        }
    } else if app.light || app.indexed {
        for cell in frame.buffer_mut().content.iter_mut() {
            cell.fg = indexed(cell.fg, app.light);
            cell.bg = indexed(cell.bg, app.light);
        }
    }
}

fn draw_page(frame: &mut Frame, app: &mut App, area: Rect) {
    let content = inspector::layout(frame, app, area);
    if matches!(app.prompt, Some(Prompt::Agent(_))) {
        setup::draw(frame, app, area);
    } else if app.comparison.is_some() {
        catchup::draw_comparison(frame, app, content);
    } else if let Some(Prompt::Write(mode)) = app.prompt {
        controls::writing(frame, app, area, mode);
    } else if app.in_work() {
        work::draw(frame, app, area);
    } else if app.review.is_some() {
        review::draw(frame, app, content);
    } else if app.page == Page::Chat {
        chat::draw(frame, app, area);
    } else if content != area {
        inspector::source(frame, app, content);
    } else {
        library(frame, app, area);
    }
}

fn library(frame: &mut Frame, app: &mut App, area: Rect) {
    let top = app.prompt.is_none() && app.work.depth.is_none();
    let area = if top {
        navigation::draft_strip(frame, app, area)
    } else {
        area
    };
    let compact = area.height < 17;
    let size = if app.prompt.is_some() {
        let min = if matches!(app.prompt, Some(Prompt::Ask)) && !compact {
            3
        } else {
            1
        };
        app.input.height(area.width, min, 6) + if compact { 1 } else { 2 }
    } else if compact {
        1 + u16::from(!app.notice.is_empty())
    } else {
        1 + Paragraph::new(label(&app.notice))
            .wrap(Wrap { trim: false })
            .line_count(area.width - 4)
            .clamp(1, 3) as u16
    };
    let status = !top
        || app.pending.is_some()
        || app.inbox_changed
        || app.response.is_some()
        || !app.draft.text.is_empty()
        || !app.marked.is_empty();
    let [header, center, bar, footer] = Layout::vertical([
        Length(u16::from(top) + u16::from(status)),
        Min(5),
        Length(size.min(area.height - 7 - u16::from(top && status))),
        Length(1),
    ])
    .areas(area);
    if top {
        navigation::draw(frame, app, row(header, 0));
    }
    if status && app.prompt != Some(Prompt::Ask) {
        status_line(frame, app, row(header, u16::from(top)), top);
    }
    let hide = app.prompt.is_some_and(Prompt::panel)
        || app.page == Page::Linked
        || !app.sidebar
        || (area.width < 65 && (app.reading || app.prompt == Some(Prompt::Ask)));
    let doc = if hide {
        center
    } else {
        let [list, doc] = Layout::horizontal([
            Length((area.width.saturating_mul(2) / 5).clamp(16, 34)),
            Min(1),
        ])
        .areas(center);
        sidebar(frame, app, list);
        doc
    };
    reader::document(frame, app, doc);
    controls::dock(frame, app, bar, footer);
    // The form clears the underlying document's mouse targets. Keep the
    // routes active so leaving a selection pauses the prompt just like Esc.
    if app.prompt == Some(Prompt::Ask) {
        navigation::draw(frame, app, row(header, 0));
    }
}

// Hover and text selection are drawn after palette conversion.
pub(super) fn hover(frame: &mut Frame, app: &App, rect: Rect) {
    use ratatui::style::Style;
    let style = if Colored::ansi_color_disabled_memoized() {
        Style::new().reversed().bold().underlined()
    } else if app.light || app.indexed {
        Style::new()
            .fg(indexed(PAPER, app.light))
            .bg(indexed(SKY, app.light))
            .bold()
    } else {
        Style::new().fg(PAPER).bg(SKY).bold()
    };
    let hit = rect.intersection(frame.area());
    frame.buffer_mut().set_style(hit, style);
}

fn cursor(frame: &mut Frame, x: u16, y: u16) {
    frame.set_cursor_position((x, y));
    let cell = &mut frame.buffer_mut()[(x, y)];
    cell.fg = PAPER;
    cell.bg = GOLD;
    cell.modifier.insert(Modifier::BOLD | Modifier::UNDERLINED);
}

fn panel(title: &str) -> Block<'static> {
    Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(EDGE)
        .title(format!(" {title} ").fg(INK).bold())
}

pub(super) fn highlight(frame: &mut Frame, app: &App, drag: &super::clipboard::Drag) {
    let (fg, bg) = if app.light || app.indexed {
        (indexed(PAPER, app.light), indexed(MINT, app.light))
    } else {
        (PAPER, MINT)
    };
    let style = if Colored::ansi_color_disabled_memoized() {
        ratatui::style::Style::new().reversed()
    } else {
        ratatui::style::Style::new().fg(fg).bg(bg)
    };
    drag.highlight(frame.buffer_mut(), style);
}

fn outcome_label(outcome: Outcome) -> (&'static str, Color) {
    match outcome {
        Outcome::Ready => ("✓ Done", MINT),
        Outcome::Failed => ("! Failed", ROSE),
        Outcome::Stopped => ("■ Stopped", GOLD),
    }
}

fn brand(app: &App) -> Span<'static> {
    if app.recovered {
        " Copy ".fg(PAPER).bg(GOLD).bold()
    } else {
        " ◈ BRN ".fg(PAPER).bg(SKY).bold()
    }
}

fn status_line(frame: &mut Frame, app: &mut App, area: Rect, top: bool) {
    let running = app.pending.is_some();
    let elapsed = app.started.elapsed();

    let can_act = app.prompt.is_none() && app.page != Page::Linked;
    let (state, color, action) = if app.stopping() {
        ("Stopping…".to_owned(), GOLD, None)
    } else if running {
        let spin = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏']
            [(elapsed.as_millis() / 100 % 10) as usize];
        (
            format!("{spin} {}  {}s", app.agent.name, elapsed.as_secs()),
            LILAC,
            (app.prompt.is_none()).then_some(('x', " x Stop ", ROSE)),
        )
    } else if app.page == Page::Linked && app.older_link() {
        (
            "Newer version available".to_owned(),
            GOLD,
            Some(('N', " N Newest ", GOLD)),
        )
    } else if app.inbox_changed && can_act {
        (
            "Library updated".to_owned(),
            GOLD,
            Some(('R', " R Reload ", GOLD)),
        )
    } else if app.prompt == Some(Prompt::Refresh) {
        ("◇ Preview only".to_owned(), GOLD, None)
    } else if app.prompt == Some(Prompt::Check) {
        ("◇ Read only".to_owned(), LILAC, None)
    } else if app.reviewing_article() && can_act {
        (
            "Update ready".to_owned(),
            GOLD,
            (app.page != Page::Answer).then_some(('g', " g Review ", GOLD)),
        )
    } else if !app.draft.text.is_empty() && can_act {
        (
            "Unsaved note".to_owned(),
            GOLD,
            Some(('c', " c Resume draft ", GOLD)),
        )
    } else if let Some(result) = &app.response
        && can_act
    {
        let (label, color) = outcome_label(result.outcome);
        (
            format!("{label}  {}s", result.elapsed.as_secs()),
            color,
            (app.page != Page::Answer).then_some(('g', " g Result ", color)),
        )
    } else if !app.marked.is_empty() {
        (format!("◆ {} marked", app.marked.len()), MINT, None)
    } else {
        ("● Local".to_owned(), MINT, None)
    };
    let [left, right, button] = Layout::horizontal([
        Min(1),
        Length(Span::raw(&state).width() as u16 + 2),
        Length(action.map_or(0, |(_, text, _)| text.len() as u16 + 1)),
    ])
    .areas(area);
    frame.render_widget(Block::default().bg(RAIL), area);
    let mut title = if top {
        Line::default()
    } else {
        Line::from(brand(app))
    };
    if !top && left.width >= 18 {
        let name = app.dir.file_name().unwrap_or_default().to_string_lossy();
        title.push_span("  /  ".fg(EDGE));
        title.push_span(key_label(&name, left.width, 13).fg(INK).bold());
    }
    frame.render_widget(title, left);
    frame.render_widget(
        Line::from(format!("{state}  "))
            .right_aligned()
            .fg(color)
            .bold(),
        right,
    );
    if let Some((key, caption, ink)) = action {
        frame.render_widget(Line::from(caption.fg(PAPER).bg(ink).bold()), button);
        app.targets.push((button, Target::Key(Char(key))));
    }
}

fn sidebar(frame: &mut Frame, app: &mut App, area: Rect) {
    let active = !app.reading && app.prompt.is_none();
    let border = if active { SKY } else { EDGE };
    let marker = if active { "▸ " } else { "" };
    let title = format!(
        " {marker}{} ",
        app.query.as_ref().map_or("Library", |q| q.label())
    );
    let count = if app.keys.is_empty() {
        String::new()
    } else {
        format!(" {} / {} ", app.index + 1, app.keys.len())
    };
    let block = Block::bordered()
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(border)
        .bg(RAIL)
        .title(title.fg(if active { SKY } else { MUTED }).bold())
        .title_bottom(Line::from(count.fg(MUTED)).right_aligned());
    frame.render_widget(block, area);
    app.targets.push((area, Target::Library));
    let area = inset(area, 1, 1);
    let mut rows: Vec<(Line, Option<usize>)> = vec![];
    if area.height >= 10 {
        rows.push((Line::default(), None));
    }
    if let Some(q) = &app.query {
        let caption = match q.terms.as_slice() {
            [] => "ALL NOTES".into(),
            [phrase] => format!("“{}”", label(phrase)),
            _ => label(&q.terms.join(" + ")),
        };
        rows.push((
            format!(" {caption}  {}", app.keys.len())
                .fg(SKY)
                .bold()
                .into(),
            None,
        ));
    } else {
        let caption = if app.attention > 0 {
            format!(" ATTENTION  {}", app.attention).fg(GOLD).bold()
        } else {
            if app.work.items.iter().any(|r| r.outstanding()) {
                " ✓ Sources current".fg(MINT)
            } else {
                " ✓ All clear".fg(MINT)
            }
        };
        rows.push((caption.into(), None));
    }
    if app.keys.is_empty() {
        rows.push((" No notes".fg(MUTED).into(), None));
    }
    let mut selected = 0;
    let height = usize::from(area.height);
    let start = (app.index + 1).saturating_sub(height);
    for (i, key) in app.keys.iter().enumerate().skip(start).take(height) {
        if i == app.attention && app.query.is_none() && app.recent > 0 {
            rows.push((Line::default(), None));
            rows.push((
                format!(" RECENT  {}", app.recent).fg(MUTED).bold().into(),
                None,
            ));
        }
        let current = i == app.index;
        let glyph = if app.marked.contains_key(key) {
            " ◆ ".fg(MINT)
        } else if app.pins.contains(key) {
            " ★ ".fg(GOLD)
        } else if current {
            " ▸ ".fg(SKY)
        } else if i < app.attention {
            " ! ".fg(GOLD)
        } else if app.query.is_none() && i >= app.attention + app.recent {
            " ◇ ".fg(LILAC)
        } else {
            " · ".fg(MUTED)
        };
        let task = app.work.items.iter().find(|r| &r.key == key);
        let badge = if task.is_some() && !key.starts_with("Work-") {
            if area.width >= 20 { " Task" } else { " T" }
        } else if !app.articles.contains(key) {
            ""
        } else if area.width >= 20 {
            " Article"
        } else {
            " A"
        };
        let name = if key.starts_with("Work-")
            && let Some(task) = task
        {
            let mark = match task.status {
                crate::notes::work::Status::Done => "✓",
                crate::notes::work::Status::Cancelled => "×",
                _ => "□",
            };
            format!(
                "{mark} {}",
                excerpt(&task.work.step, area.width.saturating_sub(5))
            )
        } else {
            key_label(key, area.width, glyph.width() + badge.len())
        };
        let mut line = Line::from(vec![glyph, name.fg(INK)]);
        if !badge.is_empty() {
            let pad = usize::from(area.width).saturating_sub(line.width() + badge.len());
            line.push_span(" ".repeat(pad));
            line.push_span(badge.fg(LILAC).bold());
        }
        if current {
            selected = rows.len();
            line = line.bold();
        }
        rows.push((line, Some(i)));
    }
    // Keep the brief within reach without taking rows from the library.
    let spare = area
        .height
        .saturating_sub(rows.len().min(u16::MAX as usize) as u16);
    if spare >= 5
        && app.query.is_none()
        && app.key() != Some("brief")
        && app.prompt.is_none()
        && let Some(brief) = &app.brief
        && let Some(index) = app.keys.iter().position(|k| k == "brief")
    {
        let preview = body(brief);
        let mut content = preview.lines().filter(|l| !l.trim().is_empty());
        let title = content.next().unwrap_or("").trim_start_matches('#').trim();
        let details = content.next().unwrap_or_default();
        let height = spare.saturating_sub(1).min(7);
        let rect = Rect::new(area.x + 1, area.bottom() - height, area.width - 2, height);
        frame.render_widget(
            Line::from("─".repeat(rect.width.into()).fg(EDGE)),
            row(rect, 0),
        );
        frame.render_widget(Line::from("BRIEF".fg(LILAC).bold()), row(rect, 1));
        frame.render_widget(Line::from(title.fg(INK).bold()), row(rect, 2));
        let body = Rect::new(rect.x, rect.y + 3, rect.width, height - 3);
        frame.render_widget(
            Paragraph::new(details).wrap(Wrap { trim: true }).fg(MUTED),
            body,
        );
        app.targets.push((rect, Target::Note(index)));
    }
    let offset = selected.saturating_sub(area.height as usize - 1);
    for (i, (line, index)) in rows
        .into_iter()
        .skip(offset)
        .take(area.height.into())
        .enumerate()
    {
        let rect = row(area, i as u16);
        if let Some(index) = index {
            app.targets.push((rect, Target::Note(index)));
            if index == app.index {
                frame.render_widget(Block::default().bg(FOCUS), rect);
            }
        }
        frame.render_widget(line, rect);
    }
}
