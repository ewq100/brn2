use super::*;
use crate::{
    notes::work::{Record, Status},
    tui::work::{Action, Desk, Form, Mode},
};
use ratatui::style::Style;

type Targets = Vec<(Rect, Target)>;

fn button(
    frame: &mut Frame,
    targets: &mut Targets,
    area: Rect,
    x: &mut u16,
    text: &str,
    action: Target,
    color: Color,
) {
    let width = Span::raw(text).width() as u16;
    if *x + width <= area.right() {
        let hit = Rect::new(*x, area.y, width, 1);
        let label = if color == MINT {
            text.fg(PAPER).bg(MINT).bold()
        } else {
            text.fg(color).bold()
        };
        frame.render_widget(Line::from(label), hit);
        targets.push((hit, action));
        *x += width + 2;
    }
}

pub(super) fn button_row<'a>(
    frame: &'a mut Frame,
    targets: &'a mut Targets,
    area: Rect,
    mut x: u16,
) -> impl FnMut(&str, Target, Color) + 'a {
    move |name, action, tint| button(frame, targets, area, &mut x, name, action, tint)
}

fn status(s: Status) -> (&'static str, Color) {
    match s {
        Status::Mine => ("Mine", SKY),
        Status::Waiting => ("Waiting", LILAC),
        Status::Review => ("Check evidence", GOLD),
        Status::Done => ("Done", MINT),
        Status::Cancelled => ("Cancelled", MUTED),
    }
}

fn short_date(desk: &Desk, date: &str) -> String {
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    if date.get(..4) == desk.today.get(..4)
        && let Some(month) = date.get(5..7).and_then(|m| m.parse::<usize>().ok())
        && let Some(name) = months.get(month.wrapping_sub(1))
        && let Some(day) = date.get(8..)
    {
        return format!("{} {name}", day.trim_start_matches('0'));
    }
    date.to_string()
}

fn when(desk: &Desk, r: &Record) -> (String, Color) {
    if !r.outstanding() {
        return (
            r.work
                .completion
                .as_ref()
                .map(|c| short_date(desk, &c.on))
                .unwrap_or_default(),
            MUTED,
        );
    }
    let Some(date) = r.work.by.as_ref() else {
        return (String::new(), MUTED);
    };
    if date < &desk.today {
        (format!("Overdue · {}", short_date(desk, date)), ROSE)
    } else if date == &desk.today {
        ("Today".into(), GOLD)
    } else if date == &desk.tomorrow {
        ("Tomorrow".into(), SKY)
    } else {
        (short_date(desk, date), MUTED)
    }
}

pub(super) fn owner(r: &Record) -> Span<'static> {
    let (state, color) = status(r.status);
    let name = if let Some(person) = &r.work.waiting_for
        && r.status == Status::Waiting
    {
        format!("Waiting on {}", label(person))
    } else {
        state.into()
    };
    name.fg(color)
}

fn byline(desk: &Desk, r: &Record) -> Line<'static> {
    let (date, tint) = when(desk, r);
    let mut line = Line::from(owner(r));
    if !date.is_empty() {
        line.push_span("   ·   ".fg(EDGE));
        line.push_span(date.fg(tint));
    }
    line
}

