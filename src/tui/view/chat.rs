use super::*;
use crate::tui::chat::Focus;
use std::sync::atomic::Ordering;

pub(in crate::tui) fn chat_width(app: &App, width: u16) -> u16 {
    if app.welcome() && app.prompt.is_none() {
        width.min(HOME_WIDTH)
    } else {
        width
    }
}

pub(super) fn draw(frame: &mut Frame, app: &mut App, screen: Rect) {
    let compact = screen.height < 17;
    let home = app.welcome() && app.prompt.is_none();
    let width = chat_width(app, screen.width);
    let height = if home {
        screen.height.min(28)
    } else {
        screen.height
    };
    let area = Rect::new(
        (screen.width - width) / 2,
        (screen.height - height) / 2,
        width,
        height,
    );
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
            3 + u16::from(area.height >= 22)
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
            "all notes and tasks".into()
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
        if app.chat.history.turns.is_empty() && reader.height >= 8 {
            let keys = app.chat.history.scope.keys().unwrap_or(&app.keys);
            if !keys.is_empty() {
                let title = if app.chat.history.scope.keys().is_some() {
                    "Selected notes"
                } else if app.query.is_some() {
                    "Library search results"
                } else {
                    "Recent in Library"
                };
                frame.render_widget(Line::from(title.fg(MUTED).bold()), row(reader, 2));
                for (i, key) in keys.iter().take(5).enumerate() {
                    frame.render_widget(
                        Line::from(key_label(key, reader.width, 0).fg(INK)),
                        row(reader, 3 + i as u16),
                    );
                }
            }
        }
        controls::dock(frame, app, bar, status);
        return;
    }
    navigation::draw(frame, app, row(screen, 0));
    let reader = if center.height >= 8 && !home {
        let title = if app.chat.catchup.is_some() {
            if app.chat.focus == Focus::Changes {
                "▸ Changes"
            } else {
                "Changes"
            }
        } else if app.chat.sending.is_some() {
            "Live conversation"
        } else {
            "Conversation"
        };
        frame.render_widget(panel(title), center);
        inset(center, if narrow { 2 } else { 3 }, 1)
    } else {
        reader
    };
    app.page_size = reader.height;
    if app.chat.catchup.is_some() {
        catchup::draw(frame, app, tools, reader);
    } else {
        toolbar(frame, app, tools, narrow);
        if home {
            welcome(frame, app, center);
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
    let home = app.welcome();
    let checking = app.pending.is_some();
    let stopping = app.stopping();
    let first = app.first_note();
    let new_note = if app.draft.text.is_empty() {
        "^S New note"
    } else {
        "^S Resume note"
    };
    let mut action = button_row(frame, &mut app.targets, tools, tools.x + 2);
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
            if tools.width < 80 {
                action("F1 Setup", Target::Key(F(1)), SKY);
            }
            return;
        }
        if home && tools.width >= 56 {
            action(new_note, Target::Control('s'), SKY);
            action("^F Import", Target::Control('f'), SKY);
            if !app.chat.draft.text.is_empty() {
                action("F1 Setup", Target::Key(F(1)), SKY);
                return;
            }
        }
        if app.chat.history.turns.iter().any(|t| t.pending()) {
            action("^Q Review", Target::Control('q'), GOLD);
        }
        if app.chat.history.undoable().is_some() {
            action("^Z Undo", Target::Control('z'), SKY);
        }
        if !app.chat.own_draft().is_empty() && !app.chat.is_recheck() {
            action("F9 Save as note", Target::Key(F(9)), SKY);
        }
        action(
            if tools.width >= 70 {
                "F4 Find in notes"
            } else {
                "F4 Find"
            },
            Target::Key(F(4)),
            SKY,
        );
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
        } else {
            action(new_note, Target::Control('s'), SKY);
        }
    }
}

