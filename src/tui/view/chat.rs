use super::*;
use crate::tui::chat::Keep;
use std::sync::atomic::Ordering;

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    if let Some(saving) = app.chat.keeping {
        return keep(frame, app, area, saving);
    }
    let compact = area.height < 17;
    let size = app.chat.draft.height(area.width, 1, 5) + if compact { 1 } else { 2 };
    let [header, tools, center, status, bar, footer] = Layout::vertical([
        Length(1),
        Length(1),
        Min(3),
        Length(1),
        Length(size.min(area.height - 7)),
        Length(1),
    ])
    .areas(area);
    let narrow = area.width < 68;
    frame.render_widget(Block::default().bg(RAIL), header);
    let brand = if narrow || app.recovered {
        brand(app)
    } else {
        format!(" ◈ BRN  {} ", env!("CARGO_PKG_VERSION"))
            .fg(PAPER)
            .bg(SKY)
            .bold()
    };
    let actions = actions_label(area.width);
    let mode = if app.chat.history.temporary {
        "Temporary"
    } else {
        "History on"
    };
    let [left, middle, right, menu] = Layout::horizontal([
        Length(brand.width() as u16),
        Min(1),
        Length(11),
        Length(actions.len() as u16),
    ])
    .areas(header);
    frame.render_widget(Line::from(brand), left);
    let folder = app.dir.file_name().unwrap_or_default().to_string_lossy();
    let scope = key_label(&app.chat.scope(), middle.width, 4);
    let shown = format!(" {scope} ▾ ");
    let library = if !narrow && middle.width > Span::raw(&shown).width() as u16 + 10 {
        format!(
            "   /   {}",
            key_label(&folder, middle.width, Span::raw(&shown).width() + 8)
        )
    } else {
        String::new()
    };
    frame.render_widget(
        Line::from(vec![shown.fg(INK).bold(), library.fg(MUTED)]),
        middle,
    );
    app.targets.push((middle, Target::Control('o')));
    frame.render_widget(
        Line::from(mode.fg(if app.chat.history.temporary {
            GOLD
        } else {
            MINT
        })),
        right,
    );
    app.targets.push((right, Target::Control('t')));
    frame.render_widget(Line::from(actions.fg(LILAC).bold()), menu);
    app.targets.push((menu, Target::Control('p')));

    let checking = app.pending.is_some();
    let stopping = app.stopping();
    if app.chat.catchup.is_none() {
        let mut action = button_row(frame, &mut app.targets, tools, 1);
        action(
            if narrow { "Library" } else { "Esc Library" },
            Target::Key(Esc),
            SKY,
        );
        if app.chat.recall.is_some() && !checking {
            action("^B Latest", Target::Control('b'), SKY);
        }
        if !checking {
            let history = app.chat.history_action().0;
            let label = if narrow {
                history.to_owned()
            } else {
                format!("^R {history}")
            };
            action(&label, Target::Control('r'), LILAC);
            action("My work", Target::Key(F(2)), MINT);
            if app.chat.history.scope.keys().is_none() {
                action(
                    if app.work.unseen {
                        "Catch up •"
                    } else {
                        "Catch up"
                    },
                    Target::Key(F(3)),
                    if app.work.unseen { GOLD } else { SKY },
                );
            }
            if app.chat.history.turns.iter().any(|t| t.pending()) {
                action("^Q Review", Target::Control('q'), GOLD);
            }
            if app
                .chat
                .history
                .last_change
                .as_ref()
                .is_some_and(|c| !c.undo)
            {
                action("^Z Undo", Target::Control('z'), SKY);
            }
            action("^E Edit", Target::Control('e'), SKY);
        }
        if checking {
            action(
                if stopping { "Stopping…" } else { "^X Stop" },
                Target::Control('x'),
                ROSE,
            );
        }
        if !app.chat.history.turns.is_empty() {
            action("^L Sources", Target::Control('l'), LILAC);
            if cfg!(target_os = "macos") {
                action("^Y Copy", Target::Control('y'), SKY);
            }
            if !app.chat.follow && app.chat.recall.is_none() {
                action("^B Latest", Target::Control('b'), SKY);
            }
        }
        if !checking {
            if app.chat.history.turns.is_empty() {
                action("F1 Setup", Target::Key(F(1)), SKY);
            }
            action("^D New", Target::Control('d'), MUTED);
        }
    }
    let reader = inset(center, if narrow { 2 } else { 3 }, 0);
    app.page_size = reader.height;
    let catching = app.chat.catchup.is_some();
    if catching {
        catchup::draw(frame, app, tools, reader);
    } else if app.chat.history.turns.is_empty()
        && app.chat.sending.is_none()
        && app.chat.error.is_empty()
    {
        welcome(frame, app, reader);
    } else {
        transcript(frame, app, reader);
    }
    let agent = &app.agent;
    let (message, color) = if !app.notice.is_empty() {
        (excerpt(&app.notice, status.width.saturating_sub(4)), GOLD)
    } else if let Some(changes) = &app.chat.catchup {
        if changes.clock != app.work.clock {
            ("Library updated · Refresh to include it".into(), GOLD)
        } else if changes.detail.is_some() && narrow {
            ("Scroll to read  ·  Esc back".into(), MUTED)
        } else if changes.detail.is_some() {
            (
                "Scroll to read  ·  Esc back  ·  ← → Other changes".into(),
                MUTED,
            )
        } else if changes.period != crate::notes::catchup::Period::New {
            ("Saved on this local day · browsing only".into(), MUTED)
        } else if changes.can_mark() {
            (
                match changes.report.items.len() {
                    0 => "Mark reviewed starts here.".into(),
                    1 => "Only this item · Tasks stay open".into(),
                    n if narrow => format!("Marks all {n} · Tasks stay open"),
                    n => format!("Mark reviewed covers all {n} items. Tasks stay open."),
                },
                MUTED,
            )
        } else {
            ("Type a question or return to chat.".into(), MUTED)
        }
    } else if checking {
        let opened = app.progress.opened.load(Ordering::Relaxed);
        let pages = app.progress.pages.load(Ordering::Relaxed);
        (
            format!(
                "{}  ·  {}s  ·  {} notes  ·  {} pages",
                agent.name,
                app.started.elapsed().as_secs(),
                opened,
                pages
            ),
            LILAC,
        )
    } else if !app.chat.draft.text.is_empty()
        && app
            .chat
            .history
            .turns
            .last()
            .is_some_and(|t| t.agent != agent.name)
    {
        (
            format!("Next send shares recent chat with {}", agent.name),
            GOLD,
        )
    } else if app.chat.active_index().is_some()
        && let changed @ (Some(true) | None) = app
            .chat
            .changed_sources(&app.db, &app.work)
            .map(|s| !s.is_empty())
    {
        let info = match (changed, &app.chat.recall) {
            (None, _) => "Couldn’t check sources".to_owned(),
            _ if narrow => "Sources changed".to_owned(),
            (_, Some((i, _))) => format!("Sources changed since turn {}", i + 1),
            _ => "Sources changed since the last answer".to_owned(),
        };
        if app.chat.draft.text.is_empty() {
            app.targets.push((status, Target::Key(F(6))));
            (format!("{info}  ·  F6 Recheck"), GOLD)
        } else {
            app.targets.push((status, Target::Control('l')));
            (format!("{info}  ·  ^L Inspect"), GOLD)
        }
    } else if let Some((index, _)) = &app.chat.recall {
        (
            format!("Replying to turn {}  ·  Latest clears this", index + 1),
            GOLD,
        )
    } else if let Some(keys) = app.chat.history.scope.keys() {
        app.targets.push((status, Target::Control('o')));
        let short = keys
            .iter()
            .take(6)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("  ·  ");
        let all = format!("Only  ·  {}", label(&short));
        if keys.len() > 6 || Span::raw(&all).width() + 2 > status.width.into() {
            (format!("{} notes only  ·  View scope ▾", keys.len()), SKY)
        } else {
            (all, SKY)
        }
    } else if app.chat.history.temporary {
        ("No BRN history · provider rules apply".into(), GOLD)
    } else if let Some(edit) = &app.chat.history.last_change {
        let action = if edit.undo { "Restored" } else { "Saved" };
        let name = key_label(&edit.key, status.width, 26);
        (
            format!("Last edit  ·  {action} {name} v{}", edit.revision),
            MINT,
        )
    } else if !app.tools["agents"][agent.name].is_string() {
        app.targets.push((status, Target::Key(F(1))));
        (format!("{} not found  ·  F1 Setup", agent.name), GOLD)
    } else if narrow {
        ("Can read library notes and PDF pages".into(), MUTED)
    } else {
        (
            "Can search notes and PDF pages  ·  Edits need Apply".into(),
            MUTED,
        )
    };
    frame.render_widget(Line::from(format!("  {message}").fg(color)), status);
    let field = if app.chat.history.turns.is_empty() && app.chat.sending.is_none() {
        "Ask"
    } else {
        "Follow up"
    };
    let caption = if let Some(item) = app.chat.catchup.as_ref().and_then(|c| c.focus()) {
        format!(
            "Ask about {}  ·  {}",
            key_label(&item.key, bar.width, 27),
            agent.name
        )
    } else if narrow {
        format!("{field}  ·  {}", agent.name)
    } else {
        format!(
            "{field}  ·  {}  /  {}  ·  {}",
            agent.name, agent.model, agent.effort
        )
    };
    controls::editor(frame, app, bar, caption, LILAC);
    if !checking {
        app.targets.push((row(bar, 0), Target::Key(F(1))));
    }
    let send = if checking {
        "Waiting"
    } else if app.chat.draft.text.is_empty()
        && app
            .chat
            .catchup
            .as_ref()
            .is_some_and(|c| c.report.items.is_empty())
    {
        "Chat"
    } else if catching && app.chat.draft.text.is_empty() {
        "Open"
    } else {
        "Send"
    };
    let mut actions = vec![
        ("Enter", send, Target::Key(Enter)),
        ("Tab", "Agent", Target::Key(Tab)),
        ("^O", "Scope", Target::Control('o')),
        ("^N", "New line", Target::Control('n')),
        (
            "^T",
            if app.chat.history.temporary {
                "New saved chat"
            } else {
                "Temporary"
            },
            Target::Control('t'),
        ),
        ("^C", "Quit", Target::Control('c')),
    ];
    if !catching && app.pending.is_none() && !app.chat.own_draft().is_empty() {
        actions.insert(1, ("F9", "Save as note", Target::Key(F(9))));
    }
    if let Some(c) = &app.chat.catchup
        && !c.report.items.is_empty()
    {
        let detail = c.detail.is_some();
        if detail || c.report.items.len() > usize::from(app.page_size) {
            actions.insert(1, ("↓", "More", Target::Key(PageDown)));
            actions.insert(2, ("↑", "Up", Target::Key(PageUp)));
        }
    }
    controls::hints(frame, &mut app.targets, inset(footer, 1, 0), SKY, actions);
}