pub(super) fn welcome(frame: &mut Frame, app: &mut App, area: Rect, at: u16) -> bool {
    if app.chat.history.selection.is_some() || at + 2 >= area.height {
        return false;
    }
    let visible = app
        .work
        .items
        .iter()
        .enumerate()
        .filter(|(_, r)| r.outstanding())
        .collect::<Vec<_>>();
    if visible.is_empty() {
        return false;
    }
    let heading = row(area, at);
    frame.render_widget(
        Line::from(
            format!("My work   {} open   ›", visible.len())
                .fg(MINT)
                .bold(),
        ),
        heading,
    );
    app.targets.push((heading, Target::Key(F(2))));
    let mut x = heading.x + 23;
    button(
        frame,
        &mut app.targets,
        heading,
        &mut x,
        "+ Add task",
        Target::Work(Action::Add),
        SKY,
    );
    let owner_width = visible
        .iter()
        .take(3)
        .map(|(_, r)| owner(r).width() as u16 + 3)
        .max()
        .unwrap_or_default()
        .clamp(10, 22);
    let date_width = visible
        .iter()
        .take(3)
        .map(|(_, r)| Span::raw(when(&app.work, r).0).width() as u16 + 3)
        .max()
        .unwrap_or_default();
    for (offset, (i, r)) in visible
        .iter()
        .take(3.min(usize::from(area.height - at - 1)))
        .enumerate()
    {
        let hit = row(area, at + 1 + offset as u16);
        let (date, tint) = when(&app.work, r);
        let wide = area.width >= 70;
        let [person, time, step] = Layout::horizontal([
            Length(if wide { owner_width } else { 16 }),
            Length(if wide { date_width } else { 0 }),
            Min(1),
        ])
        .areas(hit);
        let name = owner(r);
        frame.render_widget(
            Line::from(Span::styled(
                excerpt(&name.content, person.width.saturating_sub(1)),
                name.style,
            )),
            person,
        );
        frame.render_widget(Line::from(date.fg(tint)), time);
        frame.render_widget(Line::from(excerpt(&r.work.step, step.width).fg(INK)), step);
        app.targets.push((hit, Target::Work(Action::Start(*i))));
    }
    true
}

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let desk = &mut app.work;
    let targets = &mut app.targets;
    let compact = area.width < 68 || area.height < 16;
    let footer = row(area, area.height - 1);
    let header = row(area, 0);
    frame.render_widget(Block::default().bg(RAIL), header);
    frame.render_widget(Block::default().bg(RAIL), footer);
    let mut x = 1;
    button(
        frame,
        targets,
        header,
        &mut x,
        "‹ Back",
        Target::Key(Esc),
        SKY,
    );
    let history = desk.history.is_some();
    let form = desk.form.as_ref();
    let heading = match form.map(|f| f.mode) {
        Some(Mode::Add) if form.is_some_and(|f| f.turn.is_some()) => "Review task",
        Some(Mode::Add) => "New task",
        Some(Mode::Edit) => "Edit task",
        Some(Mode::Complete) => "Record completion",
        Some(Mode::Cancel) => "Cancel task?",
        Some(Mode::Reopen) => "Reopen task?",
        _ if history => "History",
        _ => "My work",
    };
    let heading = if let Some(key) = &desk.related
        && form.is_none()
        && !history
    {
        format!(
            "Tasks · {}",
            key_label(key, area.width, if area.width >= 68 { 62 } else { 37 })
        )
    } else {
        heading.to_owned()
    };
    frame.render_widget(
        Line::from(heading.fg(INK).bold()),
        Rect::new(x, 0, area.width - x, 1),
    );
    if let Some(f) = form {
        let mut x = area.width - 8;
        button(
            frame,
            targets,
            header,
            &mut x,
            " Save ",
            Target::Control('s'),
            MINT,
        );
        edit(frame, targets, area, f);
    } else if let Some(entries) = &desk.history {
        app.page_size = draw_history(frame, targets, area, entries, &mut desk.scroll);
    } else {
        app.page_size = board(frame, targets, area, desk, compact);
    }
    let (hint, color) = if !app.notice.is_empty() {
        (app.notice.as_str(), GOLD)
    } else if app.chat.history.temporary && desk.form.as_ref().is_some_and(|f| f.mode == Mode::Add)
    {
        ("Saves to library. Chat stays temporary.", GOLD)
    } else if let Some(f) = &desk.form {
        (
            match f.mode {
                Mode::Complete
                    if f.version != f.item.as_ref().and_then(|r| r.document_revision) =>
                {
                    "Older version · stays open for review"
                }
                Mode::Complete if f.fields[0].text.trim().is_empty() && f.evidence.is_none() => {
                    "Type a confirmation or choose evidence."
                }
                Mode::Complete => "Record only. BRN sends nothing.",
                Mode::Cancel => "Kept in history without marking done.",
                Mode::Reopen => "The earlier record stays in history.",
                _ => "Leave the name blank for your own task.",
            },
            MUTED,
        )
    } else if history {
        ("Newest first · times in UTC", MUTED)
    } else if compact {
        ("Tab filters   ↑↓ tasks   Esc back", MUTED)
    } else {
        (
            "Tab filters    ↑↓ choose    n new task    F2 return    Esc back",
            MUTED,
        )
    };
    frame.render_widget(
        Line::from(format!(" {hint}").fg(color)),
        row(area, area.height - 2),
    );
}