fn message(frame: &mut Frame, app: &mut App, status: Rect, narrow: bool) {
    let agent = &app.agent;
    let (message, color) = if !app.notice.is_empty() {
        (excerpt(&app.notice, status.width.saturating_sub(4)), GOLD)
    } else if !matches!(app.chat.focus, Focus::Draft | Focus::Changes) {
        let hint = match app.chat.focus {
            Focus::Starter(_) => "Choose action",
            Focus::Scope => "Choose scope",
            Focus::Agent => "Choose agent",
            Focus::History if app.chat.history.temporary => "Start saved chat",
            Focus::History => "Start temporary chat",
            Focus::Submit | Focus::Draft | Focus::Changes => "Activate button",
        };
        (format!("Enter {hint}  ·  Esc type"), SKY)
    } else if let Some(changes) = &app.chat.catchup {
        catchup::status(changes, app, narrow)
    } else if app.first_note() {
        (
            if narrow {
                "Enter review · ^N new line · Offline"
            } else {
                "Enter review  ·  Ctrl+S save options  ·  Ctrl+N new line  ·  Works offline"
            }
            .into(),
            MINT,
        )
    } else if app.pending.is_some() {
        let opened = app.progress.opened.load(Ordering::Relaxed);
        let pages = app.progress.pages.load(Ordering::Relaxed);
        (
            format!(
                "{} · {} effort · {}s · {} notes · {} pages",
                agent.name,
                agent.effort,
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
            "Enter send  ·  Ctrl+N new line  ·  Esc Library".into(),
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
        let caption = if let Some(item) = catching.and_then(|c| c.focus()) {
            format!("Question about {}", key_label(&item.key, bar.width, 28))
        } else if first {
            "Local note · Type here".to_string()
        } else {
            "Question".to_string()
        };
        let active = focus == Focus::Draft;
        let tint = if active { MINT } else { EDGE };
        let hint = if active {
            if catching.is_some() {
                " Shift Tab browse "
            } else {
                " Tab controls "
            }
        } else if focus == Focus::Changes {
            " Tab to edit "
        } else {
            " Esc to type "
        };
        panel = super::panel(&format!("{} {caption}", if active { "▸" } else { " " }))
            .bg(RAIL)
            .border_style(tint)
            .title_bottom(Line::from(hint.fg(MUTED)).right_aligned());
    }
    frame.render_widget(panel, bar);
    let inner = inset(bar, 2, u16::from(!compact));
    let [editor, _, buttons] = Layout::vertical([
        Min(1),
        Length(u16::from(frame.area().height >= 22)),
        Length(1),
    ])
    .areas(inner);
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
        frame.render_widget(
            Line::from(format!(" {placeholder}").fg(MUTED)),
            row(editor, 0),
        );
    } else {
        // Keep drag selection inside the editable text, away from the buttons.
        app.targets.push((editor, Target::Reader));
    }
    controls::input_rows(
        frame,
        &mut app.targets,
        &app.chat.draft,
        editor,
        focus == Focus::Draft,
    );
    let submit = if first {
        " Create note "
    } else if busy {
        if app.stopping() {
            " Stopping "
        } else {
            " ^X Stop "
        }
    } else {
        " Send "
    };
    let right = buttons.right() - submit.len() as u16;
    let send = Rect::new(right, buttons.y, submit.len() as u16, 1);
    let label = if busy && app.stopping() {
        submit.fg(MUTED)
    } else if busy {
        submit.fg(PAPER).bg(ROSE).bold()
    } else if focus == Focus::Submit {
        submit.fg(PAPER).bg(GOLD).bold().underlined()
    } else if !first && app.chat.draft.text.trim().is_empty() {
        submit.fg(MUTED)
    } else {
        submit.fg(PAPER).bg(MINT).bold()
    };
    frame.render_widget(Line::from(label), send);
    if !busy {
        app.targets.push((send, Target::Key(Enter)));
    } else if !app.stopping() {
        app.targets.push((send, Target::Control('x')));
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
    } else if bar.width >= 56 {
        "History on"
    } else {
        "History"
    };
    let name = app.agent.name;
    let scope = if catching.is_some() && bar.width >= 70 {
        "Access: all notes".into()
    } else if app.chat.history.scope.keys().is_none() {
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
        let padded = gap >= 3;
        let pad = u16::from(padded);
        let hit = Rect::new(x - pad, buttons.y, width + 2 * pad, 1);
        let label = if padded {
            format!(" {label} ")
        } else {
            label.to_owned()
        };
        let style = if focus == field {
            label.fg(PAPER).bg(GOLD).bold().underlined()
        } else if busy {
            label.fg(MUTED)
        } else if field == Focus::History && app.chat.history.temporary {
            label.fg(GOLD).bg(BUTTON).bold()
        } else {
            label.fg(SKY).bg(BUTTON).bold()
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
    let draft = !app.chat.draft.text.is_empty() && !empty;
    let roomy = area.height >= 12;
    let tasks = !empty
        && app.chat.history.scope.keys().is_none()
        && app.work.items.iter().any(|r| r.outstanding());
    let split = !empty && area.width >= 76 && area.height >= 9;
    let at = if roomy {
        area.height.saturating_sub(if empty { 12 } else { 14 }) / 2
    } else {
        0
    };
    let body = Rect::new(area.x, area.y + at, area.width, area.height - at);
    let mut card = body;
    card.height = body.height.min(if roomy { 12 } else { 9 });
    let [main, side] = if split {
        Layout::horizontal([Percentage(56), Min(1)])
            .spacing(1)
            .areas(card)
    } else {
        [card, Rect::default()]
    };
    let title = if draft {
        "Draft actions"
    } else {
        "Quick actions"
    };
    let content = if main.height >= 8 {
        frame.render_widget(panel(title), main);
        inset(main, 2, 1)
    } else {
        inset(main, 2, 0)
    };
    let first = u16::from(roomy);
    // Keep every keyboard action visible when a long draft leaves only three rows.
    let start =
        (first + if content.height >= 6 { 3 } else { 2 }).min(content.height.saturating_sub(3));
    let stride = if roomy { 2 } else { 1 };
    if split {
        let title = if app.chat.history.scope.keys().is_some() {
            "Selected notes"
        } else if app.query.is_some() {
            "Library search results"
        } else {
            "Recent in Library"
        };
        frame.render_widget(panel(title), side);
        let list = inset(side, 2, 1);
        frame.render_widget(Line::from("Open a note".fg(INK).bold()), row(list, first));
        frame.render_widget(
            Line::from("Esc to return from a note".fg(MUTED)),
            row(list, first + 1),
        );
        let keys = app.chat.history.scope.keys().unwrap_or(&app.keys);
        for (i, key) in keys.iter().take(3).enumerate() {
            let hit = row(list, start + i as u16 * stride);
            let task = if app.work.items.iter().any(|r| r.key == *key) {
                "Task · "
            } else {
                ""
            };
            let name = key_label(key, hit.width, 6 + task.chars().count());
            frame.render_widget(
                Line::from(format!("  {task}{name}").fg(SKY).bold()).bg(BUTTON),
                hit,
            );
            frame.render_widget(Line::from(" › ".fg(SKY)).right_aligned(), hit);
            app.targets.push((hit, Target::Read(key.clone())));
        }
    }
    {
        let title = if empty {
            "Welcome to BRN 2"
        } else if draft {
            "Keep working on your question"
        } else {
            "What would you like to know?"
        };
        if start > first {
            frame.render_widget(Line::from(title.fg(INK).bold()), row(content, first));
        }
        let hint = if empty {
            "Start with a note or import a file."
        } else if app.chat.history.temporary {
            "Temporary · no history, no new memories."
        } else if app.chat.history.scope.keys().is_none() {
            "BRN may remember preferences you share."
        } else {
            "Selected notes only · no new memories."
        };
        if start > first + 1 {
            frame.render_widget(Line::from(hint.fg(MUTED)), row(content, first + 1));
        }
        if roomy && empty {
            frame.render_widget(
                Line::from("Then ask a question about it.".fg(MUTED)),
                row(content, first + 2),
            );
        }
        for (i, title) in app.starters().into_iter().enumerate() {
            let y = start + i as u16 * stride;
            if y >= content.height {
                break;
            }
            let mut hit = row(content, y);
            hit.width = hit.width.min(58);
            let selected = app.chat.focus == Focus::Starter(i);
            let (bg, fg) = if selected {
                (GOLD, PAPER)
            } else {
                (BUTTON, SKY)
            };
            frame.render_widget(Block::default().bg(bg), hit);
            let prefix = if selected { "▸ " } else { "  " };
            frame.render_widget(Line::from(format!("{prefix}{title}").fg(fg).bold()), hit);
            if hit.width as usize >= Span::raw(title).width() + 6 {
                frame.render_widget(Line::from(" › ".fg(fg).bold()).right_aligned(), hit);
            }
            app.targets.push((hit, Target::Starter(i)));
        }
        if roomy {
            let hint = if matches!(app.chat.focus, Focus::Starter(_)) {
                "↑ ↓ Choose · Enter select · Esc type"
            } else if app.chat.draft.text.is_empty() && app.chat.focus == Focus::Draft {
                "↑ ↓ Choose · Type to write · ? Help"
            } else {
                "Shift Tab for actions"
            };
            frame.render_widget(Line::from(hint.fg(MUTED)), row(content, 9));
        }
    }
    if tasks && body.height >= card.height + 3 {
        let below = Rect::new(body.x, card.bottom(), body.width, body.height - card.height);
        super::work::welcome(frame, app, below);
    } else if !split && !empty && body.height >= card.height + 2 {
        open_notes(frame, app, row(inset(body, 2, 0), card.height + 1));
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
    let mut actions = if turn.sources().next().is_none() && width >= 60 {
        15
    } else {
        10
    };
    if cfg!(target_os = "macos") {
        actions += 7;
        if !turn.opened.is_empty() && width >= 46 {
            actions += if width >= 60 { 17 } else { 9 };
        }
    }
    actions
}

pub(super) fn live(
    lines: &mut Text<'static>,
    progress: &crate::agent::Progress,
    elapsed: std::time::Duration,
    area: Rect,
    markdown: bool,
    show_answer: bool,
) {
    if progress.cancel.load(Ordering::Acquire) {
        lines.push_line("Stopping…".fg(GOLD).bold());
        return;
    }
    let live = progress.live.lock().unwrap();
    let spinner = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
    let tick = (elapsed.as_millis() / 100) as usize % spinner.len();
    let stage = if live.stage.is_empty() {
        "Connecting"
    } else {
        live.stage
    };
    lines.push_line(
        format!("{} {}  ·  {}s", spinner[tick], stage, elapsed.as_secs())
            .fg(LILAC)
            .bold(),
    );
    let keep = if area.height >= 12 { 4 } else { 1 };
    for event in &live.activity[live.activity.len().saturating_sub(keep)..] {
        lines.push_line(Line::from(vec![
            "  • ".fg(MINT),
            excerpt(event, area.width.saturating_sub(4)).fg(MUTED),
        ]));
    }
    if !live.summary.trim().is_empty() && live.partial.is_empty() && show_answer {
        let summary = live
            .summary
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let width = area.width.saturating_mul(2).saturating_sub(12);
        let start = summary
            .char_indices()
            .rev()
            .nth(usize::from(width))
            .map_or(0, |(i, _)| i);
        let prefix = if start == 0 {
            "Summary  "
        } else {
            "Summary  …"
        };
        lines.push_line(Line::from(vec![
            prefix.fg(LILAC),
            label(&summary[start..]).fg(INK),
        ]));
    }
    if show_answer && !live.partial.is_empty() {
        let partial = body(&live.partial);
        drop(live);
        lines.push_line("");
        lines.extend(reader::markdown(&partial, markdown));
    }
}

fn question_lines(question: &str, width: u16) -> Text<'static> {
    let mut result = Text::default();
    for line in format!("› {}", body(question)).lines() {
        if line.starts_with("> ") && Span::raw(line).width() > usize::from(width) {
            let mut input = crate::tui::Input::default();
            input.insert(line);
            for range in input
                .rows(width.into())
                .0
                .into_iter()
                .filter(|r| !r.is_empty())
            {
                result.push_line(format!(
                    "{}{}",
                    input.continuation(range.start),
                    &line[range]
                ));
            }
        } else {
            result.push_line(line.to_owned());
        }
    }
    result.fg(SKY).bold()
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
        header.push_line("Your question".fg(MUTED).bold());
        header.extend(question_lines(&turn.question, area.width));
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
                if is_answer && app.markdown && line.width() > usize::from(area.width) {
                    // Keep a short citation intact when it crosses the right margin.
                    let mut used = 0;
                    let width = usize::from(area.width);
                    for i in 0..line.spans.len() {
                        let span = &line.spans[i];
                        let cells = span.width();
                        if used + cells > width {
                            if cells <= width
                                && span.content.starts_with("[[")
                                && span.content.ends_with("]]")
                            {
                                let tail = line.spans.split_off(i);
                                text.push(line);
                                line = Line::from(tail);
                            }
                            break;
                        }
                        used += cells;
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
        lines.extend(question_lines(&request.input.text, area.width));
        lines.push_line("");
        live(
            &mut lines,
            &app.progress,
            app.started.elapsed(),
            area,
            app.markdown,
            true,
        );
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
            frame.render_widget(
                Line::from(" Save my words ".fg(SKY).bg(BUTTON).bold()),
                rect,
            );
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
        let exchange = &chat.history.turns[turn];
        let updates = chat.checks.get(turn, exchange, &app.db, &app.work);
        let changed = updates.is_some_and(|u| !u.is_empty());
        if range.end < chat.scroll + usize::from(area.height) {
            let line = row(area, (range.end - chat.scroll) as u16);
            let mut x = line.right() - answer_actions_width(exchange, area.width) as u16;
            let mut action = |name: &'static str, target| {
                let hit = Rect::new(x, line.y, name.len() as u16, 1);
                let color = if matches!(target, Target::AnswerSources(_)) && changed {
                    GOLD
                } else {
                    SKY
                };
                frame.render_widget(Line::from(name.fg(color).bg(BUTTON).bold()), hit);
                app.targets.push((hit, target));
                x = hit.right();
            };
            if exchange.sources().next().is_some() {
                let label = if changed { "! Sources " } else { " Sources  " };
                action(label, Target::AnswerSources(turn));
            } else {
                action(
                    if area.width >= 60 {
                        " F4 Find notes "
                    } else {
                        " F4 Find  "
                    },
                    Target::Key(F(4)),
                );
            }
            if cfg!(target_os = "macos") {
                action(" Copy  ", Target::CopyAnswer(turn));
                if app.pending.is_none() && !exchange.opened.is_empty() && area.width >= 46 {
                    action(
                        if area.width >= 60 && active == Some(turn) {
                            " F5 Keep article "
                        } else if area.width >= 60 {
                            "    Keep article "
                        } else if active == Some(turn) {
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
        app.targets.extend(reader::citations(
            frame,
            rows,
            Some(turn),
            app.markdown,
            updates,
            opened,
        ));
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
