//! Searchable lists for chat, reading, source selection and settings.
use super::*;
use crate::{
    notes::Link,
    tui::{
        links,
        picker::{Picker, Selection},
    },
};
use ratatui::widgets::{BorderType, Clear};

pub(super) fn draw(frame: &mut Frame, app: &mut App, mut area: Rect) {
    let picker = app.picker.as_ref().unwrap();
    if !app.notice.is_empty() {
        area.height -= 1;
        let message = excerpt(&app.notice, area.width);
        frame.render_widget(
            Line::from(message.fg(GOLD)).centered(),
            row(area, area.height),
        );
    }
    let popup = if area.width < 52 || area.height < 13 {
        area
    } else {
        let width = (area.width - 4).min(68);
        let height = (area.height - 2).min(16);
        Rect::new(
            (area.width - width) / 2,
            (area.height - height) / 2,
            width,
            height,
        )
    };
    let count = picker.matches.len();

    let badge = match &picker.kind {
        Kind::Checklist(Selection::Pins, keys) if keys.len() >= brn2::scope::READ_LIMIT => {
            "Full · unpin one first".into()
        }
        Kind::Checklist(Selection::Pins, keys) => {
            format!("{}/{} pinned", keys.len(), brn2::scope::READ_LIMIT)
        }
        Kind::Checklist(_, keys) => format!("{} selected", keys.len()),
        Kind::ProjectName(_) | Kind::ForgetProject(_) => String::new(),
        _ => count.to_string(),
    };
    let caption = title(app, picker);
    let caption = excerpt(&caption, popup.width.saturating_sub(badge.len() as u16 + 6));
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(SKY)
        .bg(RAIL)
        .title(format!(" {caption} ").bold().fg(SKY))
        .title(Line::from(format!(" {badge} ").fg(MUTED)).right_aligned());
    frame.render_widget(block, popup);
    let mut inner = inset(popup, 2, 1);
    if picker.show_routes() {
        let mut x = inner.x;
        for (key, name, _) in crate::tui::navigation::TABS {
            let text = format!("{key} {name}");
            let hit = Rect::new(x, inner.y, text.len() as u16, 1);
            frame.render_widget(Line::from(text.fg(SKY).bg(BUTTON).bold()), hit);
            app.targets.push((hit, Target::Key(Char(key))));
            x = hit.right() + if inner.width >= 42 { 3 } else { 1 };
        }
        inner.y += 1;
        inner.height -= 1;
    }
    let foot = Rect::new(inner.x, popup.bottom() - 1, inner.width, 1);
    buttons(frame, picker, &mut app.targets, foot);
    filter(frame, picker, &mut app.targets, inner);
    if count == 0 {
        empty(frame, app, picker, inner);
        return;
    }
    let rows = if matches!(picker.kind, Kind::Matches(..) | Kind::Memories(_)) {
        2
    } else {
        1
    };
    let visible = usize::from((inner.height - 2) / rows);
    let offset = (picker.selected + 1).saturating_sub(visible);
    for index in offset..count.min(offset + visible) {
        let mut rect = row(inner, 2 + (index - offset) as u16 * rows);
        rect.height = rows;
        app.targets.push((rect, Target::Choice(index)));
        item(frame, app, picker, index, rect);
    }
}