fn draw_history(
    frame: &mut Frame,
    targets: &mut Targets,
    area: Rect,
    entries: &[Record],
    scroll: &mut usize,
) -> u16 {
    let footer = row(area, area.height - 1);
    let mut text = Text::default();
    let mut links = vec![];
    for (i, r) in entries.iter().enumerate() {
        let state = if r.work.completion.is_some() {
            "Completion recorded"
        } else if r.work.cancelled {
            "Cancelled"
        } else if r.work.waiting_for.is_some() {
            "Waiting"
        } else {
            "Open"
        };
        text.push_line(
            format!(
                "v{}   {state}  ·  {} UTC",
                r.revision,
                r.recorded_at
                    .get(..16)
                    .unwrap_or(&r.recorded_at)
                    .replace('T', " ")
            )
            .fg(SKY)
            .bold(),
        );
        details(&mut text, &mut links, r, Some(i));
        text.push_line("");
    }
    let center = Rect::new(2, 2, area.width - 4, area.height - 4);

    render_details(frame, targets, text, links, center, scroll);
    let mut add = button_row(frame, targets, footer, 1);
    add("↑ Prev", Target::Key(PageUp), INK);
    add("↓ More", Target::Key(PageDown), SKY);
    add("l Sources", Target::Key(Char('l')), MINT);

    center.height
}

