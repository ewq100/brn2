//! Keep the originating answer visible without reflowing the chat behind it.
use super::*;

pub(in crate::tui) struct Answer {
    turn: usize,
    find: Find,
    scroll: usize,
}

impl Answer {
    pub fn new(turn: usize, token: &str) -> Box<Self> {
        Box::new(Self {
            turn,
            find: Find::new(token),
            scroll: 0,
        })
    }
}

impl App {
    pub(in crate::tui) fn inspecting_answer(&self) -> bool {
        self.page == Page::Linked
            && self.work.depth.is_none()
            && self
                .trail
                .first()
                .is_some_and(|visit| visit.answer.is_some())
    }

    pub(in crate::tui) fn scroll_answer(&mut self, down: bool) {
        let panel = self
            .review
            .as_mut()
            .and_then(|r| r.answer.as_mut())
            .or_else(|| self.trail.first_mut().and_then(|v| v.answer.as_mut()));
        if let Some(panel) = panel {
            panel.find.follow = false;
            panel.scroll = if down {
                panel.scroll.saturating_add(3)
            } else {
                panel.scroll.saturating_sub(3)
            };
        }
    }
}

// Focused editors use the full width so key handling and wrapped input agree.
pub(super) fn layout(frame: &mut Frame, app: &mut App, area: Rect) -> Rect {
    if area.width < 120
        || area.height < 14
        || app.prompt.is_some()
        || app.work.depth.is_some()
        || app.review.as_ref().is_some_and(|r| r.editing)
    {
        return area;
    }
    let source = app.inspecting_answer();
    if !source && !app.review.as_ref().is_some_and(|r| r.answer.is_some()) {
        return area;
    }
    let reading = app.review.is_none() && app.comparison.is_none();
    let [header, panes] = Layout::vertical([Length(1), Min(1)]).areas(area);
    if reading {
        navigation::draw(frame, app, header);
    } else {
        frame.render_widget(Block::default().bg(RAIL), header);
        let mode = if app.review.is_some() {
            "Review edit"
        } else {
            "Compare versions"
        };
        frame.render_widget(
            Line::from(format!("  BRN 2    Ask   /   {mode}").fg(MINT).bold()),
            header,
        );
    }
    let [left, right] = Layout::horizontal([Percentage(53), Min(1)]).areas(panes);
    let draft_height = if reading {
        app.chat.draft.height(left.width, 1, 3) + 2
    } else {
        0
    };
    let [title, question, body, bar] =
        Layout::vertical([Length(1), Length(2), Min(3), Length(draft_height)]).areas(left);
    let panel = app
        .review
        .as_mut()
        .and_then(|r| r.answer.as_mut())
        .or_else(|| app.trail.first_mut().and_then(|v| v.answer.as_mut()))
        .unwrap();
    let index = panel.turn;
    let turn = &app.chat.history.turns[index];
    let mut x = title.x + 2;
    let info = format!("Answer {}  ·  {}", index + 1, turn.agent);
    frame.render_widget(
        Line::from(info.as_str().fg(MINT).bold()),
        inset(title, 2, 0),
    );
    x += info.len() as u16 + 3;
    if cfg!(target_os = "macos") {
        button(
            frame,
            &mut app.targets,
            title,
            &mut x,
            "Copy answer",
            Target::CopyAnswer(index),
            SKY,
        );
    }
    frame.render_widget(
        Line::from(
            format!("› {}", excerpt(&turn.question, question.width - 6))
                .fg(SKY)
                .bold(),
        ),
        inset(question, 2, 0),
    );
    let text = inset(body, 2, 0);
    let (page, max) = panel.find.page(
        Text::default(),
        &turn.answer,
        app.markdown,
        text,
        &mut panel.scroll,
    );
    frame.render_widget(page, text);
    app.targets.push((text, Target::Reader));
    app.targets.push((text, Target::AnswerBody));
    let sources = turn.sources().map(|s| (s.key.as_str(), s.revision));
    let updates = app.chat.checks.get(index, turn, &app.db, &app.work);
    let links = reader::citations(frame, text, Some(index), app.markdown, updates, sources);
    if reading {
        app.targets.extend(links);
    }
    if let Some(percent) = (panel.scroll * 100).checked_div(max) {
        {
            let mut buttons = button_row(frame, &mut app.targets, title, title.right() - 15);
            buttons("↑", Target::ScrollAnswer(false), SKY);
            buttons("↓", Target::ScrollAnswer(true), SKY);
        }
        frame.render_widget(
            Line::from(format!("{percent}%  ").fg(MUTED)).right_aligned(),
            title,
        );
    }
    if reading {
        let title = format!(" Resume chat  ·  {} ", app.agent.name);
        frame.render_widget(
            Block::bordered()
                .bg(RAIL)
                .border_style(EDGE)
                .title(title.fg(SKY).bold()),
            bar,
        );
        let editor = inset(bar, 2, 1);
        controls::input_rows(frame, &mut app.targets, &app.chat.draft, editor, false);
        if app.chat.draft.text.is_empty() {
            frame.render_widget(Line::from("Ask a follow-up…".fg(MUTED)), row(editor, 0));
        }
        app.targets.push((bar, Target::ResumeQuestion));
    }
    right
}

pub(super) fn source(frame: &mut Frame, app: &mut App, area: Rect) {
    let [status, page, actions, footer] =
        Layout::vertical([Length(1), Min(5), Length(3), Length(1)]).areas(area);
    let link = &app.trail.last().unwrap().link;
    let (label, color) = if link.current > link.revision {
        (
            format!(
                "Showing v{}  ·  Newer version v{} available",
                link.revision, link.current
            ),
            GOLD,
        )
    } else {
        (
            format!("Evidence  ·  v{}  ·  Read only", link.revision),
            SKY,
        )
    };
    frame.render_widget(Line::from(label.fg(color).bold()), inset(status, 1, 0));
    reader::document(frame, app, page);
    controls::dock(frame, app, actions, footer);
}