fn welcome(frame: &mut Frame, app: &mut App, area: Rect) {
    let empty = app.keys.is_empty() && app.query.is_none() && !app.work.unseen;
    let first = area.height.saturating_sub(9) / 3;
    let title = if empty {
        "Welcome to BRN 2"
    } else {
        "What would you like to know?"
    };
    frame.render_widget(Line::from(title.fg(INK).bold()), row(area, first));
    let hint = if empty {
        "Add your first source to get started."
    } else if app.chat.history.temporary {
        "Temporary · BRN keeps no chat history."
    } else {
        "Type or paste a question to begin."
    };
    frame.render_widget(Line::from(hint.fg(MUTED)), row(area, first + 1));
    let suggestions = if empty {
        vec![
            ("Capture a note", Target::Control('s')),
            ("Import a file", Target::Control('f')),
            ("Track a task", Target::Work(crate::tui::work::Action::Add)),
        ]
    } else {
        let last = if app.chat.history.scope.keys().is_none()
            && app.work.items.iter().any(|r| r.outstanding())
        {
            "What am I waiting for?"
        } else {
            "Which decisions are still open?"
        };
        vec![
            ("What’s happening?", Target::Suggestion("What’s happening?")),
            if app.chat.history.scope.keys().is_none() {
                ("What changed since I last checked?", Target::Key(F(3)))
            } else {
                (
                    "What needs my attention?",
                    Target::Suggestion("What needs my attention?"),
                )
            },
            (last, Target::Suggestion(last)),
        ]
    };
    let mut at = first + if area.height > 5 { 3 } else { 2 };
    for (text, target) in suggestions {
        if at >= area.height {
            break;
        }
        let rect = row(area, at);
        frame.render_widget(Line::from(format!("›  {text}").fg(SKY)), rect);
        app.targets.push((rect, target));
        at += 1;
    }
    if super::work::welcome(frame, app, area, at + 1) {
        return;
    }
    if at + 1 < area.height && !empty && app.chat.history.scope.keys().is_none() {
        let current = app
            .keys
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("   ");
        frame.render_widget(
            Line::from(format!("In the library   {}", label(&current)).fg(MUTED)),
            row(area, at + 1),
        );
    }
}