fn title(app: &App, picker: &Picker) -> String {
    match &picker.kind {
        Kind::Commands if app.in_work() => "My work actions",
        Kind::Commands => "Library actions",
        Kind::Client => "Choose agent",
        Kind::ChatActions if app.chat.catchup.is_some() => "Shortcuts · Catch up",
        Kind::ChatActions if app.first_note() => "Shortcuts · First note",
        Kind::ChatActions => "Shortcuts · Conversation",
        Kind::Chats {
            quote_in: Some(_), ..
        } => "Quote a chat · same scope",
        Kind::Chats { .. } => "Resume a conversation",
        Kind::Documents => "Edit a document",
        Kind::WorkNote(_)
            if app
                .work
                .form
                .as_ref()
                .is_some_and(|f| f.mode == super::super::work::Mode::Complete) =>
        {
            "Choose evidence"
        }
        Kind::WorkNote(_) => "Choose document",
        Kind::WorkVersion(versions)
            if app
                .work
                .form
                .as_ref()
                .and_then(|f| f.item.as_ref()?.document_revision)
                != versions.first().copied() =>
        {
            "Document changed · Choose version covered"
        }
        Kind::WorkVersion(_) => "Version covered",
        Kind::Saves(..) => "Saves · local time",
        Kind::Changes => "Find a change",
        Kind::Updates(_) => "Review updates · ready first",
        Kind::FindWork(_) => "Find tasks",
        Kind::Passages { .. } => "Choose a passage · new version",
        Kind::Suggestions(_) => "Review a suggestion",
        Kind::Scope(_) => "Scope · changing starts fresh",
        Kind::Members => "Notes in scope · Open to read",
        Kind::Checklist(Selection::Sources(_), _) => "Choose sources",
        Kind::Checklist(Selection::Project(_), _) => "Choose notes",
        Kind::Checklist(Selection::Pins, _) => "Library pins",
        Kind::ProjectName(_) => "Name this project",
        Kind::ForgetProject(_) => "Forget project?",
        Kind::Memories(_) => "Memories from chats",
        Kind::ForgetMemory(_) => "Forget this memory?",
        Kind::Open => "Open note",
        Kind::Effort => "Choose effort",
        Kind::Matches(_, terms) if app.page == Page::Chat => {
            return format!("Matching notes · {}", terms.join(" "));
        }
        Kind::Matches(..) => "Past versions · read only",
        Kind::Sort => "Last saved in BRN",
        Kind::Evidence => "Toggle evidence",
        Kind::Links(_, Some(_)) => "Sources for this answer",
        Kind::Links(..) if app.in_work() => "Documents & evidence",
        Kind::Links(..) if app.page == Page::Sources => "Compared versions",
        Kind::Links(..) if app.page == Page::Chat => "Sources · newest first",
        Kind::Links(..) if app.page == Page::Answer => "Opened notes",
        Kind::Links(..) if app.reader_note().is_some_and(crate::notes::Note::is_email) => {
            "Mail & links"
        }
        Kind::Links(..) => "Links & backlinks",
        Kind::UsedBy(title, _) => title.as_str(),
    }
    .to_owned()
}

fn buttons(frame: &mut Frame, picker: &Picker, targets: &mut Targets, foot: Rect) {
    let count = picker.matches.len();
    let mut actions = vec![];

    if let Kind::Checklist(goal, keys) = &picker.kind {
        if count > 0 {
            actions.push(controls::shortcut(Enter, "Toggle"));
        }
        if !keys.is_empty() || matches!(goal, Selection::Pins) {
            let next = match goal {
                Selection::Sources(_) => "Review",
                Selection::Project(Some(_)) | Selection::Pins => "Save",
                Selection::Project(None) => "Next",
            };
            actions.push(controls::shortcut(F(5), next));
        }
    } else if count > 0 {
        if matches!(picker.kind, Kind::Memories(_)) {
            actions.push(controls::shortcut(F(5), "Forget"));
        }
        if count > 1 {
            actions.push(controls::shortcut(Down, "Next"));
        }
        if picker.link_at(picker.selected).is_none_or(links::available) {
            let action = if matches!(
                picker.kind,
                Kind::Chats {
                    quote_in: Some(_),
                    ..
                }
            ) {
                "Quote"
            } else if matches!(picker.kind, Kind::Matches(..) | Kind::Members) {
                "Open"
            } else {
                "Select"
            };
            actions.push(controls::shortcut(Enter, action));
        }
    }
    actions.push(controls::shortcut(Esc, "Back"));
    frame.render_widget(Clear, foot);
    controls::hints(frame, targets, foot, SKY, actions);
}