fn board(
    frame: &mut Frame,
    targets: &mut Targets,
    area: Rect,
    desk: &mut Desk,
    compact: bool,
) -> u16 {
    let header = row(area, 0);
    let footer = row(area, area.height - 1);
    let mut page_size = 1;
    let visible = desk.visible();
    {
        if area.width >= 68 && visible.len() > 1 {
            let mut select = button_row(frame, targets, header, area.width - 44);
            select("↑ Prev", Target::Key(Up), SKY);
            select(
                &format!("{}/{}", desk.selected + 1, visible.len()),
                Target::Key(Char('/')),
                MUTED,
            );
            select("Next ↓", Target::Key(Down), SKY);
        }
        let mut add = button_row(frame, targets, header, area.width - 19);
        add("/ Find", Target::Key(Char('/')), SKY);
        add("+ Add", Target::Key(Char('n')), MINT);
    }
    let tabs = row(area, if compact { 1 } else { 2 });
    let mut x = 1;
    for (i, title) in ["Open", "Mine", "Waiting", "Review", "Closed"]
        .iter()
        .enumerate()
    {
        let count = desk.items.iter().filter(|r| desk.matches(r, i)).count();
        let text = if compact {
            title.to_string()
        } else {
            format!(" {title} {count} ")
        };
        let rect = Rect::new(x, tabs.y, text.len() as u16, 1);
        let line = if i == desk.filter {
            text.fg(PAPER).bg(SKY).bold()
        } else {
            text.fg(MUTED)
        };
        frame.render_widget(Line::from(line), rect);
        targets.push((rect, Target::Work(Action::Filter(i))));
        x = rect.right() + 2;
    }
    let top = tabs.y + if compact { 1 } else { 2 };
    let center = Rect::new(1, top, area.width - 2, area.height - top - 3);
    let split = area.width >= 84 && area.height >= 15;
    // The side-by-side preview is part of the list, never a second Back step.
    if split {
        desk.detail = false;
    }
    let current = visible.get(desk.selected).map(|&i| &desk.items[i]);
    let show_details = (split || desk.detail) && current.is_some();
    let show_list = split || !show_details;
    let (list, pane) = if split && show_details {
        let [left, right] = Layout::horizontal([Percentage(43), Percentage(57)]).areas(center);
        (left, right)
    } else {
        (center, center)
    };
    if show_list {
        cards(frame, targets, desk, list, &visible);
    }
    if show_details {
        let r = current.unwrap();
        let mut text = Text::default();
        let mut links = vec![];
        details(&mut text, &mut links, r, None);
        let panel = inset(pane, 1, 0);
        let body_area = Rect::new(
            panel.x,
            panel.y,
            panel.width,
            panel.height.saturating_sub(1),
        );
        page_size = body_area.height;
        let source_bar = row(panel, panel.height - 1);
        let max = render_details(frame, targets, text, links, body_area, &mut desk.scroll);

        let mut add = button_row(frame, targets, source_bar, panel.x);
        if r.status == Status::Review {
            add("Compare", Target::Key(Char('l')), GOLD);
        }
        if r.work.document.is_some() {
            add(
                if r.status == Status::Review {
                    "Document"
                } else {
                    "View document"
                },
                Target::Work(Action::Inspect(false)),
                SKY,
            );
        }
        if r.work
            .completion
            .as_ref()
            .is_some_and(|c| c.evidence.is_some())
        {
            add(
                if r.status == Status::Review {
                    "Evidence"
                } else {
                    "View evidence"
                },
                Target::Work(Action::Inspect(true)),
                SKY,
            );
        }
        if max > 0 {
            let (name, key) = if desk.scroll < max {
                ("↓ More", PageDown)
            } else {
                ("↑ Prev", PageUp)
            };
            add(name, Target::Key(key), MUTED);
        }
    }
    let mut add = button_row(frame, targets, footer, 1);
    if let Some(item) = current {
        if !show_details {
            add("Open task", Target::Key(Enter), MINT);
        }
        if item.status != Status::Cancelled {
            let label = if item.work.completion.is_some() {
                "d Correct"
            } else {
                "d Record done"
            };
            add(label, Target::Key(Char('d')), MINT);
        }
        if matches!(item.status, Status::Mine | Status::Waiting) {
            add("e Edit", Target::Key(Char('e')), SKY);
        } else {
            add("r Reopen", Target::Key(Char('r')), SKY);
        }
        add("h History", Target::Key(Char('h')), LILAC);
        if item.outstanding() {
            add(
                if compact { "Cancel" } else { "x Cancel task" },
                Target::Key(Char('x')),
                MUTED,
            );
        }
    } else {
        add("+ Add a task", Target::Key(Char('n')), MINT);
    }
    add("R Refresh", Target::Key(Char('R')), MUTED);

    page_size
}

