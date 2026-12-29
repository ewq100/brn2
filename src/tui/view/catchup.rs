use super::*;
use crate::{
    Failure, Notes,
    notes::catchup::{Item, Period},
    tui::catchup::{Action, CatchUp, Detail, quote},
};

pub(super) fn status(changes: &CatchUp, app: &App, narrow: bool) -> (String, Color) {
    if changes.clock != app.work.clock {
        ("Library updated · F5 Refresh".into(), GOLD)
    } else if app.chat.focus == crate::tui::chat::Focus::Draft {
        ("Enter send  ·  Shift Tab browse".into(), SKY)
    } else if changes.detail.is_some() && narrow {
        ("Scroll to read  ·  Esc back".into(), MUTED)
    } else if changes.detail.is_some() {
        (
            "← → Changes  ·  Enter open  ·  Tab edit  ·  Esc back".into(),
            MUTED,
        )
    } else if changes.period != Period::New {
        ("Saved on this local day · browsing only".into(), MUTED)
    } else if changes.can_mark() {
        (
            match changes.report.items.len() {
                0 => "Mark reviewed starts here.".into(),
                1 => "Enter open  ·  Tab edit question  ·  F11 mark reviewed".into(),
                n if narrow => format!("Enter open · Tab edit · Marks all {n}"),
                n => {
                    format!(
                        "↑ ↓ Browse  ·  Enter open  ·  Tab edit question  ·  F11 reviews all {n}"
                    )
                }
            },
            MUTED,
        )
    } else {
        ("Type a question or return to chat.".into(), MUTED)
    }
}

fn headline(row: &Item, today: &str) -> (String, Color) {
    if let Some(a) = &row.attention {
        if !a.changed_sources.is_empty() {
            return (
                if row.work_status.is_some() {
                    "Check evidence"
                } else {
                    "Check sources"
                }
                .into(),
                GOLD,
            );
        }
        let by = a.by.as_deref().unwrap_or_default();
        let action = if a.waiting_for.is_some() {
            "Follow up"
        } else {
            "Due"
        };
        return (
            if by == today {
                format!("{action} today")
            } else {
                format!("{action} · {by}")
            },
            if by < today { ROSE } else { GOLD },
        );
    }
    if let Some(status) = row.work_status {
        use crate::notes::work::Status;
        return match status {
            Status::Done => ("Marked done".into(), MINT),
            Status::Cancelled => ("Cancelled".into(), MUTED),
            Status::Mine => ("Your task".into(), SKY),
            Status::Waiting => ("Waiting".into(), LILAC),
            Status::Review => ("Check evidence".into(), GOLD),
        };
    }
    if row.previous.is_none() && row.saves > 1 {
        ("Added & edited".into(), SKY)
    } else if row.new_note() {
        ("Added".into(), MINT)
    } else {
        ("Edited".into(), SKY)
    }
}

fn context(row: &Item) -> String {
    if let Some(a) = &row.attention
        && let Some(name) = &a.waiting_for
    {
        if row.work_status.is_some() && row.key.starts_with("Work-") {
            return format!("Waiting on {name}");
        }
        return format!("Waiting on {name}  ·  {}", row.key);
    }
    if let Some(line) = &row.preview {
        return line.clone();
    }
    if row.work_status.is_some() {
        return if row.key.starts_with("Work-") {
            format!("Task · v{}", row.revision)
        } else {
            row.key.clone()
        };
    }
    if row.title == row.key {
        String::new()
    } else {
        row.title.clone()
    }
}

