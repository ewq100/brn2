use super::*;
use std::sync::atomic::Ordering;

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 17;
    let (rows, _, _) = app.chat.draft.rows((area.width - 4).into());
    let size = rows.len().clamp(1, 5) as u16 + if compact { 1 } else { 2 };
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
    let brand = if narrow {
        " ◈ BRN ".to_string()
    } else {
        format!(" ◈ BRN  {} ", env!("CARGO_PKG_VERSION"))
    };
    let scope = key_label(
        &app.chat.scope(),
        header.width,
        if narrow { 34 } else { 55 },
    );
    let mode = if app.chat.history.temporary {
        "Temporary"
    } else {
        "History on"
    };
    let [left, middle, right, menu] = Layout::horizontal([
        Length(Span::raw(&brand).width() as u16),
        Min(1),
        Length(11),
        Length(12),
    ])
    .areas(header);
    frame.render_widget(Line::from(brand.fg(PAPER).bg(SKY).bold()), left);
    let folder = app.dir.file_name().unwrap_or_default().to_string_lossy();
    let shown = format!("  {scope} ▾");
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
    frame.render_widget(Line::from(" ^P Actions ".fg(LILAC).bold()), menu);
    app.targets.push((menu, Target::Control('p')));

    let checking = app.pending.is_some();
    let stopping = app.stopping();
    if app.chat.catchup.is_none() {
        let mut x = 1;
        let mut action = |caption: &str, target, color| {
            let w = Span::raw(caption).width() as u16;
            if x + w < tools.right() {
                let item = Rect::new(x, tools.y, w, 1);
                frame.render_widget(Line::from(caption.fg(color)), item);
                app.targets.push((item, target));
                x += w + 3;
            }
        };
        action("Esc Library", Target::Key(Esc), SKY);
        if !checking {
            action("My work", Target::Key(F(2)), MINT);
            if app.chat.history.selection.is_none() {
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
            if !app.chat.follow {
                action("^B Latest", Target::Control('b'), SKY);
            }
        }
        if !checking {
            action("^R Resume", Target::Control('r'), MUTED);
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
        (label(&app.notice), GOLD)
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
    } else if app
        .chat
        .history
        .turns
        .last()
        .is_some_and(|turn| turn.agent != agent.name)
    {
        (
            format!("Next send shares recent chat with {}", agent.name),
            GOLD,
        )
    } else if let Some(keys) = &app.chat.history.selection {
        (format!("Only  ·  {}", label(&keys.join("  ·  "))), SKY)
    } else if app.chat.history.temporary {
        ("No BRN history · provider rules apply".into(), GOLD)
    } else if let Some(edit) = &app.chat.history.last_change {
        let action = if edit.undo { "Restored" } else { "Saved" };
        let name = key_label(&edit.key, status.width, 26);
        (
            format!("Last edit  ·  {action} {name} v{}", edit.revision),
            MINT,
        )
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
    let mut hints = Line::default();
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
    if let Some(c) = &app.chat.catchup
        && !c.report.items.is_empty()
    {
        let detail = c.detail.is_some();
        if detail || c.report.items.len() > usize::from(app.page_size) {
            actions.insert(1, ("↓", "More", Target::Key(PageDown)));
            actions.insert(2, ("↑", "Up", Target::Key(PageUp)));
        }
    }
    for (key, name, target) in actions {
        let width = (Span::raw(key).width() + name.len() + 1) as u16;
        let x = hints.width() as u16 + 1;
        if x + width >= footer.width {
            continue;
        }
        app.targets.push((Rect::new(x, footer.y, width, 1), target));
        hints.push_span(key.fg(SKY).bold());
        hints.push_span(format!(" {name}   ").fg(INK));
    }
    frame.render_widget(hints, inset(footer, 1, 0));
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
        let last = if app.chat.history.selection.is_none()
            && app.work.items.iter().any(|r| r.outstanding())
        {
            "What am I waiting for?"
        } else {
            "Which decisions are still open?"
        };
        vec![
            ("What’s happening?", Target::Suggestion("What’s happening?")),
            if app.chat.history.selection.is_none() {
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
    if at + 1 < area.height && !empty && app.chat.history.selection.is_none() {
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

fn transcript(frame: &mut Frame, app: &mut App, area: Rect) {
    let chat = &mut app.chat;
    let mut lines = Text::default();
    let mut ranges = Vec::new();
    let mut reviews = Vec::new();
    let mut rows = 0;
    for (index, turn) in chat.history.turns.iter().enumerate() {
        let first = lines.lines.len();
        lines.push_line("");
        lines.extend(
            Text::raw(format!("› {}", body(&turn.question)))
                .fg(SKY)
                .bold(),
        );
        lines.push_line("");
        for warning in &turn.warnings {
            lines.extend(Text::raw(body(warning)).fg(GOLD));
        }
        let before = lines.lines.len();
        let mut answer = reader::markdown(&body(&turn.answer), app.markdown);
        if app.markdown {
            align_tables(&mut answer, area.width);
        }
        lines.extend(answer);
        let height = |slice: &[Line]| {
            slice
                .iter()
                .map(|l| reader::wrapped_height(l, area.width))
                .sum::<usize>()
        };
        rows += height(&lines.lines[first..before]);
        let start = rows;
        rows += height(&lines.lines[before..]);
        ranges.push(start..rows);
        let count = turn.opened.len();
        let noun = if count == 1 { "source" } else { "sources" };
        let mut info = format!("{} · {count} {noun}", turn.agent);
        let full = format!("{info} · {} · {}", turn.model, turn.effort);
        if Span::raw(&full).width() <= area.width.into() {
            info = full;
        }
        let line = Line::from(label(&info).fg(MUTED));
        rows += reader::wrapped_height(&line, area.width);
        lines.push_line(line);
        if let Some(task) = &turn.task {
            let line = Line::from(if let Some(key) = &turn.tracked {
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
            });
            reviews.push((index, rows, line.width() as u16));
            rows += reader::wrapped_height(&line, area.width);
            lines.push_line(line);
        } else if let Some(p) = &turn.proposal {
            let key = key_label(&p.key, area.width, 21);
            let line = Line::from(match turn.applied {
                Some(rev) => format!("✓ Applied  ·  {key} v{rev}").fg(MINT).bold(),
                None => format!("▸ Review edit  ·  {key}").fg(GOLD).bold(),
            });
            reviews.push((index, rows, line.width() as u16));
            rows += reader::wrapped_height(&line, area.width);
            lines.push_line(line);
        }
    }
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
    let (page, max) = reader::viewport(lines, area, &mut chat.scroll, None);
    if chat.scroll == max {
        chat.follow = true;
    }
    frame.render_widget(page, area);
    app.targets.push((area, Target::Reader));
    for (index, at, width) in reviews {
        if (chat.scroll..chat.scroll + usize::from(area.height)).contains(&at) {
            app.targets.push((
                Rect::new(area.x, area.y + (at - chat.scroll) as u16, width, 1),
                Target::SuggestionReview(index),
            ));
        }
    }
    // Match the exact, rendered citation against this turn's successful opens.
    // The source picker also covers a citation wrapped across screen lines.
    for (turn, range) in ranges.into_iter().enumerate() {
        for y in range.start.max(chat.scroll)..range.end.min(chat.scroll + usize::from(area.height))
        {
            let y = area.y + (y - chat.scroll) as u16;
            let mut row = String::new();
            let mut x = area.x;
            while x < area.right() {
                let symbol = frame.buffer_mut()[(x, y)].symbol();
                row.push_str(symbol);
                x += Span::raw(symbol).width().max(1) as u16;
            }
            if !row.contains("[[") {
                continue;
            }
            for (i, source) in chat.history.turns[turn].opened.iter().enumerate() {
                let token = format!("[[{}@{}]]", source.key, source.revision);
                for (offset, _) in row.match_indices(&token) {
                    let x = area.x + Span::raw(&row[..offset]).width() as u16;
                    app.targets.push((
                        Rect::new(x, y, Span::raw(&token).width() as u16, 1),
                        Target::Citation(turn, i),
                    ));
                }
            }
        }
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