fn filter(frame: &mut Frame, picker: &Picker, targets: &mut Targets, inner: Rect) {
    frame.render_widget(Line::from("› ".fg(SKY).bold()), row(inner, 0));
    let mut field = Rect::new(inner.x + 2, inner.y, inner.width - 2, 1);
    if let Kind::Chats { words, .. } = picker.kind
        && (words || picker.filter.text.split_whitespace().nth(1).is_some())
    {
        let action = if words { "Exact phrase" } else { "All words" };
        let button = Rect::new(field.right() - 17, field.y, 17, 1);
        field.width -= 18;
        controls::hints(
            frame,
            targets,
            button,
            SKY,
            [controls::shortcut(F(4), action)],
        );
    }
    let (rows, at, col) = picker.filter.rows(field.width.into());
    let text = &picker.filter.text[rows[at].clone()];
    let value = if picker.filter.text.is_empty() {
        match picker.kind {
            Kind::Commands | Kind::ChatActions => "Find an action or switch with 1–4",
            Kind::ProjectName(_) => "Project name…",
            Kind::Chats { .. } => "Search questions and answers…",
            _ => "Type to filter…",
        }
        .fg(MUTED)
    } else {
        text.fg(INK)
    };
    targets.push((field, Target::Editor(rows[at].start, rows[at].end)));
    frame.render_widget(Line::from(value), field);
    cursor(frame, field.x + col, field.y);
    frame.render_widget(
        Line::from("─".repeat(inner.width.into()).fg(EDGE)),
        row(inner, 1),
    );
}

fn empty(frame: &mut Frame, app: &App, picker: &Picker, inner: Rect) {
    if matches!(&picker.kind, Kind::Links(links, _) if links.is_empty()) {
        let (empty, help) = if app.reader_note().is_some_and(crate::notes::Note::is_email) {
            ("No linked messages yet", "Import a reply to see it here.")
        } else {
            ("No links or backlinks yet", "Use [[key]] or [[key@2]]")
        };
        frame.render_widget(Line::from(empty.fg(INK)), row(inner, 2));
        frame.render_widget(Line::from(help.fg(MUTED)), row(inner, 3));
    } else {
        let empty = match (&picker.kind, picker.filter.text.is_empty()) {
            (Kind::Matches(..), true) if app.page == Page::Chat => {
                "  No matches · Esc to edit search"
            }
            (Kind::Matches(..), true) => "  No matches in past versions",
            (
                Kind::Chats {
                    quote_in: Some(_), ..
                },
                true,
            ) => "  No saved chats in this scope",
            (Kind::Chats { .. }, true) => "  No saved conversations",
            (Kind::Memories(_), true) => "  No automatic memories yet",
            _ => "  No matches",
        };
        frame.render_widget(Line::from(empty.fg(MUTED)), row(inner, 2));
    }
}

