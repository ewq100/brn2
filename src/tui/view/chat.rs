use super::*;
use crate::tui::chat::Focus;
use std::sync::atomic::Ordering;

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let compact = area.height < 17;
    let input = if app.chat_editor() {
        &app.chat.draft
    } else {
        &app.input
    };
    let form = app.prompt.is_some();
    let size = input.height(area.width, 1, 5)
        + if compact {
            1
        } else if form {
            2
        } else {
            3
        };
    let [header, tools, center, bar, status] = Layout::vertical([
        Length(1),
        Length(1),
        Min(3),
        Length(size.min(area.height - 6)),
        Length(1),
    ])
    .areas(area);
    let narrow = area.width < 68;
    let reader = inset(center, if narrow { 2 } else { 3 }, 0);
    app.page_size = reader.height;
    if matches!(app.prompt, Some(Prompt::Search | Prompt::Words)) {
        let scope = if app.chat.history.scope.keys().is_some() {
            key_label(&app.chat.scope(), header.width, 12)
        } else {
            "all notes".into()
        };
        frame.render_widget(Block::default().bg(RAIL), header);
        frame.render_widget(
            Line::from(format!("  Find in {scope}").fg(INK).bold()),
            header,
        );
        frame.render_widget(
            Line::from("  Leave blank to list notes in scope".fg(MUTED)),
            tools,
        );
        if !app.chat.history.turns.is_empty() {
            transcript(frame, app, reader);
        } else if !app.chat.draft.text.is_empty() {
            let draft = app
                .chat
                .draft
                .text
                .lines()
                .find(|line| !line.trim().is_empty());
            if let Some(line) = draft {
                frame.render_widget(Line::from(excerpt(line, reader.width).fg(MUTED)), reader);
            }
        }
        controls::dock(frame, app, bar, status);
        return;
    }
    navigation::draw(frame, app, header);
    if app.chat.catchup.is_some() {
        catchup::draw(frame, app, tools, reader);
    } else {
        toolbar(frame, app, tools, narrow);
        if app.chat.history.turns.is_empty()
            && app.chat.sending.is_none()
            && app.chat.error.is_empty()
        {
            welcome(frame, app, reader);
        } else {
            transcript(frame, app, reader);
        }
    }
    if form {
        controls::dock(frame, app, bar, status);
    } else {
        composer(frame, app, bar);
        message(frame, app, status, narrow);
    }
}

fn toolbar(frame: &mut Frame, app: &mut App, tools: Rect, narrow: bool) {
    let checking = app.pending.is_some();
    let stopping = app.stopping();
    let first = app.first_note();
    let mut action = button_row(frame, &mut app.targets, tools, 2);
    if checking {
        action(
            if stopping { "Stopping…" } else { "^X Stop" },
            Target::Control('x'),
            ROSE,
        );
    } else {
        if app.chat.other_draft() {
            action("F7 Other draft", Target::Key(F(7)), GOLD);
        }
        if app.chat.has_quote() {
            action("Remove quote", Target::Control('r'), GOLD);
        }
        if tools.width < 50 {
            action("Chats", Target::Chat('R'), SKY);
        }
        if first {
            action("Import", Target::Control('f'), SKY);
            action("F1 Setup", Target::Key(F(1)), SKY);
            return;
        }
        if app.chat.history.turns.iter().any(|t| t.pending()) {
            action("^Q Review", Target::Control('q'), GOLD);
        }
        if app.chat.history.undoable().is_some() {
            action("^Z Undo", Target::Control('z'), SKY);
        }
        if !app.chat.own_draft().is_empty() {
            action("F9 Save as note", Target::Key(F(9)), SKY);
        }
        if app.chat.draft.text.is_empty() || !app.chat.history.turns.is_empty() {
            action("F4 Find", Target::Key(F(4)), SKY);
        }
    }
    if !app.chat.history.turns.is_empty() {
        action(
            if narrow {
                "Sources"
            } else if app.chat.recall.is_some() {
                "^L Sources"
            } else {
                "^L All sources"
            },
            Target::Control('l'),
            SKY,
        );
        if cfg!(target_os = "macos") {
            action(
                if narrow { "Copy" } else { "^Y Copy" },
                Target::Control('y'),
                SKY,
            );
        }
        if !app.chat.follow || app.chat.recall.is_some() {
            action("^B Latest", Target::Control('b'), SKY);
        }
    }
    if !checking {
        action("^E Edit", Target::Control('e'), SKY);
        if app.chat.history.turns.is_empty() {
            action("F1 Setup", Target::Key(F(1)), SKY);
        }
    }
}

