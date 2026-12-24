use super::super::picker::Selection;
use super::*;
use crate::tui::links;
use crate::tui::writing::Writing;
use ratatui::widgets::{BorderType, Clear};

pub(super) type Targets = Vec<(Rect, Target)>;

pub(super) fn button(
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

// Layout and hit-testing use the same terminal-cell widths.
pub(super) fn hints<'a>(
    frame: &mut Frame,
    targets: &mut Targets,
    area: Rect,
    color: Color,
    actions: impl IntoIterator<Item = (impl Into<String>, &'a str, Target)>,
) {
    let mut x = area.x;
    let mut line = Line::default();
    for (key, name, target) in actions {
        let key = Span::raw(key.into());
        let width = (key.width() + Span::raw(name).width() + 1) as u16;
        if x + width > area.right() {
            continue;
        }
        let tint = match target {
            Target::Key(Char('a' | 'w' | 'E' | 'F' | 'U')) => LILAC,
            Target::Key(Char('S')) => MINT,
            Target::Key(Char('D')) => ROSE,
            _ => color,
        };
        targets.push((Rect::new(x, area.y, width, 1), target));
        line.push_span(key.fg(tint).bold());
        line.push_span(format!(" {name}   ").fg(INK));
        x += width + 3;
    }
    frame.render_widget(line, area);
}

// A button always advertises the same key that clicking it sends.
pub(super) fn shortcut(key: KeyCode, action: &str) -> (String, &str, Target) {
    let name = match key {
        Char(' ') => "Space".into(),
        Enter => "Enter".into(),
        Down => "↓".into(),
        PageUp => "PgUp".into(),
        PageDown => "PgDn".into(),
        _ => key.to_string(),
    };
    (name, action, Target::Key(key))
}

pub(super) fn control(key: char, action: &str) -> (String, &str, Target) {
    (
        format!("^{}", key.to_ascii_uppercase()),
        action,
        Target::Control(key),
    )
}

fn shortcuts(frame: &mut Frame, app: &mut App, area: Rect, items: &[(KeyCode, &str)]) {
    hints(
        frame,
        &mut app.targets,
        area,
        SKY,
        items.iter().map(|&(key, action)| shortcut(key, action)),
    );
}

pub(super) fn editor(frame: &mut Frame, app: &mut App, bar: Rect, caption: String, color: Color) {
    let input = if let Some(review) = &app.review {
        review.input()
    } else if app.chat_editor() {
        &app.chat.draft
    } else {
        &app.input
    };
    let editor = if frame.area().height >= 17 {
        frame.render_widget(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(color)
                .title(format!(" {caption} ").fg(color).bold())
                .bg(RAIL),
            bar,
        );
        inset(bar, 2, 1)
    } else {
        frame.render_widget(Block::default().bg(RAIL), bar);
        frame.render_widget(Line::from(format!(" {caption}").fg(color)), row(bar, 0));
        Rect::new(2, bar.y + 1, bar.width - 4, bar.height - 1)
    };
    let (rows, index, column) = input.visible(editor.width.into(), editor.height.into());
    let height = usize::from(editor.height);
    let top = index
        .saturating_sub(height / 2)
        .min(rows.len().saturating_sub(height));
    for i in 0..editor.height {
        let end = input.text.len();
        let range = rows.get(top + usize::from(i)).cloned().unwrap_or(end..end);
        let rect = row(editor, i);
        frame.render_widget(Line::from(body(&input.text[range.clone()])), rect);
        app.targets
            .push((rect, Target::Editor(range.start, range.end)));
    }
    frame.set_cursor_position((editor.x + column, editor.y + (index - top) as u16));
}

fn article_buttons(frame: &mut Frame, app: &mut App, mode: Prompt, bar: Rect, footer: Rect) {
    let area = row(inset(bar, 2, 0), bar.height / 2);
    let back = (Esc, "Back");
    let scroll = (Down, "Scroll");
    #[cfg(target_os = "macos")]
    if app.confirmation.is_some() {
        shortcuts(frame, app, area, &[(Char('S'), "Apply"), back, scroll]);
        frame.render_widget("Local review  ·  No agent call".fg(MUTED), footer);
        return;
    }
    if mode == Prompt::Details {
        shortcuts(frame, app, area, &[back, scroll, (End, "Bottom")]);
        frame.render_widget("Local history  ·  No agent call".fg(MUTED), footer);
        return;
    }
    let verb = if mode == Prompt::Refresh {
        "Preview"
    } else {
        "Check"
    };
    let send = if mode == Prompt::Refresh && area.width < 48 {
        verb.to_owned()
    } else {
        format!("{verb} with {}", app.agent.name)
    };
    shortcuts(frame, app, area, &[(Enter, &send), (Tab, "Agent"), back]);
    if mode == Prompt::Refresh {
        let mut actions = vec![(Char('o'), "Choose sources")];
        #[cfg(target_os = "macos")]
        if app.original_sources()
            && app
                .note
                .as_ref()
                .is_some_and(crate::knowledge::Update::can_keep_wording)
        {
            actions.push((Char('w'), "Keep wording"));
        }
        shortcuts(frame, app, footer, &actions);
    } else if !app.check.chain.is_empty() {
        let label = if app.check.trace {
            "Direct only"
        } else {
            "Include originals"
        };
        shortcuts(frame, app, footer, &[(Char('t'), label), back, scroll]);
    } else {
        shortcuts(
            frame,
            app,
            footer,
            &[(PageUp, "Up"), (PageDown, "Down"), back],
        );
    }
}

fn form(frame: &mut Frame, app: &mut App, mode: Prompt, bar: Rect, footer: Rect) {
    let submit = |name| shortcut(Enter, name);
    let cancel = shortcut(Esc, "Cancel");
    let pause = shortcut(Esc, "Pause");
    #[cfg(target_os = "macos")]
    let page_label;
    let (caption, actions) = match mode {
        Prompt::Check | Prompt::Refresh | Prompt::Details => {
            return article_buttons(frame, app, mode, bar, footer);
        }
        Prompt::Agent(_) | Prompt::Write(_) => unreachable!("full screen form"),
        #[cfg(target_os = "macos")]
        Prompt::PdfPage(pages) => {
            page_label = format!("PDF page  ·  1–{pages}");
            (page_label.as_str(), vec![submit("Open in Preview"), cancel])
        }
        Prompt::Import => (
            "Import  ·  Paste a path or leave blank for Inbox",
            vec![submit("Import"), cancel],
        ),
        Prompt::Capture => (
            "Capture  ·  Name on first line",
            vec![
                control('s', "Save"),
                pause,
                control('d', "Discard"),
                submit("New line"),
            ],
        ),
        Prompt::Within => ("Find here  ·  Blank clears", vec![submit("Find"), cancel]),
        Prompt::SavedOn => ("Last saved on  ·  YYYY-MM-DD", vec![submit("Find"), cancel]),
        Prompt::Search | Prompt::Words => {
            let (title, switch) = if mode == Prompt::Search {
                ("Exact phrase  ·  Blank lists all notes", "All words")
            } else {
                (
                    "All words  ·  Any order",
                    if footer.width < 42 {
                        "Phrase"
                    } else {
                        "Exact phrase"
                    },
                )
            };
            (
                title,
                vec![
                    submit("Search"),
                    shortcut(Tab, switch),
                    shortcut(Esc, "Back"),
                ],
            )
        }
        Prompt::Create => ("Name your note", vec![submit("Open editor"), cancel]),
        Prompt::Article => ("Name the article", vec![submit("Continue"), cancel]),
        Prompt::Ask => {
            let (title, verb) = if app.article_key.is_some() {
                ("Write article", "Write")
            } else {
                ("Ask", "Send")
            };
            (
                title,
                vec![
                    submit(verb),
                    control('o', "Evidence"),
                    pause,
                    shortcut(Tab, "Agent"),
                    control('n', "New line"),
                ],
            )
        }
    };
    let (caption, color) = if !app.notice.is_empty() {
        (label(&app.notice), GOLD)
    } else {
        (
            caption.to_owned(),
            if mode == Prompt::Ask { LILAC } else { SKY },
        )
    };
    editor(frame, app, bar, caption, color);
    hints(frame, &mut app.targets, footer, color, actions);
}

pub(super) fn dock(frame: &mut Frame, app: &mut App, bar: Rect, footer: Rect) {
    let footer = inset(footer, 1, 0);
    if let Some(mode) = app.prompt {
        app.targets.clear();
        return form(frame, app, mode, bar, footer);
    }
    library_buttons(frame, app, bar);
    library_footer(frame, app, footer);
}

fn library_buttons(frame: &mut Frame, app: &mut App, bar: Rect) {
    // Short notices leave the actions in place, so copying a passage never
    // hides the button for starting a question about it.
    let notice = label(&app.notice);
    let inline = bar.height == 2 || Span::raw(&notice).width() + 4 <= usize::from(bar.width);
    let area = if bar.height == 2 {
        let area = inset(bar, 2, 0);
        frame.render_widget(
            Line::from(excerpt(&notice, area.width).fg(GOLD)),
            row(area, 0),
        );
        row(area, 1)
    } else if bar.height > 2 {
        let mut block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(EDGE)
            .bg(RAIL);
        if inline && !notice.is_empty() {
            block = block.title(format!(" {notice} ").fg(GOLD).bold());
        }
        frame.render_widget(block, bar);
        inset(bar, 2, 1)
    } else {
        inset(bar, 2, 0)
    };
    if !notice.is_empty() && !inline {
        frame.render_widget(
            Paragraph::new(notice).fg(GOLD).wrap(Wrap { trim: false }),
            area,
        );
    } else if app.page == Page::Linked {
        let origin = match app.trail.as_slice() {
            trail if app.work.depth == Some(trail.len().saturating_sub(1)) => "My work",
            [visit] if visit.from == Page::Chat && app.chat.catchup.is_some() => "Catch up",
            [visit] if visit.from == Page::Chat => "chat",
            [visit] if visit.from == Page::Answer => "answer",
            [visit] if visit.from == Page::Sources => "sources",
            [visit] if visit.from == Page::Note && app.query.is_some() => "search",
            [.., previous, _] => &previous.link.key,
            _ => app.key().unwrap_or_default(),
        };
        let back = format!("Back to {}", label(origin));
        let back = if Span::raw(&back).width() + 14 > area.width.into() {
            "Back"
        } else {
            &back
        };
        let mut actions = vec![(Esc, back)];
        if app.can_compare() {
            actions.push((Char('C'), "Compare"));
        }
        actions.push((Char('/'), "Find here"));
        if app.work.depth.is_none() && app.reader_note().is_some_and(|n| n.work_status.is_some()) {
            actions.push((Char('e'), "View task"));
        } else if app.work.depth.is_none() {
            if app.edit_from_link() {
                actions.push((Char('e'), "Edit"));
            }
            actions.push((Char('T'), "Tasks"));
        }
        shortcuts(frame, app, area, &actions);
    } else if app.page == Page::History {
        let mut actions = vec![(Char('['), "Older"), (Char(']'), "Newer")];
        if app.can_compare() {
            actions.push((Char('C'), "Compare"));
        }
        actions.push((Char('1'), "Current note"));
        shortcuts(frame, app, area, &actions);
    } else if app.page == Page::Sources {
        let mut actions = vec![];
        if app.changed()
            && app
                .note
                .as_ref()
                .is_some_and(|n| n.editable() && !n.is_article)
        {
            actions.push((Char('r'), "Revise"));
        }
        if app.note.as_ref().is_some_and(|n| !n.inputs.is_empty()) {
            actions.push((Char('l'), "Browse evidence"));
        }
        if app.changed() {
            actions.push((
                Char('f'),
                if app.full_sources {
                    "Changes only"
                } else {
                    "Full sources"
                },
            ));
        }
        actions.push((Esc, "Back"));
        shortcuts(frame, app, area, &actions);
    } else if app.page == Page::Answer {
        let mut actions = vec![];
        if app.pending.is_some() {
            actions.push((Esc, "Browse notes"));
        } else if app.reviewing_article() {
            actions.extend([
                (Char('S'), "Apply"),
                (Char('D'), "Discard"),
                (Char('y'), "Copy draft"),
            ]);
        } else {
            if app.response.as_ref().is_some_and(|r| r.follow_up.is_some()) {
                actions.push((Char('f'), "Follow up"));
            }
            if app.editable_request().is_some() {
                actions.push((Char('E'), "Edit request"));
            }
            if app.copy_body().is_some() {
                actions.push((Char('y'), "Copy answer"));
            }
            if app.editable_request().is_none() && app.selection().next().is_some() {
                actions.push((Char('a'), "Ask"));
            }
            actions.push((Char('A'), "Agent settings"));
        }
        shortcuts(frame, app, area, &actions);
    } else if app.reading && app.page != Page::Note {
        shortcuts(
            frame,
            app,
            area,
            &[(PageUp, "Page up"), (PageDown, "Page down"), (Esc, "Back")],
        );
    } else if app.find.hits > 1 && app.page == Page::Note {
        let mut items = if area.width < 55 {
            vec![(Char('['), "Previous"), (Char(']'), "Next")]
        } else {
            vec![(Char('['), "Previous match"), (Char(']'), "Next match")]
        };
        if app.can_search_past() {
            items.push((Char('z'), "By date"));
        }
        items.push((Enter, "Switch focus"));
        shortcuts(frame, app, area, &items);
    } else {
        let mut items = vec![];
        if app.can_search_past() {
            items.push((Char('z'), "By date"));
        }
        let ask = if app.pending.is_some() {
            "View answer".to_owned()
        } else if app.marked.is_empty() {
            format!("Ask {}", app.agent.name)
        } else {
            format!("Ask {} · {}", app.agent.name, app.marked.len())
        };
        if app.selection().next().is_some() {
            items.push((Char('a'), ask.as_str()));
        }
        if app.note.as_ref().is_some_and(|note| note.editable()) {
            items.push((Char('e'), "Edit"));
        }
        if app.can_compare() {
            items.push((Char('C'), "Compare"));
        }
        items.push((
            Char('c'),
            if app.draft.text.is_empty() {
                "Capture"
            } else {
                "Resume draft"
            },
        ));
        if cfg!(target_os = "macos") && app.note.as_ref().is_some_and(|n| n.pdf.is_some()) {
            items.push((Char('v'), "View PDF"));
        } else {
            items.push((Char('i'), "Import"));
        }
        if app.note.as_ref().is_some_and(|n| n.work_status.is_some()) {
            items.push((Char('e'), "View task"));
            items.push((Char(' '), "Mark"));
        } else if app.note.is_some() {
            items.extend([(Char(' '), "Mark"), (Char('w'), "Write article")]);
        }
        shortcuts(frame, app, area, &items);
    }
}

fn library_footer(frame: &mut Frame, app: &mut App, area: Rect) {
    let mut keys = Vec::new();
    let mail = app
        .reader_note()
        .is_some_and(|n| n.is_email() || !n.later_replies.is_empty());
    let mut links = [(Char('l'), "Links"), (Char('L'), "Used by")].into_iter();
    if mail {
        keys.push((Char('l'), "Replies"));
        links.next();
    }
    if app.page == Page::History {
        keys.push((Char('/'), "Find here"));
        if app.active_find().hits > 1 {
            keys.extend([(Char('.'), "Next"), (Char(','), "Prev")]);
        }
    }
    if app.pdf_pages().is_some() {
        keys.push((Char('p'), "PDF page"));
    }
    if app.can_refresh() {
        keys.push((Char('U'), "Update article"));
    }
    if app.attention > 0 && matches!(app.page, Page::Note | Page::Sources) {
        keys.push((Char('K'), "Updates"));
    }
    if app.visible_article().is_some() {
        if cfg!(target_os = "macos") && app.pending.is_none() {
            keys.push((Char('F'), "Check facts"));
        }
        keys.push((Char('d'), "Writing details"));
    }
    let help = [(Char('?'), "Help"), (Char('q'), "Quit")];
    let scroll = (Down, "Scroll");
    let back = (Esc, "Back");
    if app.page == Page::Linked {
        keys.extend(links);
        if app
            .trail
            .last()
            .is_some_and(|v| v.link.current > v.link.revision)
        {
            keys.push((Char('N'), "Newest"));
        }
        if app.find.hits > 1 {
            keys.extend([(Char(']'), "Next"), (Char('['), "Prev")]);
        }
        let start = if app.work.depth.is_some() {
            "My work"
        } else {
            "Start"
        };
        keys.extend([scroll, (Char('1'), start), (Char('m'), "Markdown")]);
        if app.work.depth.is_none() {
            keys.extend([(Char('@'), "Open"), (Char('q'), "Quit")]);
        }
    } else if app.page == Page::History {
        keys.push(back);
        keys.extend(links);
    } else if app.reading {
        keys.extend([scroll, back]);
        if app.reader_note().is_some() {
            keys.extend(links);
        } else if app.page == Page::Answer && !app.opened.is_empty() {
            keys.push((Char('l'), "Opened"));
        }
        keys.push((Char('b'), "Sidebar"));
        keys.extend(help);
    } else if app.try_words() {
        keys.extend([
            (Tab, "Try all words"),
            (Char('H'), "Past versions"),
            (Char('/'), "Find"),
            back,
        ]);
    } else {
        let filtered = app.query.is_some();
        if filtered {
            keys.push((Esc, "Clear search"));
            if app.can_search_past() {
                keys.push((Char('H'), "Past versions"));
            }
            keys.push((Char('/'), "Find"));
        } else {
            keys.extend([
                (Char('Q'), "Ask BRN"),
                (Char('@'), "Open"),
                (Char('/'), "Search"),
            ]);
        }
        if app.reader_note().is_some() {
            keys.extend(links);
        }
        if filtered {
            keys.push((Enter, "Read"));
        }
        keys.extend(help);
        if !filtered {
            keys.extend([(Enter, "Read"), (Char('b'), "Sidebar")]);
        }
    }
    shortcuts(frame, app, area, &keys);
}

pub(super) fn picker(frame: &mut Frame, app: &mut App, area: Rect) {
    let picker = app.picker.as_ref().unwrap();
    let popup = if area.width < 52 || area.height < 13 {
        area
    } else {
        let width = (area.width - 4).min(68);
        let height = (area.height - 2).min(16);
        Rect::new(
            (area.width - width) / 2,
            (area.height - height) / 3,
            width,
            height,
        )
    };
    app.targets.clear();
    let caption = match picker.kind {
        Kind::Commands => "Library actions",
        Kind::ChatActions => "Conversation",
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
        Kind::WorkVersion(_) => "Version covered",
        Kind::Saves(..) => "Saves · local time",
        Kind::Changes => "Find a change",
        Kind::Updates(_) => "Review updates · ready first",
        Kind::FindWork(_) => "Find work",
        Kind::Passages { .. } => "Choose a passage",
        Kind::Suggestions(_) => "Review a suggestion",
        Kind::Scope(_) => "Scope · changing starts fresh",
        Kind::Members => "Notes in scope · Open to read",
        Kind::Checklist(Selection::Sources(_), _) => "Choose sources",
        Kind::Checklist(Selection::Project(_), _) => "Choose notes",
        Kind::Checklist(Selection::Pins, _) => "Library pins",
        Kind::ProjectName(_) => "Name this project",
        Kind::ForgetProject(_) => "Forget project?",
        Kind::Open => "Open note",
        Kind::Effort => "Choose effort",
        Kind::Matches(..) if app.page == Page::Chat => "Matching notes · Open to read",
        Kind::Matches(..) => "Past versions · read only",
        Kind::Sort => "Last saved in BRN",
        Kind::Evidence => "Toggle evidence",
        Kind::Links(_) if app.in_work() => "Documents & evidence",
        Kind::Links(_) if app.page == Page::Sources => "Compared versions",
        Kind::Links(_) if app.page == Page::Chat => "Sources · newest first",
        Kind::Links(_) if app.page == Page::Answer => "Opened notes",
        Kind::Links(_) if app.reader_note().is_some_and(crate::notes::Note::is_email) => {
            "Mail & links"
        }
        Kind::Links(_) => "Links & backlinks",
        Kind::UsedBy(ref title, _) => title,
    };
    let count = picker.matches.len();
    let empty_links = matches!(&picker.kind, Kind::Links(links) if links.is_empty());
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
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(SKY)
        .bg(RAIL)
        .title(format!(" {caption} ").bold().fg(SKY))
        .title(Line::from(format!(" {badge} ").fg(MUTED)).right_aligned());
    frame.render_widget(Clear, popup);
    frame.render_widget(block, popup);
    let inner = inset(popup, 2, 1);
    let foot = Rect::new(inner.x, popup.bottom() - 1, inner.width, 1);
    let mut actions = vec![];
    let quoting = matches!(
        picker.kind,
        Kind::Chats {
            quote_in: Some(_),
            ..
        }
    );
    if let Kind::Checklist(goal, keys) = &picker.kind {
        if count > 0 {
            actions.push(("Enter", "Toggle", Target::Key(Enter)));
        }
        if !keys.is_empty() || matches!(goal, Selection::Pins) {
            let next = match goal {
                Selection::Sources(_) => "Review",
                Selection::Project(Some(_)) | Selection::Pins => "Save",
                Selection::Project(None) => "Next",
            };
            actions.push(("F5", next, Target::Key(F(5))));
        }
    } else if count > 0 {
        if count > 1 {
            actions.push(("↓", "Next", Target::Key(Down)));
        }
        if picker.link_at(picker.selected).is_none_or(links::available) {
            let action = if quoting { "Quote" } else { "Select" };
            actions.push(("Enter", action, Target::Key(Enter)));
        }
    }
    actions.push(("Esc", "Back", Target::Key(Esc)));
    frame.render_widget(Clear, foot);
    hints(frame, &mut app.targets, foot, SKY, actions);
    frame.render_widget(Line::from("› ".fg(SKY).bold()), row(inner, 0));
    let field = Rect::new(inner.x + 2, inner.y, inner.width - 2, 1);
    let (rows, at, col) = picker.filter.rows(field.width.into());
    let text = &picker.filter.text[rows[at].clone()];
    let value = if picker.filter.text.is_empty() && matches!(picker.kind, Kind::ProjectName(_)) {
        "Project name…".fg(MUTED)
    } else if picker.filter.text.is_empty() && matches!(picker.kind, Kind::Chats { .. }) {
        "Search questions and answers…".fg(MUTED)
    } else if picker.filter.text.is_empty() {
        "Type to filter…".fg(MUTED)
    } else {
        text.fg(INK)
    };
    app.targets
        .push((field, Target::Editor(rows[at].start, rows[at].end)));
    frame.render_widget(Line::from(value), field);
    frame.set_cursor_position((field.x + col, field.y));
    frame.render_widget(
        Line::from("─".repeat(inner.width.into()).fg(EDGE)),
        row(inner, 1),
    );
    let rows = if matches!(picker.kind, Kind::Matches(..)) {
        2
    } else {
        1
    };
    let visible = usize::from((inner.height - 2) / rows);
    let offset = (picker.selected + 1).saturating_sub(visible);
    if empty_links {
        let (empty, help) = if app.reader_note().is_some_and(crate::notes::Note::is_email) {
            ("No linked messages yet", "Import a reply to see it here.")
        } else {
            ("No links or backlinks yet", "Use [[key]] or [[key@2]]")
        };
        frame.render_widget(Line::from(empty.fg(INK)), row(inner, 2));
        frame.render_widget(Line::from(help.fg(MUTED)), row(inner, 3));
    } else if count == 0 {
        let empty = if matches!(picker.kind, Kind::Matches(..))
            && app.page == Page::Chat
            && picker.filter.text.is_empty()
        {
            "  No matches · Esc to edit search"
        } else if matches!(picker.kind, Kind::Matches(..)) && picker.filter.text.is_empty() {
            "  No matches in past versions"
        } else if quoting && picker.filter.text.is_empty() {
            "  No saved chats in this scope"
        } else if matches!(picker.kind, Kind::Chats { .. }) && picker.filter.text.is_empty() {
            "  No saved conversations"
        } else {
            "  No matches"
        };
        frame.render_widget(Line::from(empty.fg(MUTED)), row(inner, 2));
    }
    for index in offset..count.min(offset + visible) {
        let mut rect = row(inner, 2 + (index - offset) as u16 * rows);
        rect.height = rows;
        let (name, key) = picker.entry(index).unwrap();
        let selected = index == picker.selected;
        if selected {
            frame.render_widget(Block::default().bg(FOCUS), rect);
        }
        app.targets.push((rect, Target::Choice(index)));
        if let Kind::Matches(hits, _) = &picker.kind {
            let hit = &hits[picker.matches[index]];
            let icon = if selected { "›" } else { " " };
            let version = format!("v{} ", hit.revision);
            let title = key_label(&hit.key, rect.width, version.len() + 2);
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
            continue;
        }
        if let Some(link) = picker.link_at(index) {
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
                (format!("v{} of {}", link.revision, link.current), MUTED)
            } else {
                (format!("v{}", link.revision), MINT)
            };
            let [left, right] =
                Layout::horizontal([Min(1), Length(status.len() as u16 + 1)]).areas(rect);
            let direction = format!("{direction}  ").fg(color);
            let name = key_label(name, left.width, 2 + direction.width());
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
            continue;
        }
        let icon = if let Kind::Checklist(goal, keys) = &picker.kind {
            let reply = matches!(goal, Selection::Sources(replies) if replies.contains_key(name));
            match (keys.contains(name), reply) {
                (true, true) => "✓ Reply · ",
                (false, true) => "○ Reply · ",
                (true, false) => "✓ ",
                (false, false) => "○ ",
            }
        } else if matches!(picker.kind, Kind::Evidence)
            && app.selection().any(|(key, _)| key == name)
        {
            "◆ "
        } else if selected {
            "› "
        } else {
            "  "
        };
        let Some(key) = key else {
            // A chat excerpt starts near the search hit. Clipping the
            // middle could hide the very words the owner typed.
            let name =
                if matches!(picker.kind, Kind::Chats { .. }) && !picker.filter.text.is_empty() {
                    label(name)
                } else {
                    key_label(name, rect.width, Span::raw(icon).width())
                };
            frame.render_widget(Line::from(vec![icon.fg(SKY), name.fg(INK)]), rect);
            continue;
        };
        let hotkey = match key {
            'm' if matches!(picker.kind, Kind::ChatActions) => "F2".into(),
            '0' if matches!(picker.kind, Kind::ChatActions) => "F10".into(),
            c if matches!(picker.kind, Kind::ChatActions) && c.is_ascii_uppercase() => {
                String::new()
            }
            c if matches!(picker.kind, Kind::ChatActions) && c.is_ascii_digit() => format!("F{c}"),
            c if matches!(picker.kind, Kind::ChatActions) => format!("^{}", c.to_ascii_uppercase()),
            ' ' => "Space".to_owned(),
            c => c.to_string(),
        };
        let [title, right] =
            Layout::horizontal([Min(1), Length(hotkey.len() as u16 + 1)]).areas(rect);
        frame.render_widget(Line::from(vec![icon.fg(SKY), label(name).fg(INK)]), title);
        frame.render_widget(Line::from(hotkey.fg(SKY)).right_aligned(), right);
    }
}