fn cards(frame: &mut Frame, targets: &mut Targets, desk: &Desk, area: Rect, visible: &[usize]) {
    if visible.is_empty() {
        let title = match desk.filter {
            0 => "Nothing outstanding",
            1 => "Nothing on your plate",
            2 => "No one to follow up with",
            3 => "No evidence needs review",
            _ => "No closed tasks yet",
        };
        let y = area.y + area.height.saturating_sub(3) / 3;
        frame.render_widget(
            Line::from(title.fg(MINT).bold()),
            Rect::new(area.x + 1, y, area.width - 2, 1),
        );
        let hint = if desk.items.is_empty() {
            "Add a next step, or track a reply."
        } else {
            "Choose another filter to see more."
        };
        frame.render_widget(
            Line::from(hint.fg(MUTED)),
            Rect::new(area.x + 1, y + 1, area.width - 2, 1),
        );
        return;
    }
    let lines = if area.height >= 9
        && visible.iter().any(|&i| {
            Span::raw(&desk.items[i].work.step).width() > usize::from(area.width.saturating_sub(4))
        }) {
        2
    } else {
        1
    };
    let stride = if area.height >= 10 {
        lines + 2
    } else {
        lines + 1
    };
    let count = usize::from(area.height / stride).max(1);
    let first = (desk.selected + 1).saturating_sub(count);
    for (i, &item) in visible.iter().enumerate().skip(first).take(count) {
        let r = &desk.items[item];
        let selected = i == desk.selected;
        let rect = Rect::new(
            area.x,
            area.y + (i - first) as u16 * stride,
            area.width - 1,
            lines + 1,
        );
        let style = if selected {
            Style::default().bg(FOCUS)
        } else {
            Style::default()
        };
        frame.render_widget(Block::default().style(style), rect);
        if selected {
            frame.render_widget(Line::from("›".fg(SKY).bold()), row(rect, 0));
        }
        frame.render_widget(
            Paragraph::new(label(&r.work.step).fg(INK).bold()).wrap(Wrap { trim: true }),
            Rect::new(rect.x + 2, rect.y, rect.width - 3, lines),
        );
        frame.render_widget(
            byline(desk, r),
            Rect::new(rect.x + 2, rect.y + lines, rect.width - 2, 1),
        );
        targets.push((rect, Target::Work(Action::Select(i))));
    }
}

fn render_details(
    frame: &mut Frame,
    targets: &mut Targets,
    text: Text,
    links: Vec<(usize, Target)>,
    area: Rect,
    scroll: &mut usize,
) -> usize {
    // Measure the exact lines that we created, including wrapping. Task
    // wording that looks like a link cannot create a clickable target.
    let mut at = 0;
    let mut links = links.into_iter().peekable();
    let mut rows = vec![];
    for (i, line) in text.lines.iter().enumerate() {
        if links.peek().is_none() {
            break;
        }
        let end = at + reader::wrapped_height(line, area.width);
        if let Some((_, target)) = links.next_if(|(index, _)| *index == i) {
            rows.push((at..end, target));
        }
        at = end;
    }
    let (page, max) = reader::viewport(text, area, scroll, None);
    frame.render_widget(page, area);
    targets.push((area, Target::Reader));
    for (range, target) in rows {
        let start = range.start.max(*scroll);
        let end = range.end.min(*scroll + usize::from(area.height));
        if start < end {
            targets.push((
                Rect::new(
                    area.x,
                    area.y + (start - *scroll) as u16,
                    area.width,
                    (end - start) as u16,
                ),
                target,
            ));
        }
    }
    max
}