fn message(frame: &mut Frame, app: &mut App, status: Rect, narrow: bool) {
    let agent = &app.agent;
    let (message, color) = if !app.notice.is_empty() {
        (excerpt(&app.notice, status.width.saturating_sub(4)), GOLD)
    } else if app.chat.focus != Focus::Draft {
        let hint = match app.chat.focus {
            Focus::Scope => "Choose scope",
            Focus::Agent => "Choose agent",
            Focus::History if app.chat.history.temporary => "Start saved chat",
            Focus::History => "Start temporary chat",
            Focus::Submit | Focus::Draft => "Activate button",
        };
        (format!("Enter {hint}  ·  Esc type"), SKY)
    } else if let Some(changes) = &app.chat.catchup {
        catchup::status(changes, app, narrow)
    } else if app.first_note() {
        ("Review before saving · Works offline".into(), MINT)
    } else if app.pending.is_some() {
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
    } else if let Some(info) = app.chat.source_notice(&app.db, &app.work, narrow) {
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
            "Reads notes and PDFs  ·  Enter send  ·  ^N new line  ·  Tab focus".into(),
            MUTED,
        )
    };
    frame.render_widget(Line::from(format!("  {message}").fg(color)), status);
}

fn composer(frame: &mut Frame, app: &mut App, bar: Rect) {
    let first = app.first_note();
    let busy = app.pending.is_some();
    let focus = app.chat.focus;
    let compact = frame.area().height < 17;
    let catching = app.chat.catchup.as_ref();
    let mut panel = Block::default().bg(RAIL);
    if !compact {
        panel = Block::bordered()
            .bg(RAIL)
            .border_style(if focus == Focus::Draft { SKY } else { EDGE });
    }
    if let Some(item) = catching.and_then(|c| c.focus()) {
        let title = key_label(&item.key, bar.width, 16);
        if !compact {
            panel = panel.title(format!(" Ask about {title} ").fg(SKY));
        }
    }
    frame.render_widget(panel, bar);
    let inner = inset(bar, 2, u16::from(!compact));
    let [editor, buttons] = Layout::vertical([Min(1), Length(1)]).areas(inner);
    controls::input_rows(
        frame,
        &mut app.targets,
        &app.chat.draft,
        editor,
        focus == Focus::Draft,
    );
    if app.chat.draft.text.is_empty() {
        let placeholder = if first {
            "Write or paste your first note…"
        } else if catching.is_some() {
            "Ask about these changes…"
        } else if !app.chat.history.turns.is_empty() || busy {
            "Ask a follow-up…"
        } else {
            "Ask a question…"
        };
        frame.render_widget(Line::from(placeholder.fg(MUTED)), row(editor, 0));
    }
    let submit = if first {
        " Create note "
    } else if busy {
        " Waiting "
    } else if let Some(c) = catching
        && app.chat.draft.text.is_empty()
    {
        if c.report.items.is_empty() {
            " Chat "
        } else {
            " Open "
        }
    } else {
        " Send "
    };
    let right = buttons.right() - submit.len() as u16;
    let send = Rect::new(right, buttons.y, submit.len() as u16, 1);
    let label = if busy {
        submit.fg(MUTED)
    } else if focus == Focus::Submit {
        submit.fg(PAPER).bg(GOLD).bold().underlined()
    } else {
        submit.fg(PAPER).bg(MINT).bold()
    };
    frame.render_widget(Line::from(label), send);
    if !busy {
        app.targets.push((send, Target::Key(Enter)));
    }
    if first {
        frame.render_widget(
            Line::from("First note  ·  Local".fg(MINT).bold()),
            Rect::new(buttons.x, buttons.y, right - buttons.x, 1),
        );
        return;
    }
    let mode = if app.chat.history.temporary {
        "Temporary"
    } else {
        "Saved"
    };
    let name = app.agent.name;
    let scope = if app.chat.history.scope.keys().is_none() {
        "All notes".into()
    } else {
        app.chat.scope()
    };
    let gap = if bar.width >= 60 { 3 } else { 2 };
    let available = right - buttons.x - gap * 3 - mode.len() as u16;
    let full = format!("{name} · {} · {} ▾", app.agent.model, app.agent.effort);
    let client = if Span::raw(&full).width() + 18 <= usize::from(available) {
        full
    } else {
        format!("{name} ▾")
    };
    let scope = format!(
        "{} ▾",
        key_label(&scope, available - Span::raw(&client).width() as u16, 2)
    );
    let mut x = buttons.x;
    for (field, label, action) in [
        (Focus::Scope, scope.as_str(), Target::Control('o')),
        (Focus::Agent, client.as_str(), Target::Chat('A')),
        (Focus::History, mode, Target::Control('t')),
    ] {
        let width = Span::raw(label).width() as u16;
        let hit = Rect::new(x, buttons.y, width, 1);
        let style = if focus == field {
            label.fg(PAPER).bg(SKY).bold().underlined()
        } else if busy {
            label.fg(MUTED)
        } else if field == Focus::History && app.chat.history.temporary {
            label.fg(GOLD).bold()
        } else {
            label.fg(SKY).bold()
        };
        frame.render_widget(Line::from(style), hit);
        if !busy {
            app.targets.push((hit, action));
        }
        x += width + gap;
    }
}