// Only the selected row loads full bodies. Old and new always refer to the
// two saved endpoints, even if a newer revision has arrived since.
pub(in crate::tui) fn change_detail(
    db: &Notes,
    row: &Item,
    markdown: bool,
) -> Result<Detail, Failure> {
    let mut lines = Text::default();
    if let Some(a) = &row.attention {
        let why = if !a.changed_sources.is_empty() {
            format!(
                "Check {} against newer evidence · {}",
                if row.work_status.is_some() {
                    "the completion"
                } else {
                    "this note"
                },
                label(&a.changed_sources.join(", "))
            )
        } else if let Some(name) = &a.waiting_for {
            format!(
                "Follow up with {} · {}",
                label(name),
                a.by.as_deref().unwrap_or_default()
            )
        } else {
            format!(
                "Due {} · Your next step",
                a.by.as_deref().unwrap_or_default()
            )
        };
        lines.push_line(why.fg(GOLD).bold());
    }
    let quoted = if let Some(v) = row.comparison_base() {
        if row.previous.is_none() {
            lines.push_line("New note · changes since the first save".fg(SKY));
        }
        comparison(
            db,
            &row.key,
            v,
            row.revision,
            &mut lines,
            row.previous.is_none().then_some(markdown),
        )?
    } else {
        lines.extend(reader::markdown(
            &body(&db.text_at(&row.key, row.revision)?),
            markdown,
        ));
        None
    };
    if let Some(at) = &row.local_time {
        lines.push_line(format!("Saved {at} · local time").fg(MUTED));
    }
    Ok(Detail {
        lines: lines.into(),
        quote: quoted,
    })
}

pub(in crate::tui) fn comparison(
    db: &Notes,
    key: &str,
    from: i64,
    to: i64,
    lines: &mut Text<'static>,
    new_note_markdown: Option<bool>,
) -> Result<Option<crate::notes::Quote>, Failure> {
    let old = body(&db.text_at(key, from)?);
    let new = body(&db.text_at(key, to)?);
    if old == new {
        if let Some(markdown) = new_note_markdown {
            lines.push_line("Restored to the first save".fg(MUTED));
            lines.extend(reader::markdown(&new, markdown));
        } else {
            lines.push_line("No visible text changes between these versions.".fg(GOLD));
        }
        return Ok(None);
    }
    evidence::diff_lines(lines, &old, &new, false);
    let quoted = quote(key, from, to, lines);
    // Keep the original +/- in the quote. The screen draws these in a
    // separate column so all wrapped rows align with their first row.
    for line in &mut lines.lines {
        if let [span] = &mut line.spans[..] {
            for sign in ["+ ", "− "] {
                if span.content.starts_with(sign) {
                    span.content.to_mut().drain(..sign.len());
                    line.style = span.style;
                    break;
                }
            }
        }
    }
    Ok(quoted)
}

pub(super) fn draw_comparison(frame: &mut Frame, app: &mut App, area: Rect) {
    let panel = app.comparison.as_mut().unwrap();
    let area = inset(area, 2, 0);
    let allowed = app.chat.history.allows(&panel.key);
    let hint = if !app.notice.is_empty() {
        label(&app.notice)
    } else if app.prompt.is_some() {
        "Saved versions · Esc returns to your unsaved edit".into()
    } else if !allowed {
        "Local only · outside this chat".into()
    } else {
        String::new()
    };
    let [title, legend, space, notice, page, bar] = Layout::vertical([
        Length(1),
        Length(1),
        Length(1),
        Length(u16::from(!hint.is_empty())),
        Min(1),
        Length(1),
    ])
    .areas(area);
    let versions = format!("   v{} → v{}", panel.from, panel.to);
    frame.render_widget(
        Line::from(vec![
            key_label(&panel.key, title.width, Span::raw(&versions).width())
                .fg(INK)
                .bold(),
            versions.fg(SKY),
        ]),
        title,
    );
    let [earlier, later] = &panel.saved;
    frame.render_widget(format!("− Earlier  {earlier} local").fg(ROSE), legend);
    frame.render_widget(format!("+ Later    {later} local").fg(MINT), space);
    if !hint.is_empty() {
        frame.render_widget(Line::from(hint.fg(GOLD)), notice);
    }
    panel
        .detail
        .lines
        .draw_changes(frame, page, &mut panel.scroll);
    app.page_size = page.height;
    app.targets.push((page, Target::Reader));
    let mut actions = vec![("Esc", "Back", Target::Key(Esc))];
    if app.prompt.is_none()
        && allowed
        && panel.detail.quote.is_some()
        && app.work.depth.is_none()
        && app.pending.is_none()
    {
        actions.push(("Q", "Quote in chat", Target::Key(Char('Q'))));
    }
    actions.push(("↓", "More", Target::Key(PageDown)));
    actions.push(("↑", "Up", Target::Key(PageUp)));
    controls::hints(frame, &mut app.targets, bar, SKY, actions);
}

