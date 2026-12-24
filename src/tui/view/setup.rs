//! Local checks only. The client confirms account access on the next send.
use super::*;

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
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
    frame.render_widget(
        Line::from(
            format!("Setup   ·   BRN {}", env!("CARGO_PKG_VERSION"))
                .fg(SKY)
                .bold(),
        ),
        title,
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