fn details(
    text: &mut Text<'static>,
    links: &mut Vec<(usize, Target)>,
    r: &Record,
    entry: Option<usize>,
) {
    let history = entry.is_some();
    let w = &r.work;
    if !history {
        let (name, color) = status(r.status);
        text.push_line(
            format!("{name}    ·    {} v{}", label(&r.key), r.revision)
                .fg(color)
                .bold(),
        );
    }
    text.push_line(label(&w.step).fg(INK).bold());
    if let Some(person) = &w.waiting_for {
        let who = if w.cancelled || w.completion.is_some() {
            "Previously waiting on"
        } else {
            "Waiting on"
        };
        text.push_line(format!("{who} {}", label(person)).fg(LILAC));
    } else {
        text.push_line("Assigned to you".fg(MUTED));
    }
    if let Some(date) = &w.by {
        let when = if w.waiting_for.is_some() {
            "Follow up"
        } else {
            "Due"
        };
        text.push_line(format!("{when}   {date}").fg(SKY));
    }
    if !history && r.status == Status::Review {
        text.push_line("Check the latest evidence before closing.".fg(GOLD).bold());
        text.push_line(format!("Changed   {}", label(&r.changed_sources.join(", "))).fg(GOLD));
    }
    if let Some(key) = &w.document {
        links.push((
            text.lines.len(),
            Target::WorkSource {
                entry,
                proof: false,
            },
        ));
        let current = r.document_revision.unwrap_or_default();
        let version = w
            .completion
            .as_ref()
            .and_then(|c| c.version)
            .unwrap_or(current);
        let now = if version == current {
            String::new()
        } else {
            format!("   ·   now v{current}")
        };
        if history && w.completion.is_none() {
            text.push_line(format!("Linked document   {} ›", label(key)).fg(SKY));
        } else {
            text.push_line(format!("Document   {} v{version}{now} ›", label(key)).fg(SKY));
        }
    }
    if let Some(done) = &w.completion {
        text.push_line(format!("Recorded for   {}", done.on).fg(SKY));
        if let Some(s) = &done.evidence {
            links.push((text.lines.len(), Target::WorkSource { entry, proof: true }));
            text.push_line(format!("Evidence   {} v{} ›", label(&s.key), s.revision).fg(SKY));
        }
        if let Some(note) = &done.note {
            text.push_line(format!("Your account   {}", label(note)).fg(INK));
        }
    }
    if let Some(reason) = &w.reason {
        text.push_line(label(reason).fg(INK));
    }
}

