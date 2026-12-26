use super::*;
use crate::tui::writing::Writing;
use ratatui::widgets::BorderType;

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
        } else if color == FOCUS {
            text.fg(INK).bg(FOCUS).bold()
        } else {
            text.fg(color).bg(BUTTON).bold()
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
        line.push_span(key.fg(tint).bg(BUTTON).bold());
        line.push_span(format!(" {name}").fg(INK).bg(BUTTON));
        line.push_span("   ");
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
    input_rows(frame, &mut app.targets, input, editor, true);
}

pub(super) fn input_rows(
    frame: &mut Frame,
    targets: &mut Targets,
    input: &crate::tui::Input,
    editor: Rect,
    focused: bool,
) {
    field_rows(frame, targets, input, editor, focused, 0..input.text.len());
}

fn field_rows(
    frame: &mut Frame,
    targets: &mut Targets,
    input: &crate::tui::Input,
    editor: Rect,
    focused: bool,
    field: std::ops::Range<usize>,
) {
    let (rows, index, column) =
        input.visible_in(editor.width.into(), editor.height.into(), field.clone());
    let height = usize::from(editor.height);
    let top = index
        .saturating_sub(height / 2)
        .min(rows.len().saturating_sub(height));
    for i in 0..editor.height {
        let end = field.end;
        let range = rows.get(top + usize::from(i)).cloned().unwrap_or(end..end);
        let rect = row(editor, i);
        frame.render_widget(Line::from(body(&input.text[range.clone()])), rect);
        targets.push((rect, Target::Editor(range.start, range.end)));
    }
    if focused {
        cursor(frame, editor.x + column, editor.y + (index - top) as u16);
    }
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
    shortcuts(frame, app, area, &[(Enter, &send), (F(1), "Agent"), back]);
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
        Prompt::Within => ("Find here  ·  Blank clears", vec![submit("Find"), cancel]),
        Prompt::SavedOn => ("Last saved on  ·  YYYY-MM-DD", vec![submit("Find"), cancel]),
        Prompt::Search | Prompt::Words => {
            let (title, switch) = if mode == Prompt::Search {
                let caption = if app.page == Page::Chat {
                    "Exact phrase"
                } else {
                    "Exact phrase  ·  Blank lists all notes"
                };
                (caption, "All words")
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
        Prompt::Article => (
            "Name the article · Cites selected notes",
            vec![submit("Continue"), cancel],
        ),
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
                    shortcut(F(1), "Agent"),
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
        if app.can_quote_passage() {
            actions.push((Char('J'), "Quote passage"));
        }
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
        if app.can_quote_passage() {
            items.push((Char('J'), "Quote passage"));
        }
        if app.can_search_past() {
            items.push((Char('z'), "By date"));
        }
        items.push((Enter, "Switch focus"));
        shortcuts(frame, app, area, &items);
    } else {
        let mut items = vec![];
        if app.can_quote_passage() {
            items.push((Char('J'), "Quote passage"));
        }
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
                "New note"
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
        if app.page == Page::Note && app.note.is_some() {
            keys.push((Char('f'), "Find here"));
            if app.find.hits > 1 {
                keys.extend([(Char(']'), "Next"), (Char('['), "Prev")]);
            }
        }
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

pub(super) fn writing(frame: &mut Frame, app: &mut App, area: Rect, mode: Writing) {
    let editing = mode == Writing::Edit;
    let article =
        matches!(mode, Writing::Answer(_)) || (editing && app.visible_article().is_some());
    let title = match mode {
        Writing::Edit if article => "Edit article",
        Writing::Edit if app.changed() => "Revise note",
        Writing::Edit => "Edit note",
        Writing::First => "Create your first note",
        Writing::Capture => "New note",
        Writing::Words => "New note from my words",
        Writing::Answer(_) => "Keep answer as an article",
        Writing::Copy => "New copy · original stays unchanged",
    };
    let tip = if editing && app.changed() {
        "Save will use the reviewed sources"
    } else if editing {
        if area.width < 62 {
            "Ctrl+S saves a new version"
        } else {
            "Ctrl+S saves a new version · History keeps previous versions"
        }
    } else if article {
        "Articles track the sources you cite."
    } else {
        "A note keeps your own words in Library."
    };
    let description = if !app.notice.is_empty() {
        label(&app.notice)
    } else if editing {
        let dirty = app.note.as_ref().is_some_and(|n| n.text != app.input.text);
        let state = if dirty {
            "Unsaved changes"
        } else {
            "Unchanged"
        };
        let (line, col) = app.input.position();
        format!("{state}  ·  Line {line}  ·  Col {col}")
    } else if let Writing::Answer(index) = mode {
        let source = &app.chat.history.turns[index];
        if source.comparison.is_some() {
            "Citing an earlier version saves the quoted lines too.".to_owned()
        } else if app.chat.history.temporary {
            "Only this article will be saved.".to_owned()
        } else {
            "Keep citations like [[Note@1]] to link sources.".into()
        }
    } else if app.input.in_title() {
        "Enter to write · Tab switches fields".into()
    } else {
        "Tab changes fields · Enter adds a line".into()
    };
    let rows = if app.notice.is_empty() { 1 } else { 2 };
    let [header, hint, name, field, message, footer] = Layout::vertical([
        Length(1),
        Length(u16::from(area.height >= 10 + rows - 1)),
        Length(if editing { 0 } else { 3 }),
        Min(3),
        Length(rows),
        Length(1),
    ])
    .areas(area);
    frame.render_widget(
        Line::from(format!("  {title}").fg(INK).bold()).bg(RAIL),
        header,
    );
    frame.render_widget(Line::from(format!("  {tip}").fg(MUTED)), hint);
    frame.render_widget(
        Paragraph::new(description)
            .fg(if app.notice.is_empty() { MUTED } else { GOLD })
            .wrap(Wrap { trim: true }),
        inset(message, 1, 0),
    );
    let input = &app.input;
    let titled = !editing && input.in_title();
    let mut start = 0;
    if !editing {
        let end = input.text.find('\n').unwrap_or(input.text.len());
        start = (end + 1).min(input.text.len());
        frame.render_widget(
            panel("Title")
                .bg(RAIL)
                .border_style(if titled { MINT } else { EDGE }),
            name,
        );
        let inner = inset(name, 2, 1);
        if end == 0 {
            frame.render_widget(" Give it a name…".fg(MUTED), inner);
        }
        field_rows(frame, &mut app.targets, input, inner, titled, 0..end);
    }
    let caption = if editing {
        key_label(app.key().unwrap_or_default(), field.width, 8)
    } else {
        "Body".to_string()
    };
    frame.render_widget(
        panel(&caption)
            .bg(RAIL)
            .border_style(if titled { EDGE } else { MINT }),
        field,
    );
    let inner = inset(field, 2, 1);
    app.page_size = inner.height;
    if input.text.len() == start {
        frame.render_widget(" Write or paste here…".fg(MUTED), row(inner, 0));
    } else {
        app.targets.push((inner, Target::Reader));
    }
    if !editing && !input.text.contains('\n') {
        app.targets.push((inner, Target::Key(Tab)));
    } else {
        field_rows(
            frame,
            &mut app.targets,
            input,
            inner,
            !titled,
            start..input.text.len(),
        );
    }
    let mut button = button_row(frame, &mut app.targets, footer, 1);
    button(" ^S Save ", Target::Control('s'), MINT);
    if mode == Writing::Capture {
        button("Esc Pause", Target::Key(Esc), SKY);
        button("^D Discard", Target::Control('d'), ROSE);
    } else {
        button("Esc Cancel", Target::Key(Esc), SKY);
        if editing {
            button("F5 Save copy", Target::Key(F(5)), SKY);
        } else if matches!(mode, Writing::First | Writing::Words) {
            button("F5 Save & pin", Target::Key(F(5)), SKY);
        }
    }
    if !editing {
        button(
            if titled { "Tab Body" } else { "Tab Title" },
            Target::Key(Tab),
            SKY,
        );
    }
}