pub(super) fn draw(frame: &mut Frame, app: &mut App, tools: Rect, area: Rect) {
    let has_quote = app.chat.has_quote();
    let c = app.chat.catchup.as_mut().unwrap();
    let report = &c.report;
    let compact = area.width < 60;
    if let Some(detail) = &mut c.detail {
        let item = &report.items[c.index];
        {
            let mut action = button_row(frame, &mut app.targets, tools, 1);
            action("‹ Back", Target::Key(Esc), SKY);
            action(
                &format!(" Open v{} ", item.revision),
                Target::Catch(Action::Open(false)),
                MINT,
            );
            if c.clock != app.work.clock {
                action("F5 Refresh", Target::Key(F(5)), GOLD);
            }
            if let Some(v) = item.comparison_base() {
                action(
                    &if item.previous.is_none() {
                        format!("First v{v}")
                    } else {
                        format!("Before v{v}")
                    },
                    Target::Catch(Action::Open(true)),
                    SKY,
                );
            }
            if let Some(text) = &detail.quote {
                let label = match (
                    has_quote && app.chat.draft.text.ends_with(&text.text),
                    compact,
                ) {
                    (true, true) => "Unquote",
                    (true, false) => "Remove quote",
                    (false, true) => "Quote",
                    (false, false) => "Quote change",
                };
                action(label, Target::Catch(Action::Quote), LILAC);
            }
            action("Used by", Target::Control('l'), SKY);
            if item.saves > 1 {
                action("All saves", Target::Catch(Action::Saves), LILAC);
            }
            if item.work_status.is_some() {
                action("My work", Target::Catch(Action::Work), GOLD);
            }
            if c.index > 0 {
                action(
                    "‹ Previous",
                    Target::Catch(Action::Inspect(c.index - 1)),
                    SKY,
                );
            }
            if c.index + 1 < report.items.len() {
                action("Next ›", Target::Catch(Action::Inspect(c.index + 1)), SKY);
            }
            if tools.width >= 105 {
                action("PgUp", Target::Key(PageUp), MUTED);
                action("PgDn", Target::Key(PageDown), MUTED);
            }
        }
        let [title, page] = Layout::vertical([Length(1), Min(1)]).areas(area);
        let counts = if item.saves > 1 {
            format!("   {} saves", item.saves)
        } else {
            format!("   {} / {}", c.index + 1, report.items.len())
        };
        frame.render_widget(
            Line::from(vec![
                key_label(&item.key, title.width, counts.len())
                    .fg(INK)
                    .bold(),
                counts.fg(MUTED),
            ]),
            title,
        );
        app.page_size = page.height;
        if item.comparison_base().is_some() {
            detail.lines.draw_changes(frame, page, &mut c.scroll);
        } else {
            let (text, _) = detail.lines.page(page, &mut c.scroll);
            frame.render_widget(text, page);
        }
        app.targets.push((page, Target::Reader));
        return;
    }
    {
        let mut action = button_row(frame, &mut app.targets, tools, 1);
        action(
            if compact {
                "‹ Chat"
            } else {
                "‹ Back to chat"
            },
            Target::Key(Esc),
            SKY,
        );
        let shortcuts = tools.width >= 56;
        if c.can_mark() {
            let mark = match report.items.len() {
                _ if !shortcuts => " Mark reviewed ".to_owned(),
                0 => " F11 Mark reviewed ".to_owned(),
                n => format!(" F11 Mark reviewed ({n}) "),
            };
            action(&mark, Target::Key(F(11)), MINT);
        }
        if !report.items.is_empty() {
            action(
                if tools.width >= 76 {
                    "F4 Find changes"
                } else if shortcuts {
                    "F4 Find"
                } else {
                    "Find"
                },
                Target::Key(F(4)),
                SKY,
            );
        }
        action(
            if shortcuts { "F5 Refresh" } else { "Refresh" },
            Target::Key(F(5)),
            SKY,
        );
        if c.period == Period::New && report.last_check.is_some() && (!c.can_mark() || !compact) {
            action(
                if compact {
                    "Undo review"
                } else {
                    "F6 Undo review"
                },
                Target::Catch(Action::Undo),
                GOLD,
            );
        }
    }
    let tabs = row(area, 0);
    frame.render_widget(Block::default().bg(RAIL), tabs);
    {
        let mut tab = button_row(frame, &mut app.targets, tabs, tabs.x);
        for (period, text) in [
            (Period::New, " New "),
            (Period::Today, " Today "),
            (Period::Yesterday, " Yesterday "),
        ] {
            tab(
                text,
                Target::Catch(Action::Show(period)),
                if c.period == period { MINT } else { MUTED },
            );
        }
    }
    let n = report.items.len();
    let count = if n == 1 {
        "1 item".to_owned()
    } else {
        format!("{n} items")
    };
    let stale = c.clock != app.work.clock;
    let caption = if stale && n == 0 {
        String::new()
    } else if stale {
        "Showing earlier saves".to_owned()
    } else if c.period != Period::New {
        format!("{} · {count} saved", report.day)
    } else if let Some(last) = &report.last_check {
        let at = if last.local_time.starts_with(&report.day) {
            format!("{} today", &last.local_time[11..])
        } else {
            last.local_time.clone()
        };
        if compact {
            format!("Since {at}")
        } else {
            format!("{n} new since {at}")
        }
    } else if report.earlier_undated {
        "First check · older saves have no time".to_owned()
    } else {
        format!("First check   ·   {count}")
    };
    if !compact {
        let mut offset = tabs;
        offset.x += 32;
        offset.width -= 32;
        frame.render_widget(Line::from(caption.as_str().fg(INK)), offset);
    }
    let mut list = area;
    list.y += 1;
    list.height -= 1;
    if n == 0 {
        let at = list.height.saturating_sub(2) / 3;
        if stale {
            frame.render_widget(Line::from("Library updated".fg(GOLD).bold()), row(list, at));
            button_row(frame, &mut app.targets, row(list, at + 1), list.x)(
                "F5 Refresh",
                Target::Key(F(5)),
                SKY,
            );
            return;
        }
        let title = match c.period {
            Period::New if report.last_check.is_some() => "You're caught up",
            Period::New => "No new changes",
            Period::Today => "No tracked saves today",
            Period::Yesterday => "No tracked saves yesterday",
        };
        let note = if report.earlier_undated && report.last_check.is_none() {
            "Older saves have no recorded time."
        } else if c.period == Period::New {
            "No new saves or newly due tasks."
        } else {
            "These dates refer to saves in BRN."
        };
        frame.render_widget(Line::from(title.fg(MINT).bold()), row(list, at));
        frame.render_widget(Line::from(note.fg(MUTED)), row(list, at + 1));
        return;
    }
    if compact || list.height >= 7 {
        if let Some(split) = c.additions() {
            let added = n - split;
            let mut action = button_row(frame, &mut app.targets, row(list, 0), list.x);
            let updates = if split == 1 {
                "1 update".to_owned()
            } else {
                format!("{split} updates")
            };
            let notes = if added == 1 {
                "1 new note".to_owned()
            } else {
                format!("{added} new notes")
            };
            action(
                &updates,
                Target::Catch(Action::Jump(0)),
                if c.index < split { GOLD } else { SKY },
            );
            action(
                &notes,
                Target::Catch(Action::Jump(split)),
                if c.index >= split { GOLD } else { SKY },
            );
            if !compact {
                action("F8 Switch group", Target::Key(F(8)), MUTED);
            }
        } else {
            let heading = if compact {
                format!(
                    "{} / {n}   {}",
                    c.index + 1,
                    excerpt(&caption, list.width.saturating_sub(12))
                )
            } else if c.period == Period::New && report.items[0].attention.is_some() {
                "Needs attention first   ·   Select a row to see what changed".into()
            } else {
                "Newest saves first   ·   Select a row to see what changed".into()
            };
            frame.render_widget(Line::from(heading.fg(MUTED)), row(list, 0));
        }
        list.y += 1;
        list.height -= 1;
    }
    app.targets.push((list, Target::Reader));
    draw_list(frame, &mut app.targets, c, list, &mut app.page_size);
}

