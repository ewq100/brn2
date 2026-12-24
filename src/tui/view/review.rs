use super::*;
use crate::tui::review::Review;

// Word highlights are presentation only. The save always uses the exact
// byte range in the original revision, including its line endings.
fn passages(work: &Review, lines: &mut Text<'static>, compact: bool) {
    use similar::{ChangeTag, TextDiff, utils::TextDiffRemapper};

    let p = &work.proposal;
    let original = &work.original.text;
    let prefix = original[..p.offset].rsplit('\n').next().unwrap_or("");
    let suffix = original[p.offset + p.before.len()..]
        .split('\n')
        .next()
        .unwrap_or("");
    let before = p.before.replace("\r\n", "\n");
    let compare = !work.editing || work.explaining;
    let after = if compare { &work.text.text } else { &before };
    let diff = TextDiff::configure()
        .timeout(std::time::Duration::from_millis(40))
        .diff_words(&before, after);
    let slices = TextDiffRemapper::from_text_diff(&diff, &before, after);
    for (heading, sign, color, side, text) in [
        ("Original", "− ", ROSE, ChangeTag::Delete, &before),
        ("Proposed", "+ ", MINT, ChangeTag::Insert, after),
    ] {
        if side == ChangeTag::Insert {
            if !compare {
                break;
            }
            if !compact {
                lines.push_line("");
            }
        }
        lines.push_line(heading.fg(color).bold());
        let mut line = Line::from("  ");
        line.push_span(body(prefix).fg(MUTED));
        for (tag, chunk) in diff.ops().iter().flat_map(|op| slices.iter_slices(op)) {
            if tag != ChangeTag::Equal && tag != side {
                continue;
            }
            for part in chunk.split_inclusive('\n') {
                let piece = body(part.trim_end_matches('\n'));
                if tag == side {
                    line.spans[0] = sign.fg(color).bold();
                    line.push_span(piece.fg(color).bold());
                } else {
                    line.push_span(piece.fg(INK));
                }
                if part.ends_with('\n') {
                    lines.push_line(line);
                    line = Line::from("  ");
                }
            }
        }
        if text.is_empty() && prefix.is_empty() && suffix.is_empty() {
            line.push_span("(empty)".fg(MUTED));
        }
        line.push_span(body(suffix).fg(MUTED));
        lines.push_line(line);
    }
}

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let work = app.review.as_mut().unwrap();
    let compact = area.height < 17;
    let editing = work.editing;
    let blocked = work.conflict.is_some();
    let undo = work.undo;
    let input_height = if editing {
        let (rows, _, _) = work.input().rows((area.width - 4).into());
        let h = rows.len().clamp(2, 10) as u16 + if compact { 1 } else { 2 };
        h.min(area.height - 6)
    } else {
        0
    };
    let [header, center, field, status, footer] = Layout::vertical([
        Length(1),
        Min(3),
        Length(input_height),
        Length(1),
        Length(1),
    ])
    .areas(area);
    let p = &work.proposal;
    let (mode, tint) = if blocked {
        ("Conflict", ROSE)
    } else if editing {
        ("Edit", SKY)
    } else if undo {
        ("Undo", GOLD)
    } else {
        ("Review", LILAC)
    };
    let title = format!(" {mode} ");
    let version = format!("  ·  v{}", p.base);
    let name = key_label(&p.key, area.width, title.len() + version.len() + 4);
    frame.render_widget(Block::default().bg(RAIL), header);
    frame.render_widget(
        Line::from(vec![
            title.bg(tint).fg(PAPER).bold(),
            format!("  {name}").fg(INK).bold(),
            version.fg(MUTED),
        ]),
        header,
    );
    let mut lines = Text::default();
    if let Some(reason) = &work.conflict {
        lines.push_line("Nothing saved".fg(ROSE).bold());
        lines.extend(Text::raw(body(reason)).fg(INK));
        lines.push_line("");
    } else if !compact {
        lines.push_line("");
    }
    passages(work, &mut lines, compact);
    if !work.reason().is_empty() && !(editing && work.explaining) {
        if !compact {
            lines.push_line("");
        }
        lines.push_line("Reason".fg(SKY).bold());
        lines.extend(Text::raw(body(work.reason())).fg(INK));
    }
    if let Some(i) = work.turn {
        let turn = &app.chat.history.turns[i];
        let by = if work.dirty() {
            " · edited by you"
        } else {
            ""
        };
        lines.push_line("");
        lines.push_line(
            format!(
                "{}  /  {}  ·  {}{by}",
                label(&turn.agent),
                label(&turn.model),
                label(&turn.effort)
            )
            .fg(MUTED),
        );
        let opened = turn
            .opened
            .iter()
            .filter(|s| s.key != p.key)
            .map(|s| format!("{}@{}", label(&s.key), s.revision))
            .collect::<Vec<_>>();
        if !opened.is_empty() {
            lines.push_line(format!("Also opened  ·  {}", opened.join("  ·  ")).fg(MUTED));
        }
        for warning in &turn.warnings {
            lines.extend(Text::raw(body(warning)).fg(GOLD));
        }
    }
    let center = inset(center, 2, 0);
    app.page_size = center.height;
    let (page, max) = reader::viewport(lines, center, &mut work.scroll, None);
    frame.render_widget(page, center);
    app.targets.push((center, Target::Reader));
    let caption = if work.explaining {
        "Reason · optional"
    } else {
        "Replacement"
    };
    let hint = if !app.notice.is_empty() {
        label(&app.notice)
    } else if blocked {
        "Changed since review · cannot apply".into()
    } else if editing {
        "Enter to review · edits stay local".into()
    } else if undo {
        "Undo creates a new revision.".into()
    } else if app.chat.history.temporary {
        "Apply saves text · no chat history".into()
    } else {
        "Only this document will change.".into()
    };
    let more = if max == 0 {
        String::new()
    } else {
        format!(" {} / {} ", work.scroll + 1, max + 1)
    };
    let [notice, offset] = Layout::horizontal([Min(1), Length(more.len() as u16)]).areas(status);
    frame.render_widget(
        Line::from(format!(" {hint}").fg(if blocked || !app.notice.is_empty() {
            GOLD
        } else {
            MUTED
        })),
        notice,
    );
    frame.render_widget(Line::from(more.fg(MUTED)), offset);
    let explaining = work.explaining;
    let rewrite = editing && work.can_rewrite();
    let at_end = work.scroll == max;
    if editing {
        controls::editor(frame, app, field, caption.into(), SKY);
    }
    frame.render_widget(Block::default().bg(RAIL), footer);
    let mut x = 1;
    let mut action = |target: Target, label: &str, color| {
        let width = Span::raw(label).width() as u16;
        if x + width <= footer.width {
            let item = Rect::new(x, footer.y, width, 1);
            frame.render_widget(Line::from(label.fg(color).bold()), item);
            app.targets.push((item, target));
            x += width + 2;
        }
    };
    if editing {
        action(Target::Key(Enter), "Enter Review", MINT);
        action(
            Target::Key(Tab),
            if explaining {
                "Tab Text"
            } else if footer.width < 52 {
                "Tab Why"
            } else {
                "Tab Reason"
            },
            SKY,
        );
    } else if !blocked {
        action(
            Target::Key(Char('a')),
            if undo { "a Undo" } else { "a Apply" },
            MINT,
        );
        if !undo {
            action(Target::Key(Char('e')), "e Edit", SKY);
        }
    }
    action(
        Target::Key(Esc),
        if editing && footer.width < 52 {
            "Esc"
        } else {
            "Esc Back"
        },
        INK,
    );
    if rewrite {
        action(Target::Control('r'), "^R Rewrite", LILAC);
    }
    if !editing && cfg!(target_os = "macos") {
        action(Target::Key(Char('y')), "y Copy", SKY);
    }
    if max > 0 && !editing {
        if !at_end {
            action(Target::Key(PageDown), "PgDn", MUTED);
        }
        action(Target::Key(PageUp), "PgUp", MUTED);
    }
}