fn keep(frame: &mut Frame, app: &mut App, area: Rect, saving: Keep) {
    let [header, hint, field, message, footer] = Layout::vertical([
        Length(1),
        Length(1),
        Min(3),
        Length(if app.notice.is_empty() { 1 } else { 2 }),
        Length(1),
    ])
    .areas(area);
    let title = if matches!(saving, Keep::Words) {
        "My words · New library note"
    } else if app.chat.history.temporary {
        "Keep in library · temporary chat"
    } else {
        "Keep answer as an article"
    };
    frame.render_widget(Line::from(format!(" {title}").fg(INK).bold()), header);
    frame.render_widget(
        Line::from(" Name on line 1 · edit the text below".fg(SKY)),
        hint,
    );
    let description = if !app.notice.is_empty() {
        label(&app.notice)
    } else if let Keep::Answer(index) = saving {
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
    let name = match saving {
        Keep::Answer(_) => "New article name",
        Keep::Words => "New note name",
    };
    controls::editor(frame, app, field, name.into(), SKY);
    let mut button = button_row(frame, &mut app.targets, footer, 1);
    button(" ^S Save ", Target::Control('s'), MINT);
    button("Esc Cancel", Target::Key(Esc), SKY);
    button("Enter New line", Target::Key(Enter), MUTED);
}

pub(in crate::tui) struct Transcript {
    text: reading::Measured<'static>,
    markdown: bool,
    focused: Option<usize>,
    answers: Vec<(usize, std::ops::Range<usize>)>,
    reviews: Vec<(usize, usize)>,
}

fn transcript(frame: &mut Frame, app: &mut App, area: Rect) {
    let chat = &mut app.chat;
    let active = chat.active_index();
    let focused = chat.recall.as_ref().map(|r| r.0);
    if chat.transcript.as_ref().is_none_or(|t| {
        t.text.width != area.width || t.markdown != app.markdown || t.focused != focused
    }) {
        chat.transcript = Some(Transcript {
            text: reading::Measured::new(area.width),
            markdown: app.markdown,
            focused,
            answers: vec![],
            reviews: vec![],
        });
    }
    let history = chat.transcript.as_mut().unwrap();
    let text = &mut history.text;
    for (index, turn) in chat
        .history
        .turns
        .iter()
        .enumerate()
        .skip(history.answers.len())
    {
        let question_at = text.rows;
        let mut header = Text::default();
        header.push_line("");
        header.extend(
            Text::raw(format!("› {}", body(&turn.question)))
                .fg(SKY)
                .bold(),
        );
        header.push_line("");
        for warning in &turn.warnings {
            header.extend(Text::raw(body(warning)).fg(GOLD));
        }
        let mut answer = reader::markdown(&body(&turn.answer), app.markdown);
        if app.markdown {
            align_tables(&mut answer, area.width);
        }
        let mut find = chat
            .recall
            .as_ref()
            .filter(|(i, _)| *i == index)
            .map(|(_, q)| q);
        if find.is_some() && !chat.follow {
            chat.scroll = text.rows;
        }
        for (part, is_answer) in [(header, false), (answer, true)] {
            let start = text.rows;
            for mut line in part.lines {
                if let Some(query) = find {
                    let raw = line.to_string();
                    if let Some(hit) = search::first(&raw, query) {
                        let mut marked = Line::from(vec![
                            raw[..hit.start].to_string().fg(INK),
                            raw[hit.clone()].to_string().fg(PAPER).bg(GOLD).bold(),
                        ]);
                        if !chat.follow {
                            chat.scroll = text.center(&marked, area.height);
                        }
                        marked.push_span(raw[hit.end..].to_string().fg(INK));
                        line = marked;
                        find = None;
                    }
                }
                text.push(line);
            }
            if is_answer {
                history.answers.push((question_at, start..text.rows));
            }
        }
        let count = turn.opened.len();
        let mut info = format!("{} · {count} opened", turn.agent);
        let full = format!("{info} · {} · {}", turn.model, turn.effort);
        let space = usize::from(area.width).saturating_sub(if count > 0 { 10 } else { 0 });
        if Span::raw(&full).width() <= space {
            info = full;
        }
        text.push(Line::from(excerpt(&info, space as u16).fg(MUTED)));
        if turn.task.is_some() || turn.proposal.is_some() {
            history.reviews.push((index, text.rows));
            text.push(Line::default());
        }
    }
    let mut lines = Text::default();
    if let Some(request) = &chat.sending {
        lines.push_line("");
        lines.extend(
            Text::raw(format!("› {}", body(&request.text)))
                .fg(SKY)
                .bold(),
        );
        lines.push_line("");
        let partial = app.progress.partial.lock().unwrap();
        if partial.is_empty() {
            lines.push_line("Looking into it…".fg(LILAC));
        } else {
            lines.extend(reader::markdown(&body(&partial), app.markdown));
        }
    }
    if !chat.error.is_empty() {
        lines.push_line("");
        lines.extend(Text::raw(body(&chat.error)).fg(GOLD));
    }
    if chat.follow {
        chat.scroll = usize::MAX;
    }
    let (page, max) = text.with_tail(lines, area.height, &mut chat.scroll);
    if chat.scroll == max {
        chat.follow = true;
    }
    frame.render_widget(page, area);
    app.targets.push((area, Target::Reader));
    for &(index, at) in &history.reviews {
        if !(chat.scroll..chat.scroll + usize::from(area.height)).contains(&at) {
            continue;
        }
        let turn = &chat.history.turns[index];
        let line = if let Some(task) = &turn.task {
            Line::from(if let Some(key) = &turn.tracked {
                let info = app
                    .work
                    .items
                    .iter()
                    .find(|r| &r.key == key)
                    .map(|r| format!("{}  ·  {}", super::work::owner(r).content, r.work.step))
                    .unwrap_or_else(|| task.step.clone());
                excerpt(&format!("▸ View task  ·  {info}"), area.width)
                    .fg(MINT)
                    .bold()
            } else {
                excerpt(&format!("▸ Review task  ·  {}", task.step), area.width)
                    .fg(GOLD)
                    .bold()
            })
        } else if let Some(p) = &turn.proposal {
            let key = key_label(&p.key, area.width, 21);
            Line::from(match turn.applied {
                Some(rev) => format!("✓ Applied  ·  {key} v{rev}").fg(MINT).bold(),
                None => format!("▸ Review edit  ·  {key}").fg(GOLD).bold(),
            })
        } else {
            continue;
        };
        let rect = Rect::new(
            area.x,
            area.y + (at - chat.scroll) as u16,
            (line.width() as u16).min(area.width),
            1,
        );
        frame.render_widget(line, rect);
        app.targets.push((rect, Target::SuggestionReview(index)));
    }
    // Match the rendered citation against successful reads or an attached comparison.
    // The source picker also covers a citation wrapped across screen lines.
    let first = history
        .answers
        .partition_point(|(_, r)| r.end < chat.scroll);
    for (turn, (question_at, range)) in history
        .answers
        .iter()
        .enumerate()
        .skip(first)
        .take_while(|(_, (at, _))| *at < chat.scroll + usize::from(area.height))
    {
        if app.pending.is_none() && *question_at >= chat.scroll {
            let rect = Rect::new(
                area.right() - 15,
                area.y + (*question_at - chat.scroll) as u16,
                15,
                1,
            );
            frame.render_widget(Line::from(" Save my words ".fg(MUTED)), rect);
            app.targets.push((rect, Target::Words(turn)));
        }
        if range.start >= chat.scroll + usize::from(area.height) {
            continue;
        }
        if cfg!(target_os = "macos")
            && app.pending.is_none()
            && !chat.history.turns[turn].opened.is_empty()
            && range.end < chat.scroll + usize::from(area.height)
        {
            let rect = Rect::new(
                area.right() - 9,
                area.y + (range.end - chat.scroll) as u16,
                9,
                1,
            );
            let text = if active == Some(turn) {
                " F5 Keep "
            } else {
                "   Keep  "
            };
            frame.render_widget(Line::from(text.fg(SKY).bold()), rect);
            app.targets.push((rect, Target::Keep(turn)));
        }
        let top = range.start.max(chat.scroll);
        let bottom = range.end.min(chat.scroll + usize::from(area.height));
        let rows = Rect::new(
            area.x,
            area.y + (top - chat.scroll) as u16,
            area.width,
            (bottom - top) as u16,
        );
        let opened = chat.history.turns[turn]
            .sources()
            .map(|s| (s.key.as_str(), s.revision));
        app.targets
            .extend(reader::citations(frame, rows, Some(turn), opened));
    }
}

// Keep measured values aligned when a Markdown comparison fits. Leave
// irregular or wide tables intact so wrapping never drops a column.
fn align_tables(text: &mut Text<'static>, width: u16) {
    for block in text.lines.split_mut(|line| {
        !line
            .spans
            .first()
            .is_some_and(|s| s.content.starts_with('|'))
    }) {
        if block.len() < 3 {
            continue;
        }
        let raw: Vec<_> = block.iter().map(Line::to_string).collect();
        let rows: Vec<Vec<_>> = raw
            .iter()
            .map(|line| {
                line.trim_end()
                    .trim_matches('|')
                    .split('|')
                    .map(str::trim)
                    .collect()
            })
            .collect();
        let columns = rows[0].len();
        if columns < 2
            || rows.iter().any(|r| r.len() != columns)
            || !rows[1].iter().all(|cell| {
                let rule = cell.trim_matches(':');
                rule.len() >= 3 && rule.chars().all(|c| c == '-')
            })
        {
            continue;
        }
        let mut widths = vec![0; columns];
        for (i, cells) in rows.iter().enumerate() {
            if i == 1 {
                continue;
            }
            for (w, cell) in widths.iter_mut().zip(cells) {
                *w = (*w).max(Span::raw(*cell).width());
            }
        }
        let total = widths.iter().sum::<usize>() + 2 * (columns - 1);
        if total > usize::from(width) {
            continue;
        }
        for (i, cells) in rows.iter().enumerate() {
            if i == 1 {
                block[i] = Line::from("─".repeat(total).fg(EDGE));
                continue;
            }
            let mut line = Line::default();
            for (n, (cell, w)) in cells.iter().zip(&widths).enumerate() {
                let part = Span::raw((*cell).to_owned());
                let padding = w - part.width();
                line.push_span(part);
                if n + 1 < columns {
                    line.push_span(" ".repeat(padding + 2));
                }
            }
            block[i] = if i == 0 { line.fg(SKY).bold() } else { line };
        }
    }
}