fn welcome(frame: &mut Frame, app: &mut App, area: Rect) {
    let empty = app.first_note();
    let first = area.height.saturating_sub(9) / 3;
    if !empty && !app.chat.draft.text.is_empty() {
        let help = row(area, first);
        frame.render_widget(Line::from("Notes in this scope".fg(INK).bold()), help);
        button_row(frame, &mut app.targets, row(area, first + 1), area.x)(
            "F4 Find in notes",
            Target::Key(F(4)),
            SKY,
        );
        open_notes(
            frame,
            app,
            row(area, first + if area.height > 4 { 3 } else { 2 }),
        );
        return;
    }
    let title = if empty {
        "Welcome to BRN 2"
    } else {
        "What would you like to know?"
    };
    frame.render_widget(Line::from(title.fg(INK).bold()), row(area, first));
    let hint = if empty {
        "Type or paste your first note below."
    } else if app.chat.history.temporary {
        "Temporary · no history, no new memories."
    } else if app.chat.history.scope.keys().is_none() {
        "BRN may remember preferences you share."
    } else {
        "Selected notes only · no new memories."
    };
    frame.render_widget(Line::from(hint.fg(MUTED)), row(area, first + 1));
    let suggestions = if empty {
        [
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
        [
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

    if at + 1 < area.height && !empty {
        open_notes(frame, app, row(area, at + 1));
    }
}

fn open_notes(frame: &mut Frame, app: &mut App, region: Rect) {
    let keys = app.chat.history.scope.keys().unwrap_or(&app.keys);
    if keys.is_empty() {
        return;
    }
    frame.render_widget(Line::from("Open".fg(MUTED)), region);
    let mut open = button_row(frame, &mut app.targets, region, region.x + 7);
    for key in keys.iter().take(3) {
        open(
            &key_label(key, region.width.min(37), 7),
            Target::Read(key.clone()),
            SKY,
        );
    }
}

pub(in crate::tui) struct Transcript {
    text: reading::Measured<'static>,
    markdown: bool,
    focused: Option<usize>,
    answers: Vec<(usize, std::ops::Range<usize>)>,
    reviews: Vec<(usize, usize)>,
}

fn answer_actions_width(turn: &crate::notes::Exchange, width: u16) -> usize {
    let sources = turn.sources().next().is_some();
    let mut actions = if sources { 10 } else { 0 };
    if cfg!(target_os = "macos") {
        actions += 7;
        if !turn.opened.is_empty() && width >= 46 {
            actions += 9;
        }
    }
    actions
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
        let space = usize::from(area.width).saturating_sub(answer_actions_width(turn, area.width));
        if Span::raw(&full).width() <= space {
            info = full;
        }
        text.push(Line::from(excerpt(&info, space as u16).fg(MUTED)));
        if let Some(source) = &turn.memory {
            let topic = source.key.trim_start_matches("Memory · ");
            let label = format!("Remembered · {topic} · v{}", source.revision);
            text.push(Line::from(excerpt(&label, area.width).fg(MINT)));
        }
        if turn.task.is_some() || turn.proposal.is_some() {
            history.reviews.push((index, text.rows));
            text.push(Line::default());
        }
    }
    let mut lines = Text::default();
    if let Some(request) = &chat.sending {
        lines.push_line("");
        lines.extend(
            Text::raw(format!("› {}", body(&request.input.text)))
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
        .partition_point(|(_, r)| r.end + 1 < chat.scroll);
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
        let at = range.end + 1;
        if chat.history.turns[turn].memory.is_some()
            && app.pending.is_none()
            && (chat.scroll..chat.scroll + usize::from(area.height)).contains(&at)
        {
            app.targets.push((
                row(area, (at - chat.scroll) as u16),
                Target::Remembered(turn),
            ));
        }
        if range.end < chat.scroll {
            continue;
        }
        if range.end < chat.scroll + usize::from(area.height) {
            let exchange = &chat.history.turns[turn];
            let line = row(area, (range.end - chat.scroll) as u16);
            let mut x = line.right() - answer_actions_width(exchange, area.width) as u16;
            let mut action = |name: &'static str, target| {
                let hit = Rect::new(x, line.y, name.len() as u16, 1);
                frame.render_widget(Line::from(name.fg(SKY).bold()), hit);
                app.targets.push((hit, target));
                x = hit.right();
            };
            if exchange.sources().next().is_some() {
                action(" Sources  ", Target::AnswerSources(turn));
            }
            if cfg!(target_os = "macos") {
                action(" Copy  ", Target::CopyAnswer(turn));
                if app.pending.is_none() && !exchange.opened.is_empty() && area.width >= 46 {
                    action(
                        if active == Some(turn) {
                            " F5 Keep "
                        } else {
                            "   Keep  "
                        },
                        Target::Keep(turn),
                    );
                }
            }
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
