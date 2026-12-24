use super::super::picker::Selection;
use super::*;
use crate::tui::links;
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
    actions: impl IntoIterator<Item = (&'a str, &'a str, Target)>,
) {
    let mut line = Line::default();
    for (key, name, target) in actions {
        let width = (Span::raw(key).width() + Span::raw(name).width() + 1) as u16;
        let x = area.x + line.width() as u16;
        if x + width > area.right() {
            continue;
        }
        targets.push((Rect::new(x, area.y, width, 1), target));
        line.push_span(key.fg(color).bold());
        line.push_span(format!(" {name}   ").fg(INK));
    }
    frame.render_widget(line, area);
}

fn shortcuts(frame: &mut Frame, app: &mut App, area: Rect, items: &[(KeyCode, &str, &str)]) {
    let footer = area.bottom() == frame.area().bottom();
    let mut x = area.x;
    let page = (footer && app.pdf_pages().is_some()).then_some((Char('p'), "p", "PDF page"));
    let article = footer && app.prompt.is_none() && app.visible_article().is_some();
    let check = (article && cfg!(target_os = "macos") && app.pending.is_none()).then_some((
        Char('F'),
        "F",
        "Check facts",
    ));
    let details = article.then_some((Char('d'), "d", "Writing details"));
    let updates = (footer
        && app.attention > 0
        && app.prompt.is_none()
        && matches!(app.page, Page::Note | Page::Sources))
    .then_some((Char('K'), "K", "Updates"));
    let update = (article && app.can_refresh()).then_some((Char('U'), "U", "Update article"));
    let history = footer && app.page == Page::History && app.prompt.is_none();
    let find = history.then_some((Char('/'), "/", "Find here"));
    let matches = history && app.active_find().hits > 1;
    for (key, name, action) in find
        .into_iter()
        .chain(matches.then_some((Char('.'), ".", "Next")))
        .chain(matches.then_some((Char(','), ",", "Prev")))
        .chain(page)
        .chain(update)
        .chain(updates)
        .chain(check)
        .chain(details)
        .chain(items.iter().copied())
    {
        let action = match key {
            Char('l') if app.page == Page::Answer && !app.opened.is_empty() => "Opened",
            Char('l')
                if !footer
                    && app.page == Page::Sources
                    && app.note.as_ref().is_some_and(|n| !n.inputs.is_empty()) =>
            {
                "Browse evidence"
            }
            Char('l' | 'L') if app.reader_note().is_none() => continue,
            _ => action,
        };
        let width = (Span::raw(name).width() + Span::raw(action).width() + 1) as u16;
        if x + width > area.right() {
            continue;
        }
        let rect = Rect::new(x, area.y, width, 1);
        let color = match key {
            Char('a' | 'w' | 'E' | 'F' | 'U') => LILAC,
            Char('S') => MINT,
            Char('D') => ROSE,
            _ => SKY,
        };
        frame.render_widget(
            Line::from(vec![
                name.fg(color).bold(),
                " ".into(),
                action.fg(if footer { MUTED } else { INK }),
            ]),
            rect,
        );
        app.targets.push((rect, Target::Key(key)));
        x += width + 3;
    }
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
    let top = (index + 1).saturating_sub(editor.height.into());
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

pub(super) fn dock(frame: &mut Frame, app: &mut App, bar: Rect, footer: Rect) {
    let footer = inset(footer, 1, 0);
    if let Some(mode) = app.prompt {
        app.targets.clear();
        #[cfg(target_os = "macos")]
        let page_label;
        let (caption, hints) = match mode {
            Prompt::Agent(_) => unreachable!("setup has its own form"),
            Prompt::Check | Prompt::Refresh | Prompt::Details => {
                let area = inset(bar, 2, 0);
                #[cfg(target_os = "macos")]
                if app.confirmation.is_some() {
                    shortcuts(
                        frame,
                        app,
                        row(area, area.height / 2),
                        &[
                            (Char('S'), "S", "Apply"),
                            (Esc, "Esc", "Back"),
                            (Down, "↓", "Scroll"),
                        ],
                    );
                    frame.render_widget(
                        Line::from("Local review  ·  No agent call".fg(MUTED)),
                        footer,
                    );
                    return;
                }
                if mode != Prompt::Details {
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
                    shortcuts(
                        frame,
                        app,
                        row(area, area.height / 2),
                        &[
                            (Enter, "Enter", &send),
                            (Tab, "Tab", "Agent"),
                            (Esc, "Esc", "Back"),
                        ],
                    );
                } else {
                    shortcuts(
                        frame,
                        app,
                        row(area, area.height / 2),
                        &[
                            (Esc, "Esc", "Back"),
                            (Down, "↓", "Scroll"),
                            (End, "End", "Bottom"),
                        ],
                    );
                }
                if mode == Prompt::Check && !app.check.chain.is_empty() {
                    let label = if app.check.trace {
                        "Direct only"
                    } else {
                        "Include originals"
                    };
                    shortcuts(
                        frame,
                        app,
                        footer,
                        &[
                            (Char('t'), "t", label),
                            (Esc, "Esc", "Back"),
                            (Down, "↓", "Scroll"),
                        ],
                    );
                    return;
                }
                #[cfg(target_os = "macos")]
                if mode == Prompt::Refresh {
                    let mut actions = vec![(Char('o'), "o", "Choose sources")];
                    if app.original_sources()
                        && app
                            .note
                            .as_ref()
                            .is_some_and(crate::knowledge::Update::can_keep_wording)
                    {
                        actions.push((Char('w'), "w", "Keep wording"));
                    }
                    shortcuts(frame, app, footer, &actions);
                    return;
                }
                let hint = if mode == Prompt::Refresh {
                    "Esc Cancel   ·   Review before saving"
                } else if mode == Prompt::Check {
                    "Esc Cancel   ·   PgUp/Dn Review evidence"
                } else {
                    "Local history   ·   No agent call"
                };
                frame.render_widget(Line::from(hint.fg(MUTED)), footer);
                return;
            }
            #[cfg(target_os = "macos")]
            Prompt::PdfPage(pages) => {
                page_label = format!("PDF page  ·  1–{pages}");
                (page_label.as_str(), "Enter Open in Preview   Esc Cancel")
            }
            Prompt::Import => (
                "Import  ·  Paste a path or leave blank for Inbox",
                "Enter Import   Esc Cancel",
            ),
            Prompt::Capture => (
                "Capture  ·  Name on first line",
                "^S Save   Esc Pause   ^D Discard   Enter New line",
            ),
            Prompt::Within => ("Find here  ·  Blank clears", "Enter Find   Esc Cancel"),
            Prompt::Search => (
                "Exact phrase  ·  Blank lists all notes",
                "Enter Search   Tab All words   Esc Back",
            ),
            Prompt::Words => (
                "All words  ·  Any order",
                "Enter Search   Tab Exact phrase   Esc Back",
            ),
            Prompt::Create => ("Name your note", "Enter Open editor   Esc Cancel"),
            Prompt::Article => ("Name the article", "Enter Continue   Esc Cancel"),
            Prompt::Ask if app.article_key.is_some() => (
                "Write article",
                "Enter Write   Tab Agent   ^O Evidence   Esc Pause   ^N New line",
            ),
            Prompt::Ask => (
                "Ask",
                "Enter Send   Tab Agent   ^O Evidence   Esc Pause   ^N New line",
            ),
        };
        let color = if !app.notice.is_empty() {
            GOLD
        } else if mode == Prompt::Ask {
            LILAC
        } else {
            SKY
        };
        let caption = if app.notice.is_empty() {
            caption.to_owned()
        } else {
            label(&app.notice)
        };
        editor(frame, app, bar, caption, color);
        let actions = hints.split("   ").filter_map(|pair| {
            let (key, action) = pair.split_once(' ')?;
            let target = match key {
                "Enter" => Target::Key(Enter),
                "Tab" => Target::Key(Tab),
                "Esc" => Target::Key(Esc),
                _ => Target::Control(key.strip_prefix('^')?.chars().next()?.to_ascii_lowercase()),
            };
            Some((key, action, target))
        });
        self::hints(frame, &mut app.targets, footer, color, actions);
        return;
    }
    // Short notices leave the actions in place, so copying a passage never
    // hides the button for starting a question about it.
    let notice = label(&app.notice);
    let inline = bar.height > 1 && Span::raw(&notice).width() + 4 <= usize::from(bar.width);
    if bar.height > 1 {
        let mut block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(EDGE)
            .bg(RAIL);
        if inline && !notice.is_empty() {
            block = block.title(format!(" {notice} ").fg(GOLD).bold());
        }
        frame.render_widget(block, bar);
    }
    let area = inset(bar, 2, u16::from(bar.height > 1));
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
        let mut actions = vec![(Esc, "Esc", back)];
        if app.can_compare() {
            actions.push((Char('C'), "C", "Compare"));
        }
        actions.push((Char('/'), "/", "Find here"));
        if app.work.depth.is_none() && app.reader_note().is_some_and(|n| n.work_status.is_some()) {
            actions.push((Char('e'), "e", "View task"));
        } else if app.work.depth.is_none() {
            if app.edit_from_link() {
                actions.push((Char('e'), "e", "Edit"));
            }
            actions.push((Char('T'), "T", "Tasks"));
        }
        shortcuts(frame, app, area, &actions);
    } else if app.page == Page::History {
        let mut actions = vec![(Char('['), "[", "Older"), (Char(']'), "]", "Newer")];
        if app.can_compare() {
            actions.push((Char('C'), "C", "Compare"));
        }
        actions.push((Char('1'), "1", "Current note"));
        shortcuts(frame, app, area, &actions);
    } else if app.page == Page::Sources {
        let mut actions = vec![(Char('l'), "l", "Browse evidence")];
        if app.changed() {
            actions.push((
                Char('f'),
                "f",
                if app.full_sources {
                    "Changes only"
                } else {
                    "Full sources"
                },
            ));
            actions.push((Char('r'), "r", "Review"));
        }
        actions.push((Esc, "Esc", "Back"));
        shortcuts(frame, app, area, &actions);
    } else if app.page == Page::Answer {
        let mut actions = vec![];
        if app.pending.is_some() {
            actions.push((Esc, "Esc", "Browse notes"));
        } else if app.reviewing_article() {
            actions.extend([
                (Char('S'), "S", "Apply"),
                (Char('D'), "D", "Discard"),
                (Char('y'), "y", "Copy draft"),
            ]);
        } else {
            if app.response.as_ref().is_some_and(|r| r.follow_up.is_some()) {
                actions.push((Char('f'), "f", "Follow up"));
            }
            if app.editable_request().is_some() {
                actions.push((Char('E'), "E", "Edit request"));
            }
            if app.copy_body().is_some() {
                actions.push((Char('y'), "y", "Copy answer"));
            }
            if app.editable_request().is_none() && app.selection().next().is_some() {
                actions.push((Char('a'), "a", "Ask"));
            }
            actions.push((Char('A'), "A", "Agent settings"));
        }
        shortcuts(frame, app, area, &actions);
    } else if app.reading && app.page != Page::Note {
        shortcuts(
            frame,
            app,
            area,
            &[
                (PageUp, "PgUp", "Page up"),
                (PageDown, "PgDn", "Page down"),
                (Esc, "Esc", "Back"),
            ],
        );
    } else if app.find.hits > 1 && app.page == Page::Note {
        shortcuts(
            frame,
            app,
            area,
            &[
                (Char('['), "[", "Previous match"),
                (Char(']'), "]", "Next match"),
                (Enter, "Enter", "Switch focus"),
            ],
        );
    } else {
        let mut items = vec![];
        let ask = if app.pending.is_some() {
            "View answer".to_owned()
        } else if app.marked.is_empty() {
            format!("Ask {}", app.agent.name)
        } else {
            format!("Ask {} · {}", app.agent.name, app.marked.len())
        };
        if app.selection().next().is_some() {
            items.push((Char('a'), "a", ask.as_str()));
        }
        if app.can_compare() {
            items.push((Char('C'), "C", "Compare"));
        }
        items.push((
            Char('c'),
            "c",
            if app.draft.text.is_empty() {
                "Capture"
            } else {
                "Resume draft"
            },
        ));
        if cfg!(target_os = "macos") && app.note.as_ref().is_some_and(|n| n.pdf.is_some()) {
            items.push((Char('v'), "v", "View PDF"));
        } else {
            items.push((Char('i'), "i", "Import"));
        }
        if app.note.as_ref().is_some_and(|n| n.work_status.is_some()) {
            items.push((Char('e'), "e", "View task"));
            items.push((Char(' '), "Space", "Mark"));
        } else if app.note.is_some() {
            items.extend([
                (Char(' '), "Space", "Mark"),
                (Char('w'), "w", "Write article"),
                (Char('e'), "e", "Edit"),
            ]);
        }
        shortcuts(frame, app, area, &items);
    }
    if app.page == Page::Linked {
        let mut actions = vec![(Char('l'), "l", "Links"), (Char('L'), "L", "Used by")];
        if app
            .trail
            .last()
            .is_some_and(|v| v.link.current > v.link.revision)
        {
            actions.push((Char('N'), "N", "Newest"));
        }
        if app.find.hits > 1 {
            actions.extend([(Char(']'), "]", "Next"), (Char('['), "[", "Prev")]);
        }
        actions.extend([
            (Down, "↓", "Scroll"),
            (
                Char('1'),
                "1",
                if app.work.depth.is_some() {
                    "My work"
                } else {
                    "Start"
                },
            ),
            (Char('m'), "m", "Markdown"),
        ]);
        if app.work.depth.is_none() {
            actions.extend([(Char('@'), "@", "Open"), (Char('q'), "q", "Quit")]);
        }
        shortcuts(frame, app, footer, &actions);
    } else if app.page == Page::History {
        shortcuts(
            frame,
            app,
            footer,
            &[
                (Esc, "Esc", "Back"),
                (Char('l'), "l", "Links"),
                (Char('L'), "L", "Used by"),
            ],
        );
    } else if app.reading {
        shortcuts(
            frame,
            app,
            footer,
            &[
                (Down, "↓", "Scroll"),
                (Esc, "Esc", "Back"),
                (Char('l'), "l", "Links"),
                (Char('L'), "L", "Used by"),
                (Char('b'), "b", "Sidebar"),
                (Char('?'), "?", "Help"),
                (Char('q'), "q", "Quit"),
            ],
        );
    } else if app.try_words() {
        shortcuts(
            frame,
            app,
            footer,
            &[
                (Tab, "Tab", "Try all words"),
                (Char('H'), "H", "Past versions"),
                (Char('/'), "/", "Find"),
                (Esc, "Esc", "Back"),
            ],
        );
    } else if app.query.is_some() {
        let mut actions = vec![(Esc, "Esc", "Clear search")];
        if app.can_search_past() {
            actions.push((Char('H'), "H", "Past versions"));
        }
        actions.extend([
            (Char('/'), "/", "Find"),
            (Char('l'), "l", "Links"),
            (Char('L'), "L", "Used by"),
            (Enter, "Enter", "Read"),
            (Char('?'), "?", "Help"),
            (Char('q'), "q", "Quit"),
        ]);
        shortcuts(frame, app, footer, &actions);
    } else {
        shortcuts(
            frame,
            app,
            footer,
            &[
                (Char('Q'), "Q", "Ask BRN"),
                (Char('@'), "@", "Open"),
                (Char('/'), "/", "Search"),
                (Char('l'), "l", "Links"),
                (Char('L'), "L", "Used by"),
                (Char('?'), "?", "Help"),
                (Char('q'), "q", "Quit"),
                (Enter, "Enter", "Read"),
                (Char('b'), "b", "Sidebar"),
            ],
        );
    }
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
        Kind::Commands => "Commands",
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
        Kind::Members => "Only these notes · Open to read",
        Kind::Checklist(Selection::Sources, _) => "Choose sources",
        Kind::Checklist(Selection::Project(_), _) => "Choose notes",
        Kind::ProjectName(_) => "Name this project",
        Kind::ForgetProject(_) => "Forget project?",
        Kind::Open => "Open note",
        Kind::Effort => "Choose effort",
        Kind::Past(_) => "Past versions · read only",
        Kind::Evidence => "Toggle evidence",
        Kind::Links(_) if app.in_work() => "Documents & evidence",
        Kind::Links(_) if app.page == Page::Sources => "Compared versions",
        Kind::Links(_) if app.page == Page::Chat => "Sources · newest first",
        Kind::Links(_) if app.page == Page::Answer => "Opened notes",
        Kind::Links(_) => "Links & backlinks",
        Kind::UsedBy(ref title, _) => title,
    };
    let count = picker.matches.len();
    let empty_links = matches!(&picker.kind, Kind::Links(links) if links.is_empty());
    let badge = match &picker.kind {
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
        if !keys.is_empty() {
            let next = match goal {
                Selection::Sources => "Review",
                Selection::Project(Some(_)) => "Save",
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
    let visible = (inner.height - 2) as usize;
    let offset = (picker.selected + 1).saturating_sub(visible);
    if empty_links {
        frame.render_widget(
            Line::from("No links or backlinks yet".fg(INK)),
            row(inner, 2),
        );
        frame.render_widget(
            Line::from("Use [[key]] or [[key@2]]".fg(MUTED)),
            row(inner, 3),
        );
    } else if count == 0 {
        let empty = if matches!(picker.kind, Kind::Past(_)) && picker.filter.text.is_empty() {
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
        let rect = row(inner, (index - offset + 2) as u16);
        let (name, key) = picker.entry(index).unwrap();
        let selected = index == picker.selected;
        if selected {
            frame.render_widget(Block::default().bg(FOCUS), rect);
        }
        app.targets.push((rect, Target::Choice(index)));
        if let Some(link) = picker.link_at(index) {
            let (direction, color) = if link.relation == crate::notes::Relation::Quoted {
                ("Quoted", LILAC)
            } else if app.in_work() || app.page == Page::Sources {
                if link.revision == link.current {
                    ("Latest", MINT)
                } else {
                    ("Recorded", GOLD)
                }
            } else if link.relation == crate::notes::Relation::Updated {
                ("Updated", GOLD)
            } else if app.page == Page::Chat && link.relation == crate::notes::Relation::Source {
                ("Cited", MINT)
            } else if matches!(app.page, Page::Answer | Page::Chat) {
                ("Opened", SKY)
            } else if link.relation == crate::notes::Relation::Backlink {
                ("← Backlink", LILAC)
            } else if link.relation == crate::notes::Relation::Source {
                ("→ Source", MINT)
            } else {
                ("→ Link", SKY)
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
        let icon = if let Kind::Checklist(_, keys) = &picker.kind {
            if keys.contains(name) { "✓ " } else { "○ " }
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
            let name = if matches!(picker.kind, Kind::Past(_))
                || matches!(picker.kind, Kind::Chats { .. }) && !picker.filter.text.is_empty()
            {
                label(name)
            } else {
                key_label(name, rect.width, 2)
            };
            frame.render_widget(Line::from(vec![icon.fg(SKY), name.fg(INK)]), rect);
            continue;
        };
        let hotkey = match key {
            'm' if matches!(picker.kind, Kind::ChatActions) => "F2".into(),
            '0' if matches!(picker.kind, Kind::ChatActions) => "F10".into(),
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