fn draw_list(
    frame: &mut Frame,
    targets: &mut Targets,
    c: &CatchUp,
    area: Rect,
    page_size: &mut u16,
) {
    let height = if area.height >= 6 { 2 } else { 1 };
    *page_size = (area.height / height).max(1);
    let count = usize::from(*page_size);
    let start = c
        .index
        .saturating_sub(count / 2)
        .min(c.report.items.len().saturating_sub(count));
    for (i, item) in c.report.items.iter().enumerate().skip(start).take(count) {
        let hit = Rect::new(
            area.x,
            area.y + (i - start) as u16 * height,
            area.width,
            height,
        );
        let selected = c.index == i;
        if selected {
            frame.render_widget(Block::default().bg(FOCUS), hit);
        }
        let (kind, color) = headline(item, &c.report.day);
        let wide = area.width >= 60;
        let when = item.local_time.as_deref().unwrap_or_default();
        let when = if when.starts_with(&c.report.day) {
            &when[11..]
        } else {
            when
        };
        let kind_width = if wide { 23 } else { 18 };
        let [left, main, time] = Layout::horizontal([
            Length(kind_width),
            Min(1),
            Length(if wide { 17 } else { 0 }),
        ])
        .areas(row(hit, 0));
        let cursor = if selected { "› " } else { "  " };
        let caption = if item.work_status.is_some() {
            &item.title
        } else {
            &item.key
        };
        frame.render_widget(
            Line::from(
                format!("{cursor}{}", excerpt(&kind, kind_width - 3))
                    .fg(color)
                    .bold(),
            ),
            left,
        );
        frame.render_widget(
            Line::from(excerpt(caption, main.width).fg(INK).bold()),
            main,
        );
        if wide {
            frame.render_widget(Line::from(when.fg(MUTED)).right_aligned(), time);
        }
        targets.push((hit, Target::Catch(Action::Inspect(i))));
        if height > 1 {
            let mut hint = row(hit, 1);
            let margin = if wide { kind_width } else { 2 };
            hint.x += margin;
            hint.width -= margin;
            if let Some(a) = &item.attention
                && !a.changed_sources.is_empty()
            {
                let mut line = Line::from("Changed  ".fg(MUTED));
                for key in &a.changed_sources {
                    let left = hint.width.saturating_sub(line.width() as u16);
                    if left < 2 {
                        break;
                    }
                    let name = key_label(key, left, 0);
                    let width = Span::raw(&name).width() as u16;
                    if let Some(index) = c.report.items.iter().position(|r| &r.key == key) {
                        targets.push((
                            Rect::new(hint.x + line.width() as u16, hint.y, width, 1),
                            Target::Catch(Action::Inspect(index)),
                        ));
                        line.push_span(name.fg(SKY).underlined());
                    } else {
                        line.push_span(name.fg(MUTED));
                    }
                    line.push_span("  ");
                }
                frame.render_widget(line, hint);
            } else {
                frame.render_widget(
                    Line::from(excerpt(&context(item), hint.width).fg(MUTED)),
                    hint,
                );
            }
        }
    }
}