fn edit(frame: &mut Frame, targets: &mut Targets, area: Rect, f: &Form) {
    let wide = area.height >= 15;
    let roomy = area.height >= 20;
    let width = (area.width - 4).min(78);
    let x = (area.width - width) / 2;
    let complete = f.mode == Mode::Complete;
    let mut y = if roomy { 2 } else { 1 };
    if let Some(item) = &f.item {
        frame.render_widget(
            Paragraph::new(label(&item.work.step).fg(INK).bold()).wrap(Wrap { trim: true }),
            Rect::new(x, y, width, if wide { 2 } else { 1 }),
        );
    } else {
        frame.render_widget(
            Line::from("What needs to happen?".fg(INK).bold()),
            Rect::new(x, y, width, 1),
        );
    }
    y += if wide { 2 } else { 1 };
    let date = if complete { 1 } else { 2 };
    let mut dates_y = y;
    for i in 0..f.count() {
        let (name, hint) = match (f.mode, i) {
            (Mode::Complete, 0) => ("What happened", "Add a confirmation or choose evidence"),
            (Mode::Complete, 1) => ("Done on", "YYYY-MM-DD"),
            (Mode::Complete, 2) => ("Evidence", "Choose evidence"),
            (Mode::Complete, 3) => ("Version", "Version covered"),
            (Mode::Cancel | Mode::Reopen, _) => ("Reason", "Optional"),
            (_, 0) => ("Next step", "Type the task"),
            (_, 1) => ("Waiting on", "Nobody · this is mine"),
            (_, 2) if !f.fields[1].text.trim().is_empty() => ("Follow up", "Optional · YYYY-MM-DD"),
            (_, 2) => ("Due", "Optional · YYYY-MM-DD"),
            _ => ("Document", "Choose document"),
        };
        let active = f.focus == i;
        let tint = if active { SKY } else { MUTED };
        let button_field = i == 3 || (complete && i == 2);
        let label_width = if wide { 0 } else { 14 };
        let label_area = Rect::new(x, y, if wide { width } else { label_width }, 1);
        frame.render_widget(Line::from(name.fg(tint).bold()), label_area);
        if wide {
            y += 1;
        }
        let can_clear = (i == 1 && !f.fields[1].text.is_empty())
            || (i == 3 && !complete && f.document.is_some())
            || (complete && i == 2 && f.evidence.is_some());
        let w = width - label_width - if can_clear { 7 } else { 0 };
        let rect = Rect::new(x + label_width, y, w, 1);
        frame.render_widget(Block::default().bg(if active { FOCUS } else { RAIL }), rect);
        if button_field {
            let value = if complete && i == 2 {
                f.evidence
                    .as_ref()
                    .map(|s| format!("{} v{}", label(&f.evidence_label), s.revision))
            } else {
                f.document
                    .as_ref()
                    .map(|key| format!("{} v{}", label(key), f.version.unwrap_or_default()))
            };
            let shown = value.unwrap_or_else(|| hint.to_string());
            frame.render_widget(
                Line::from(format!(" {} ▾", key_label(&shown, w, 3)).fg(SKY)),
                rect,
            );
            let hit = Target::Work(Action::Pick(i));
            targets.push((label_area, hit));
            targets.push((rect, hit));
        } else {
            let field = &f.fields[i];
            let (rows, index, col) = field.rows(usize::from(w - 2));
            // Give long steps and confirmation text any spare space. Keep the
            // date controls, document and Save reachable even at 42 × 10.
            let base = if roomy {
                20
            } else if wide {
                15
            } else {
                10
            };
            let extra = if i == 0 {
                usize::from(area.height.saturating_sub(base)).min(4)
            } else {
                0
            };
            let count = rows.len().min(1 + extra);
            let start = if active {
                (index + 1).saturating_sub(count)
            } else {
                0
            };
            for (offset, range) in rows.iter().skip(start).take(count).enumerate() {
                let part = Rect::new(rect.x, rect.y + offset as u16, w, 1);
                let text = if field.text.is_empty() {
                    format!(" {hint}").fg(MUTED)
                } else {
                    let left = if offset == 0 && start > 0 { "‹" } else { " " };
                    let right = if offset + 1 == count && start + count < rows.len() {
                        "›"
                    } else {
                        ""
                    };
                    format!("{left}{}{right}", body(&field.text[range.clone()])).fg(INK)
                };
                frame.render_widget(Line::from(text).bg(if active { FOCUS } else { RAIL }), part);
                if active && start + offset == index {
                    frame.set_cursor_position((part.x + 1 + col, part.y));
                }
                let hit = Target::Work(Action::Focus(i, range.start, range.end));
                if offset == 0 {
                    targets.push((label_area, hit));
                }
                targets.push((part, hit));
            }
            y += count as u16 - 1;
        }
        if can_clear {
            let mut px = rect.right() + 1;
            button(
                frame,
                targets,
                Rect::new(x, y, width, 1),
                &mut px,
                "Clear",
                Target::Work(Action::Clear(i)),
                MUTED,
            );
        }
        y += 1;
        if i == date {
            dates_y = y;
            y += 1;
        }
        if roomy {
            y += 1;
        }
    }
    if f.count() > 1 {
        {
            let mut date_button = button_row(frame, targets, Rect::new(x, dates_y, width, 1), x);
            for (day, name) in [
                (0, "Today"),
                if complete {
                    (-1, "Yesterday")
                } else {
                    (1, "Tomorrow")
                },
                (7, "In 7 days"),
            ] {
                if complete && day > 0 {
                    continue;
                }
                date_button(name, Target::Work(Action::Date(day)), SKY);
            }
            if !complete {
                date_button("No date", Target::Work(Action::Clear(date)), MUTED);
            }
        }
        let mut link_button = button_row(frame, targets, Rect::new(x, y, width, 1), x);
        if f.document.is_some() {
            link_button("View document", Target::Work(Action::Inspect(false)), SKY);
        }
        if f.evidence.is_some() {
            link_button("View evidence", Target::Work(Action::Inspect(true)), SKY);
        }
    }
    let footer = row(area, area.height - 1);
    let mut add = button_row(frame, targets, footer, 1);
    add("Ctrl S Save", Target::Control('s'), MINT);
    add("Tab Next", Target::Key(Tab), SKY);
    add("Esc Back", Target::Key(Esc), INK);
    if f.focus >= f.count().min(if complete { 2 } else { 3 }) {
        add("Enter Choose", Target::Key(Enter), SKY);
    }
}
