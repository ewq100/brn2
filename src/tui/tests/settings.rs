use super::*;

#[test]
fn prompt_loads_names_only_and_library_reads_the_current_top_note() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "brief", 0, "Trip to the island", &[]);
    save(&mut db, "Ferry", 0, "Pier 7", &[]);
    let mut app = App::open(dir.path()).unwrap();
    assert!(app.note.is_none() && app.brief.is_none());
    assert!(draw(&mut app, 89, 24).contains("Ferry"));
    app.paste("When does it leave?");
    save(&mut db, "Schedule", 0, "Board by 14:30", &[]);
    press(&mut app, &[Esc]);
    assert_eq!(app.key(), Some("Schedule"));
    assert_eq!(app.note.as_ref().unwrap().text, "Board by 14:30");
    assert_eq!(app.brief.as_deref(), Some("Trip to the island"));
    assert_eq!(app.chat.draft.text, "When does it leave?");
}

#[test]
fn setup_copies_a_checked_snapshot_and_recovers_it_without_replacing_the_library() {
    let dir = tempfile::tempdir().unwrap();
    let backup = dir.path().join("Back up");
    let recovered = dir.path().join("Recovered");
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Order", 0, "22:40", &[]);
    app.paste("When should I leave?");
    press(&mut app, &[F(1)]);
    app.paste(" draft");
    let settings = app.input.text.clone();
    let wait = |app: &mut App| {
        let start = Instant::now();
        while !draw(app, 42, 10).contains("Verified") {
            assert!(
                start.elapsed() < Duration::from_secs(3),
                "{}",
                draw(app, 42, 10)
            );
            std::thread::sleep(Duration::from_millis(5));
            app.finish();
        }
    };
    assert!(draw(&mut app, 42, 10).contains("F6 Back up"));
    click_text(&mut app, "F6 Back up");
    app.paste(&format!("'{}'", backup.display()));
    click_text(&mut app, "Enter Back up");
    assert!(!app.can_quit());
    wait(&mut app);
    save(&mut app.db, "Order", 1, "22:25", &[]);
    press(&mut app, &[Esc]);
    assert_eq!(app.input.text, settings);
    click_text(&mut app, "F7 Recover");
    app.paste(&backup.join("brn2.sqlite3").to_string_lossy());
    click_text(&mut app, "Enter Next");
    app.paste(&dir.path().to_string_lossy());
    press(&mut app, &[Enter]);
    let start = Instant::now();
    while !app.notice.contains("already contains") {
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "{}",
            draw(&mut app, 42, 10)
        );
        std::thread::sleep(Duration::from_millis(5));
        app.finish();
    }
    assert_eq!(app.input.text, dir.path().to_string_lossy());
    app.paste("/Recovered");
    click_text(&mut app, "Enter Recover");
    wait(&mut app);
    assert!(draw(&mut app, 42, 10).contains("Open copy"));
    assert!(recovered.join("Inbox").is_dir());
    assert_eq!(
        Notes::open(&recovered)
            .unwrap()
            .read("Order", None)
            .unwrap()
            .text,
        "22:40"
    );
    assert_eq!(app.db.read("Order", None).unwrap().text, "22:25");
    press(&mut app, &[Esc, Esc]);
    assert!(app.prompt.is_none());
    assert_eq!(app.chat.draft.text, "When should I leave?");
}

#[test]
fn setup_from_a_question_keeps_the_draft_and_changes_effort_only_on_save() {
    let (dir, mut app) = fresh();
    app.paste("When does it leave?");
    press(&mut app, &[F(1)]);
    let compact = draw(&mut app, 42, 10);
    for wanted in ["Setup", "codex", "kiro", "Effort", "Reset", "Save", "Back"] {
        assert!(compact.contains(wanted), "{wanted}\n{compact}");
    }
    click_text(&mut app, "Effort");
    click_text(&mut app, "medium");
    assert_eq!(app.input.text, "gpt-6.3-astra medium");
    assert!(app.db.agent_settings("codex").unwrap().is_none());
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "When does it leave?");
    assert_eq!(app.agent.effort, "persistent");
    click_text(&mut app, "Actions");
    app.paste("setup");
    press(&mut app, &[Enter, Tab, F(4)]);
    app.paste("high");
    press(&mut app, &[Enter, Enter]);
    assert_eq!(app.agent.name, "kiro");
    assert_eq!(app.agent.effort, "high");
    assert!(app.prompt.is_none() && app.pending.is_none());
    assert_eq!(app.chat.draft.text, "When does it leave?");
    let other = Notes::open(dir.path()).unwrap();
    assert_eq!(Agent::load(&other, "kiro").unwrap().effort, "high");
    press(&mut app, &[F(1)]);
    click_text(&mut app, "Reset");
    assert_eq!(Agent::load(&other, "kiro").unwrap().effort, "high");
    click_text(&mut app, "Enter Save");
    assert!(other.agent_settings("kiro").unwrap().is_none());
    assert_eq!(app.chat.draft.text, "When does it leave?");
}

#[test]
fn change_settings_and_resume_the_same_prompt_without_sending() {
    let (dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, "Friday", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("When?");
    press(&mut app, &[Esc, Char(':')]);
    app.paste("model");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("gpt-6.3-astra persistent"));
    press(&mut app, &[Tab]);
    assert_eq!(app.input.text, "claude-opus-5.5 medium");
    app.input.erase(Char('u'));
    app.paste("claude-sonnet-5.5 bad");
    assert_eq!(app.handle(KeyEvent::from(Enter), 80).unwrap_err().0, 2);
    press(&mut app, &[Tab]);
    assert_eq!(app.input.text, "claude-sonnet-5.5 bad");
    app.input.erase(Char('w'));
    app.paste("high");
    press(&mut app, &[Enter, Char('a')]);
    assert_eq!(app.input.text, "When?");
    assert!(draw(&mut app, 80, 20).contains("claude-sonnet-5.5  ·  high effort"));
    press(&mut app, &[Esc, Char('A'), Tab, Esc]);
    assert_eq!(app.agent.name, "kiro");
    assert!(app.pending.is_none());
    drop(app);
    let mut app = library(dir.path());
    press(&mut app, &[Char('A'), Tab]);
    assert_eq!(app.input.text, "claude-sonnet-5.5 high");
    app.input.erase(Char('u'));
    press(&mut app, &[Enter, Char('A')]);
    assert_eq!(app.input.text, "claude-opus-5.5 medium");
    assert!(app.pending.is_none());
}
