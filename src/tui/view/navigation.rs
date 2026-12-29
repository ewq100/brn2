use super::*;
use crate::tui::navigation::Destination::*;

// Keep the routes fixed, including the space for the unread indicator.
// Reserve More before adding any optional shortcuts.
pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let current = if app.inspecting_answer()
        || app
            .trail
            .first()
            .is_some_and(|visit| visit.results.is_some() && visit.from == Page::Chat)
    {
        Ask
    } else {
        app.destination()
    };
    frame.render_widget(Block::default().bg(RAIL), area);
    let width = area.width.min(HOME_WIDTH);
    let area = Rect::new(area.x + (area.width - width) / 2, area.y, width, 1);
    let mut x = area.x;
    let wide = area.width >= 76;
    let logo = if app.recovered {
        " Copy "
    } else if area.width >= 56 {
        " BRN 2 "
    } else {
        ""
    };
    let tint = if app.recovered { GOLD } else { MINT };
    frame.render_widget(Line::from(logo.fg(tint).bold()), area);
    x += logo.len() as u16;
    for (_, name, route) in crate::tui::navigation::TABS {
        let name = match route {
            CatchUp if app.work.unseen => "Catch up •",
            _ => name,
        };
        let text = if area.width < 56 && app.recovered {
            name.trim_end().to_owned()
        } else if wide && current == route {
            format!("▸ {name}  ")
        } else if wide {
            format!(" [{name}] ")
        } else if current == route {
            format!("▸{name} ")
        } else {
            format!(" {name} ")
        };
        let gap = if route == CatchUp && !app.work.unseen && (area.width >= 56 || !app.recovered) {
            2
        } else {
            0
        };
        let rect = Rect::new(x, area.y, Span::raw(&text).width() as u16, 1);
        let color = match route {
            CatchUp if app.chat.history.scope.keys().is_some() || app.pending.is_some() => MUTED,
            CatchUp if app.work.unseen => GOLD,
            Work if app.pending.is_some() => MUTED,
            _ => SKY,
        };
        let label = if current == route {
            text.fg(PAPER).bg(MINT).bold()
        } else {
            text.fg(color).bold()
        };
        frame.render_widget(Line::from(label), rect);
        app.targets.push((rect, Target::Navigate(route)));
        x = rect.right() + gap + u16::from(area.width < 56 && app.recovered);
    }
    let (more, action) = if app.prompt == Some(Prompt::Ask) {
        (if wide { " Esc Pause " } else { " Esc " }, Target::Key(Esc))
    } else {
        (
            if area.width >= 60 {
                "Ctrl+P More"
            } else if !app.recovered || area.width >= 46 {
                "^P More"
            } else {
                " More "
            },
            Target::Control('p'),
        )
    };
    let menu = Rect::new(
        area.right() - more.len() as u16,
        area.y,
        more.len() as u16,
        1,
    );
    frame.render_widget(Line::from(more.fg(INK).bg(BUTTON).bold()), menu);
    app.targets.push((menu, action));
    let mut space = Rect::new(x, area.y, menu.x.saturating_sub(x), 1);
    if app.prompt.is_none() && area.width >= 50 {
        let extra = if app.first_note() && area.width >= 80 {
            (" F1 Setup ", '1')
        } else {
            (" New chat ", 'd')
        };
        for (text, key) in [(" Chats ", 'R'), extra] {
            if key != 'R' && !matches!(current, Ask | CatchUp) {
                break;
            }
            let width = text.len() as u16;
            let gap = u16::from(wide && key == 'R');
            if space.width < width + gap {
                break;
            }
            space.width -= width + gap;
            let hit = Rect::new(space.right(), area.y, width, 1);
            let enabled = app.pending.is_none() && (key != 'd' || !app.chat.has_drafts());
            frame.render_widget(
                Line::from(if enabled {
                    text.fg(SKY).bg(BUTTON).bold()
                } else {
                    text.fg(MUTED)
                }),
                hit,
            );
            app.targets.push((hit, Target::Chat(key)));
        }
    }
    if space.width >= 13 {
        let folder = app.dir.file_name().unwrap_or_default().to_string_lossy();
        if folder.eq_ignore_ascii_case("brn2") {
            return;
        }
        let name = key_label(&folder, space.width, 4);
        frame.render_widget(
            Line::from(format!("{name}  ").fg(MUTED)).right_aligned(),
            space,
        );
    }
}

// Other destinations keep their own keyboard shortcuts. The strip takes
// the user back to the same editor, including a change under discussion.
pub(super) fn draft_strip(frame: &mut Frame, app: &mut App, mut area: Rect) -> Rect {
    if area.height < 18 || app.chat.draft.text.is_empty() {
        return area;
    }
    area.height -= 1;
    let strip = row(area, area.height);
    let route = if app.chat.catchup.is_some() {
        CatchUp
    } else {
        Ask
    };
    let preview = app
        .chat
        .draft
        .text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default();
    let label = if app.chat.local_draft {
        "  Resume note ›  "
    } else {
        "  Resume chat ›  "
    };
    let text = Line::from(vec![
        label.fg(MINT).bold(),
        excerpt(preview, strip.width - 23).fg(INK),
    ]);
    frame.render_widget(Block::default().bg(RAIL), strip);
    frame.render_widget(text, strip);
    app.targets.push((strip, Target::Navigate(route)));
    area
}