pub(super) fn writing(frame: &mut Frame, app: &mut App, area: Rect, mode: Writing) {
    let [header, hint, field, message, footer] = Layout::vertical([
        Length(1),
        Length(1),
        Min(3),
        Length(if app.notice.is_empty() { 1 } else { 2 }),
        Length(1),
    ])
    .areas(area);
    let editing = mode == Writing::Edit;
    let title = if editing && app.changed() {
        "Revise note"
    } else if editing {
        "Edit note"
    } else if mode == Writing::Copy {
        "New copy · original stays unchanged"
    } else if mode == Writing::First {
        "Create your first note"
    } else if mode == Writing::Words {
        "My words · New library note"
    } else if app.chat.history.temporary {
        "Keep in library · temporary chat"
    } else {
        "Keep answer as an article"
    };
    frame.render_widget(Line::from(format!(" {title}").fg(INK).bold()), header);
    let tip = if editing && app.changed() {
        " Save will use the reviewed sources"
    } else if editing {
        " Ctrl+S saves a new version"
    } else {
        " Name on line 1 · edit the text below"
    };
    frame.render_widget(Line::from(tip.fg(SKY)), hint);
    let description = if !app.notice.is_empty() {
        label(&app.notice)
    } else if editing {
        "The previous version stays in History.".into()
    } else if let Writing::Answer(index) = mode {
        let source = &app.chat.history.turns[index];
        if source.comparison.is_some() {
            "Citing an earlier version saves the quoted lines too.".to_owned()
        } else if app.chat.history.temporary {
            "Only this article will be saved.".to_owned()
        } else {
            format!(
                "{} · Only the sources you cite will be linked.",
                label(&source.agent)
            )
        }
    } else if matches!(mode, Writing::First | Writing::Words) {
        "Pin to suggest it in Library questions.".into()
    } else {
        "Only this note will be saved locally.".into()
    };
    frame.render_widget(
        Paragraph::new(description)
            .fg(if app.notice.is_empty() { MUTED } else { GOLD })
            .wrap(Wrap { trim: true }),
        inset(message, 1, 0),
    );
    app.page_size = field.height.saturating_sub(2);
    let name = match mode {
        Writing::Answer(_) => "New article name",
        Writing::Words | Writing::First | Writing::Copy => "New note name",
        Writing::Edit => app.key().unwrap_or_default(),
    };
    editor(frame, app, field, label(name), SKY);
    let mut button = button_row(frame, &mut app.targets, footer, 1);
    button(" ^S Save ", Target::Control('s'), MINT);
    button("Esc Cancel", Target::Key(Esc), SKY);
    if editing {
        button("F5 Save copy", Target::Key(F(5)), SKY);
    } else if matches!(mode, Writing::First | Writing::Words) {
        button("F5 Save & pin", Target::Key(F(5)), SKY);
    } else {
        button("Enter New line", Target::Key(Enter), MUTED);
    }
}