fn item(frame: &mut Frame, app: &App, picker: &Picker, index: usize, rect: Rect) {
    let (name, key) = picker.entry(index).unwrap();
    let selected = index == picker.selected;
    if selected {
        frame.render_widget(Block::default().bg(FOCUS), rect);
    }

    if matches!(picker.kind, Kind::Matches(..) | Kind::Memories(_)) {
        let i = picker.matches[index];
        let (key, version) = match &picker.kind {
            Kind::Memories(items) => {
                let m = &items[i];
                (
                    m.key.trim_start_matches("Memory · "),
                    format!("Chat {} · turn {}  ", m.conversation, m.turn),
                )
            }
            Kind::Matches(hits, _) => (hits[i].key.as_str(), format!("v{} ", hits[i].revision)),
            _ => unreachable!(),
        };
        let icon = if selected { "›" } else { " " };
        let title = key_label(key, rect.width, version.len() + 2);
        let heading = Line::from(vec![
            format!("{icon} ").fg(SKY),
            version.fg(MUTED),
            title.bold().fg(INK),
        ]);
        frame.render_widget(heading, row(rect, 0));
        frame.render_widget(
            Line::from(format!("  {}", excerpt(name, rect.width - 2)).fg(INK)),
            row(rect, 1),
        );
        return;
    }
    if let Some(link) = picker.link_at(index) {
        link_row(frame, app, link, selected, rect);
        return;
    }
    let icon = if let Kind::Checklist(goal, keys) = &picker.kind {
        let reply = matches!(goal, Selection::Sources(replies) if replies.contains_key(name));
        match (keys.contains(name), reply) {
            (true, true) => "✓ Reply · ",
            (false, true) => "○ Reply · ",
            (true, false) => "✓ ",
            (false, false) => "○ ",
        }
    } else if matches!(picker.kind, Kind::Evidence) && app.selection().any(|(key, _)| key == name) {
        "◆ "
    } else if selected {
        "› "
    } else {
        "  "
    };
    let Some(key) = key else {
        // A chat excerpt starts near the search hit. Clipping the
        // middle could hide the very words the owner typed.
        let name = if matches!(picker.kind, Kind::Chats { .. }) && !picker.filter.text.is_empty() {
            label(name)
        } else {
            key_label(name, rect.width, Span::raw(icon).width())
        };
        frame.render_widget(Line::from(vec![icon.fg(SKY), name.fg(INK)]), rect);
        return;
    };
    let hotkey = key_hint(app, *key, matches!(picker.kind, Kind::ChatActions));
    let [title, right] = Layout::horizontal([Min(1), Length(hotkey.len() as u16 + 1)]).areas(rect);
    frame.render_widget(Line::from(vec![icon.fg(SKY), label(name).fg(INK)]), title);
    frame.render_widget(Line::from(hotkey.fg(SKY)).right_aligned(), right);
}

fn key_hint(app: &App, key: char, chat: bool) -> String {
    match key {
        'R' if chat && !app.chat.has_quote() => "^R".into(),
        'm' if chat => "F2".into(),
        'M' if chat => "F11".into(),
        '0' if chat => "F10".into(),
        c if chat && c.is_ascii_uppercase() => String::new(),
        c if chat && c.is_ascii_digit() => format!("F{c}"),
        c if chat => format!("^{}", c.to_ascii_uppercase()),
        ' ' => "Space".into(),
        c => c.to_string(),
    }
}

fn link_row(frame: &mut Frame, app: &App, link: &Link, selected: bool, rect: Rect) {
    use crate::notes::Relation;
    let (direction, color) = match link.relation {
        Relation::Reply => ("↳ Reply", MINT),
        Relation::InReplyTo => ("↑ In reply to", SKY),
        Relation::Quoted => ("Quoted", LILAC),
        _ if app.in_work() || app.page == Page::Sources => {
            if link.revision == link.current {
                ("Latest", MINT)
            } else {
                ("Recorded", GOLD)
            }
        }
        Relation::Updated => ("Updated", GOLD),
        Relation::Source if app.page == Page::Chat => ("Cited", MINT),
        _ if matches!(app.page, Page::Answer | Page::Chat) => ("Opened", SKY),
        Relation::Backlink => ("← Backlink", LILAC),
        Relation::Source => ("→ Source", MINT),
        _ => ("→ Link", SKY),
    };
    let (status, ink) = if link.revision == 0 {
        ("Unavailable".to_owned(), GOLD)
    } else if !links::available(link) {
        (format!("v{} unavailable", link.revision), GOLD)
    } else if link.revision < link.current {
        if app.page == Page::Chat && rect.width >= 52 {
            (
                format!("v{} · newer v{}", link.revision, link.current),
                GOLD,
            )
        } else {
            (format!("v{} of {}", link.revision, link.current), GOLD)
        }
    } else {
        (format!("v{}", link.revision), MINT)
    };
    let [left, right] =
        Layout::horizontal([Min(1), Length(Span::raw(&status).width() as u16 + 1)]).areas(rect);
    let direction = format!("{direction}  ").fg(color);
    let name = key_label(&link.key, left.width, 2 + direction.width());
    frame.render_widget(
        Line::from(vec![
            if selected {
                "› ".fg(SKY).bold()
            } else {
                "  ".into()
            },
            direction,
            name.fg(INK),
        ]),
        left,
    );
    frame.render_widget(Line::from(status.fg(ink)).right_aligned(), right);
}
