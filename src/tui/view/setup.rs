//! Local checks only. The client confirms account access on the next send.
use super::*;

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    if app.transfer.is_some() {
        return transfer(frame, app, area);
    }
    let tall = area.height >= 17;
    let [title, clients, info, actions, field, footer] = Layout::vertical([
        Length(if tall { 2 } else { 1 }),
        Length(2),
        Min(2),
        Length(1),
        Length(if tall { 3 } else { 2 }),
        Length(1),
    ])
    .areas(area);
    let [title, clients, info, actions, footer] =
        [title, clients, info, actions, footer].map(|r| inset(r, 1, 0));
    let version = concat!("Setup   ·   BRN ", env!("CARGO_PKG_VERSION"));
    let revision = env!("BRN_BUILD_REVISION");
    let name =
        if revision != "unknown" && title.width as usize >= 26 + version.len() + revision.len() {
            format!("{version} · {revision}")
        } else if title.width >= 52 {
            version.to_owned()
        } else {
            "Setup".to_owned()
        };
    frame.render_widget(Line::from(name.fg(SKY).bold()), title);
    let [_, copies] = Layout::horizontal([Min(5), Length(23)]).areas(row(title, 0));
    controls::hints(
        frame,
        &mut app.targets,
        copies,
        SKY,
        [
            ("F6", "Back up", Target::Key(F(6))),
            ("F7", "Recover", Target::Key(F(7))),
        ],
    );
    for (i, key) in ["codex", "kiro"].into_iter().enumerate() {
        let line = row(clients, i as u16);
        let selected = key == app.agent.name;
        let found = app.tools["agents"][key].is_string();
        let marker = if selected { "›" } else { " " };
        let state = if found { "Installed" } else { "Not found" };
        let mut spans = vec![
            format!("{marker} {key:<8}")
                .fg(if selected { MINT } else { INK })
                .bold(),
            state.fg(if found { MINT } else { GOLD }),
        ];
        if !selected {
            spans.push("   Switch".fg(SKY));
            app.targets.push((line, Target::Key(Tab)));
        }
        frame.render_widget(Line::from(spans), line);
    }
    let pdf = &app.tools["pdf"];
    let capability = |name: &str| {
        if pdf[name].is_string() {
            "ready"
        } else {
            "missing"
        }
    };
    let mut help = Text::from(Line::from(
        format!(
            "PDF text {}  ·  Pages {}",
            capability("pdftotext"),
            capability("pdftoppm")
        )
        .fg(MUTED),
    ));
    let client = app.agent.name;
    if !app.notice.is_empty() {
        help.push_line(label(&app.notice).fg(GOLD).bold());
    } else if app.input.text.is_empty() {
        help.push_line("Save to use the defaults".fg(GOLD));
    } else if !app.tools["agents"][client].is_string() {
        help.push_line(
            format!(
                "Install {} and reopen BRN.",
                if client == "kiro" {
                    "kiro-cli"
                } else {
                    "codex"
                }
            )
            .fg(GOLD),
        );
    } else {
        help.push_line("Sign in through the official client.".fg(INK));
    }
    if tall {
        help.push_line("");
        help.push_line(
            "These checks stay on your Mac. Your next question tests account access.".fg(MUTED),
        );
        if pdf["ready"] != true {
            help.push_line("Install Poppler for PDF text and page images.".fg(MUTED));
        }
        help.push_line("");
        help.push_line(
            "Type the model ID followed by a space and the effort, or choose an effort below."
                .fg(INK),
        );
        help.push_line("Save remembers these settings in this library. Back cancels.".fg(MUTED));
    }
    frame.render_widget(Paragraph::new(help).wrap(Wrap { trim: false }), info);
    controls::hints(
        frame,
        &mut app.targets,
        actions,
        SKY,
        [
            ("F4", "Effort", Target::Key(F(4))),
            ("F5", "Reset", Target::Key(F(5))),
            ("^U", "Clear", Target::Control('u')),
        ],
    );
    controls::editor(
        frame,
        app,
        field,
        format!("{client}  ·  model ID and effort"),
        SKY,
    );
    controls::hints(
        frame,
        &mut app.targets,
        footer,
        MINT,
        [
            ("Enter", "Save", Target::Key(Enter)),
            ("Tab", "Switch", Target::Key(Tab)),
            ("Esc", "Back", Target::Key(Esc)),
        ],
    );
}

fn transfer(frame: &mut Frame, app: &mut App, area: Rect) {
    use super::super::copies::{Step, Task};
    let Some(t) = &app.transfer else { return };
    let field_height = if !t.editable() {
        0
    } else if area.height >= 17 {
        3
    } else {
        2
    };
    let [title, body, field, footer] =
        Layout::vertical([Length(1), Min(2), Length(field_height), Length(1)]).areas(area);
    let [title, body, footer] = [title, body, footer].map(|r| inset(r, 1, 0));
    let recovering = matches!(t.task, Task::Recover(_));
    let (heading, action, field_name) = match t.task {
        Task::Backup => (
            "Back up this library",
            "Back up",
            "New folder  ·  blank uses suggestion",
        ),
        Task::From => ("Recover   1 of 2", "Next", "Backup folder or brn2.sqlite3"),
        Task::Recover(_) => (
            "Recover   2 of 2",
            "Recover",
            "New folder  ·  blank uses suggestion",
        ),
    };
    frame.render_widget(Line::from(heading.fg(SKY).bold()), title);
    let mut text = Text::default();
    if !app.notice.is_empty() {
        text.push_line(label(&app.notice).fg(GOLD).bold());
    }
    let go = match &t.step {
        Step::Choose => {
            if let Task::From = t.task {
                text.push_line("Drag a backup here or paste its path.".fg(INK));
                text.push_line(
                    "BRN will recover into a separate folder. Your current library stays open."
                        .fg(MUTED),
                );
            } else {
                if app.input.text.trim().is_empty() {
                    text.push_line("Suggested folder".fg(MUTED));
                    text.push_line(t.suggested.clone().fg(MINT).bold());
                }
                text.push_line(
                    "Choose another folder by dragging it here. Existing libraries stay intact."
                        .fg(INK),
                );
                if let Task::Recover(source) = &t.task {
                    text.push_line(
                        format!(
                            "From {}",
                            key_label(&source.to_string_lossy(), body.width, 5)
                        )
                        .fg(MUTED),
                    );
                } else {
                    text.push_line(
                        "Includes history, chats and imported files. Excludes pending Inbox files."
                            .fg(MUTED),
                    );
                }
            }
            action
        }
        Step::Copying(_) => {
            text.push_line("Copying and checking the library…".fg(MINT));
            ""
        }
        Step::Verified(folder) => {
            text.push_line("✓ Verified".fg(MINT).bold());
            text.push_line(label(&folder.to_string_lossy()).fg(INK));
            if recovering {
                text.push_line(
                    "Open the recovered library here. Ctrl+C returns to the original.".fg(MUTED),
                );
                "Open copy"
            } else {
                text.push_line("Keep a copy on a separate drive.".fg(MUTED));
                "Done"
            }
        }
    };
    frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: false }), body);
    if t.editable() {
        controls::editor(frame, app, field, field_name.to_owned(), SKY);
    }
    if !go.is_empty() {
        let mut actions = vec![
            ("Enter", go, Target::Key(Enter)),
            ("Esc", "Back", Target::Key(Esc)),
        ];
        if field_height > 0 {
            actions.push(("^U", "Clear", Target::Control('u')));
        } else {
            actions.push(("y", "Copy path", Target::Key(Char('y'))));
        }
        controls::hints(frame, &mut app.targets, footer, MINT, actions);
    }
}
