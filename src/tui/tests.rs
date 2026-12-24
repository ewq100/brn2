use super::*;
use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyCode};

fn draw(app: &mut App, width: u16, height: u16) -> String {
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    let frame = term.draw(|frame| view::draw(frame, app)).unwrap();
    frame
        .buffer
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

fn press(app: &mut App, keys: &[KeyCode]) {
    for &code in keys {
        assert!(app.handle(KeyEvent::from(code), 80).unwrap().is_none());
    }
}

fn finish_turn(app: &mut App) {
    while app.pending.is_some() {
        std::thread::yield_now();
        app.finish();
    }
}

fn save(db: &mut Notes, key: &str, base: i64, text: &str, inputs: &[(&str, i64)]) {
    db.edit(
        key,
        base,
        Edit::Save {
            body: text.into(),
            file: None,
        },
        inputs,
    )
    .unwrap();
}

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

fn library(dir: &Path) -> App<'_> {
    let mut app = App::open(dir).unwrap();
    press(&mut app, &[Esc]);
    app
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
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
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
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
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

#[test]
#[cfg(target_os = "macos")]
fn update_moves_to_the_outdated_source_first_and_stops_before_a_paid_turn() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "Gate A", &[]);
    for (name, source) in [("Guide", "Port"), ("Plan", "Guide")] {
        app.db
            .save_article(
                name,
                0,
                format!("# Trip\nGate A [[{source}@1]]"),
                &[(source, 1)],
                vec![],
                &serde_json::json!({}),
            )
            .unwrap();
    }
    save(&mut app.db, "Port", 1, "Gate B", &[]);
    app.reload(Some("Plan")).unwrap();
    press(&mut app, &[Char('U')]);
    assert_eq!(app.key(), Some("Guide"));
    assert!(app.page == Page::Sources && app.pending.is_none());
    assert!(app.notice.contains("Plan") && app.notice.contains("Guide"));
    press(&mut app, &[Char('U')]);
    assert!(draw(&mut app, 100, 25).contains("Port@2"));
}

#[test]
#[cfg(target_os = "macos")]
fn local_review_explains_a_conflict_and_never_credits_an_unseen_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(
        &mut app.db,
        "Order",
        0,
        "Delivery confirmed for 15 November.",
        &[],
    );
    let old = "# Delivery\nDelivery confirmed for 15 November [[Order@1]].";
    for (name, pages) in [("Text", vec![]), ("Visual", vec![("Order".to_owned(), 1)])] {
        app.db
            .save_article(
                name,
                0,
                old.into(),
                &[("Order", 1)],
                pages,
                &serde_json::json!({}),
            )
            .unwrap();
    }
    save(
        &mut app.db,
        "Order",
        1,
        "Delivery confirmed for 22 November.",
        &[],
    );
    app.reload(Some("Visual")).unwrap();
    press(&mut app, &[Char('U')]);
    assert!(!draw(&mut app, 90, 22).contains("Keep wording"));
    assert!(app.handle(KeyEvent::from(Char('w')), 90).is_err());
    press(&mut app, &[Esc]);
    app.reload(Some("Text")).unwrap();
    press(&mut app, &[Char('U'), End]);
    let err = app.handle(KeyEvent::from(Char('w')), 90).unwrap_err();
    assert_eq!(err.0, 5);
    app.notice = err.2;
    let small = draw(&mut app, 42, 10);
    assert!(
        small.contains("Check 15 November") && small.contains("Order@2"),
        "{small}"
    );
    assert!(app.confirmation.is_none() && app.pending.is_none());
    assert_eq!(app.db.latest("Text").unwrap(), 1);
}

#[test]
#[cfg(target_os = "macos")]
fn keep_wording_previews_each_change_and_saves_an_owner_review_offline() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let mut other = Notes::open(dir.path()).unwrap();
    save(&mut other, "Port", 0, "22:40\nDesk A", &[]);
    save(&mut other, "Gate", 0, "Gate X", &[]);
    let old = "# Trip\nLeave 22:40 [[Port@1]] via Gate X [[Gate@1]].\nFerry [[Port@1]]";
    let provenance =
        serde_json::json!({"agent":"codex","app_version":"0.6.0","written_revision":1});
    other
        .save_article(
            "Plan",
            0,
            old.into(),
            &[("Port", 1), ("Gate", 1)],
            vec![],
            &provenance,
        )
        .unwrap();
    save(&mut other, "Port", 1, "22:40\nDesk B", &[]);
    app.paste("When should I leave?");
    press(&mut app, &[Esc]);
    app.reload(Some("Plan")).unwrap();
    app.marked.insert("Gate".into(), 1);
    press(&mut app, &[Char('U')]);
    let small = draw(&mut app, 42, 10);
    assert!(small.contains("Keep wording"), "{small}");
    click_text(&mut app, "Keep wording");
    let screen = draw(&mut app, 108, 36);
    for wanted in [
        "Desk A",
        "Desk B",
        "[[Port@1]]",
        "[[Port@2]]",
        "Apply",
        "Local",
    ] {
        assert!(screen.contains(wanted), "{wanted}\n{screen}");
    }
    press(&mut app, &[Enter, Esc]);
    assert!(app.pending.is_none());
    assert_eq!(other.latest("Plan").unwrap(), 1);
    press(&mut app, &[Char('w')]);
    assert!(draw(&mut app, 42, 10).contains("Apply"));
    click_text(&mut app, "Apply");
    let article = other.read("Plan", None).unwrap();
    assert_eq!(article.revision, 2);
    assert!(article.is_article && article.inputs.iter().all(|i| !i.stale));
    assert_eq!(article.text, old.replace("Port@1", "Port@2"));
    let details = article.provenance.unwrap();
    assert_eq!(details["origin"], "owner_review");
    assert_eq!(details["app_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(details["previous_revision"], 1);
    assert!(details.get("agent").is_none());
    assert_eq!(
        other.read("Plan", Some(1)).unwrap().provenance,
        Some(provenance)
    );
    assert!(other.attention().unwrap().is_empty());
    press(&mut app, &[Char('d')]);
    assert!(draw(&mut app, 90, 22).contains("Reviewed by you"));
    press(&mut app, &[Esc, Char('u')]);
    assert_eq!(other.read("Plan", None).unwrap().text, old);
    assert!(app.changed());
    press(&mut app, &[Char('U'), Char('w')]);
    save(&mut other, "Gate", 1, "Gate Y", &[]);
    let error = app.handle(KeyEvent::from(Char('S')), 90).unwrap_err();
    assert_eq!(error.0, 3);
    assert_eq!(other.latest("Plan").unwrap(), 3);
    assert!(app.pending.is_none());
    assert_eq!(app.scope(), ["Gate"]);
    assert_eq!(app.chat.draft.text, "When should I leave?");
}

#[test]
#[cfg(target_os = "macos")]
fn update_can_change_its_evidence_without_changing_marks_or_sending_surprise_revisions() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    for (name, body) in [("Memo", "23:10"), ("Signed", "22:40"), ("Private", "Other")] {
        save(&mut app.db, name, 0, body, &[]);
    }
    app.db
        .save_article(
            "Plan",
            0,
            "# Trip\nFerry 23:10 [[Memo@1]]".into(),
            &[("Memo", 1)],
            vec![],
            &serde_json::json!({}),
        )
        .unwrap();
    app.reload(Some("Plan")).unwrap();
    app.marked.insert("Private".into(), 1);
    press(&mut app, &[Char('U')]);
    let small = draw(&mut app, 42, 10);
    assert!(small.contains("Choose sources"), "{small}");
    click_text(&mut app, "Choose sources");
    let screen = draw(&mut app, 90, 22);
    assert!(
        !screen.contains("○ Plan") && screen.contains("✓ Memo"),
        "{screen}"
    );
    click_text(&mut app, "✓ Memo");
    assert!(!draw(&mut app, 42, 10).contains("F5"));
    app.paste("Signed");
    press(&mut app, &[Enter, F(5)]);
    let screen = draw(&mut app, 42, 10);
    for hint in ["+ Signed@1", "− Memo@1", "Preview"] {
        assert!(screen.contains(hint), "{screen}");
    }
    assert!(!screen.contains("Private") && !screen.contains("Keep wording"));
    press(&mut app, &[Char('o'), Enter, Esc]);
    assert!(draw(&mut app, 90, 22).contains("+ Signed@1"));
    save(&mut app.db, "Signed", 1, "22:25", &[]);
    let err = app.handle(KeyEvent::from(Enter), 80).unwrap_err();
    assert_eq!(err.0, 3);
    assert!(err.2.contains("Signed") && app.pending.is_none());
    press(&mut app, &[Esc, Char('U')]);
    let screen = draw(&mut app, 90, 22);
    assert!(screen.contains("Memo@1") && !screen.contains("Signed"));
    assert_eq!(app.scope(), ["Private"]);
    assert_eq!(app.db.latest("Plan").unwrap(), 1);
}

#[test]
#[cfg(target_os = "macos")]
fn refresh_lists_only_current_direct_sources_and_rechecks_before_sending() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "22:40", &[]);
    save(&mut app.db, "Private", 0, "Other", &[]);
    app.db
        .save_article(
            "Plan",
            0,
            "# Trip\nFerry 22:40 [[Port@1]]".into(),
            &[("Port", 1)],
            vec![],
            &serde_json::json!({}),
        )
        .unwrap();
    save(&mut app.db, "Port", 1, "22:45", &[]);
    app.reload(Some("Plan")).unwrap();
    app.marked.insert("Private".into(), 1);
    click_text(&mut app, "Update article");
    press(&mut app, &[Tab]);
    let screen = draw(&mut app, 96, 22);
    for wanted in [
        "Update article",
        "Plan",
        "Port@2",
        "was v1",
        "kiro",
        "Preview",
    ] {
        assert!(screen.contains(wanted), "{wanted}\n{screen}");
    }
    assert!(!screen.contains("Private"));
    app.paste("stray paste");
    assert!(app.input.text.is_empty());
    assert!(draw(&mut app, 42, 10).contains("Preview"));
    save(&mut app.db, "Port", 2, "22:55", &[]);
    let err = app.handle(KeyEvent::from(Enter), 80).unwrap_err();
    assert_eq!(err.0, 3);
    assert!(err.2.contains("Port") && app.pending.is_none());
    press(&mut app, &[Esc, Char('R'), Char('s'), Char('U')]);
    assert!(draw(&mut app, 90, 22).contains("Port@3"));
    save(&mut app.db, "Plan", 1, "New owner note", &[]);
    assert_eq!(app.handle(KeyEvent::from(Enter), 80).unwrap_err().0, 3);
    assert!(app.pending.is_none());
    press(&mut app, &[Esc, Char('R'), Char('h'), Char('U')]);
    assert!(app.prompt.is_none());
    assert_eq!(app.scope(), ["Private"]);
}

#[test]
#[cfg(target_os = "macos")]
fn an_article_preview_can_be_discarded_and_cannot_overwrite_a_late_edit() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let mut other = Notes::open(dir.path()).unwrap();
    save(&mut app.db, "Port", 0, "Gate A", &[]);
    app.db
        .save_article(
            "Plan",
            0,
            "# Trip\nGate A [[Port@1]]".into(),
            &[("Port", 1)],
            vec![],
            &serde_json::json!({}),
        )
        .unwrap();
    for (i, action) in ["discard", "source", "article"].into_iter().enumerate() {
        let revision = i.max(1) as i64;
        app.reload(Some("Plan")).unwrap();
        app.article = Some(
            crate::knowledge::Article::prepare(
                &mut app.db,
                "Plan",
                &["Port".into()],
                "Refresh",
                None,
            )
            .unwrap()
            .0,
        );
        app.begin_response(std::thread::spawn(move || {
            Ok(serde_json::json!({
                "answer":format!("# Trip\nConfirmed gate [[Port@{revision}]]"),
                "opened":[{"key":"Port","revision":revision}],
                "provenance":{}
            }))
        }));
        finish_turn(&mut app);
        assert!(app.reviewing_article());
        assert!(draw(&mut app, 98, 25).contains("Review update"));
        press(&mut app, &[Char('m')]);
        assert!(draw(&mut app, 78, 20).contains("# Trip"));
        press(&mut app, &[Char('m')]);
        assert!(draw(&mut app, 98, 25).contains("Proposed article"));
        match action {
            "discard" => {
                press(&mut app, &[Esc, Char('U')]);
                assert!(app.page == Page::Answer);
                click_text(&mut app, "Discard");
                assert!(!app.reviewing_article());
                press(&mut app, &[Char('g')]);
                let result = draw(&mut app, 98, 25);
                assert!(result.contains("Discarded") && !result.contains("Review update"));
                assert_eq!(other.read("Plan", None).unwrap().revision, 1);
                continue;
            }
            "source" => save(&mut other, "Port", 1, "Gate B", &[]),
            _ => save(&mut other, "Plan", 1, "Owner decision", &[]),
        }
        press(&mut app, &[Char('S')]);
        let display = draw(&mut app, 98, 25);
        assert!(
            display.contains("No changes saved")
                && !display.contains("Review update")
                && !app.reviewing_article(),
            "{display}"
        );
        let plan = other.read("Plan", None).unwrap();
        assert_eq!(
            plan.text,
            if action == "source" {
                "# Trip\nGate A [[Port@1]]"
            } else {
                "Owner decision"
            }
        );
    }
}

#[test]
#[cfg(target_os = "macos")]
fn an_article_update_previews_the_correction_before_applying_and_keeps_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Report", 0, "Gate A", &[]);
    app.db
        .save_article(
            "Brief",
            0,
            "# Trip\nGate A [[Report@1]]".into(),
            &[("Report", 1)],
            vec![],
            &serde_json::json!({"model":"first"}),
        )
        .unwrap();
    save(&mut app.db, "Report", 1, "Gate B", &[]);
    app.reload(Some("Report")).unwrap();
    press(&mut app, &[Char('w')]);
    app.paste("Brief");
    press(&mut app, &[Enter]);
    app.paste("Check the gate.");
    app.article = Some(
        crate::knowledge::Article::prepare(
            &mut app.db,
            "Brief",
            &["Report".into()],
            "Check the gate.",
            None,
        )
        .unwrap()
        .0,
    );
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer":"# Trip\nGate B [[Report@2]]",
            "opened":[{"key":"Report","revision":2}],
            "provenance":{"model":"second"}
        }))
    }));
    finish_turn(&mut app);
    let mut other = Notes::open(dir.path()).unwrap();
    assert_eq!(other.read("Brief", None).unwrap().revision, 1);
    let screen = draw(&mut app, 108, 24);
    for wanted in ["Review update", "Gate A", "Gate B", "Apply", "Discard"] {
        assert!(screen.contains(wanted), "{wanted}\n{screen}");
    }
    press(&mut app, &[Char('l'), Enter]);
    assert_eq!(app.reader_revision(), Some(("Report".into(), 2)));
    press(&mut app, &[Esc]);
    assert!(draw(&mut app, 42, 10).contains("Apply"));
    click_text(&mut app, "Apply");
    let current = other.read("Brief", None).unwrap();
    assert_eq!(current.revision, 2);
    assert_eq!(current.provenance.unwrap()["model"], "second");
    assert_eq!(current.inputs[0].used, 2);
    assert!(other.attention().unwrap().is_empty());
    assert_eq!(
        other.read("Brief", Some(1)).unwrap().provenance.unwrap()["model"],
        "first"
    );
    press(&mut app, &[Char('u')]);
    let restored = other.read("Brief", None).unwrap();
    assert_eq!(restored.revision, 3);
    assert!(restored.text.contains("Gate A") && restored.inputs[0].stale);
}

#[test]
#[cfg(target_os = "macos")]
fn fact_check_preview_and_writing_details_use_only_the_visible_revision() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Report", 0, "Original", &[]);
    let details = serde_json::json!({
        "app_version":"0.2.0-example", "agent":"codex","model":"test-writer","effort":"high",
        "route":"chatgpt","written_revision":1,"instructions_version":"0123456789ab",
        "instructions":{"client":{"base":"Evidence only"},"tools":[{"name":"read","description":"Read selected notes"}]},
        "skill":{"name":"article","text":"First writing instruction", "version":"fedcba987654"}
    });
    app.db
        .save_article(
            "Brief",
            0,
            "# Summary\nSee [[Report@1]]".into(),
            &[("Report", 1)],
            vec![("Report".into(), 5)],
            &details,
        )
        .unwrap();
    save(&mut app.db, "Report", 1, "Replacement", &[]);
    save(&mut app.db, "Brief", 1, "Owner update", &[]);
    save(&mut app.db, "Private", 0, "Unrelated", &[]);
    app.marked.insert("Private".into(), 1);
    app.reload(Some("Brief")).unwrap();
    press(&mut app, &[Char('F')]);
    assert!(app.prompt.is_none());
    press(&mut app, &[Char('h'), Char('d')]);
    let details = draw(&mut app, 106, 28);
    for text in [
        "Writing details  /  Brief  ·  v1",
        "test-writer",
        "0.2.0-example",
        "First writing instruction",
        "Evidence only",
        "Read selected notes",
    ] {
        assert!(details.contains(text), "{text} missing: {details}");
    }
    press(&mut app, &[End, Esc, Char(':')]);
    app.paste("Check facts");
    press(&mut app, &[Enter, Tab]);
    let preview = draw(&mut app, 105, 26);
    for text in [
        "Check facts  /  Brief  ·  v1",
        "kiro",
        "claude-opus-5.5",
        "Report@1",
        "PDF pages [5]",
        "now v2",
    ] {
        assert!(preview.contains(text), "{text} missing: {preview}");
    }
    assert!(!preview.contains("Private"));
    app.paste("unrelated");
    assert!(app.input.text.is_empty());
    let small = draw(&mut app, 42, 10);
    assert!(
        small.contains("Check with kiro") && small.contains("Tab"),
        "{small}"
    );
    press(&mut app, &[End, Esc]);
    assert!(app.page == Page::History && app.scroll == 0);
    assert_eq!(app.scope(), ["Private"]);
    assert!(app.pending.is_none());
}

#[test]
#[cfg(target_os = "macos")]
fn an_expanded_review_previews_source_versions_and_collects_shared_page_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Log", 0, "Room A", &[]);
    for (name, page) in [("Guide", 4), ("Memo", 7)] {
        app.db
            .save_article(
                name,
                0,
                "See [[Log@1]]".into(),
                &[("Log", 1)],
                vec![("Log".into(), 1), ("Log".into(), page)],
                &serde_json::json!({}),
            )
            .unwrap();
    }
    app.db
        .save_article(
            "Plan",
            0,
            "Room B".into(),
            &[("Guide", 1), ("Memo", 1)],
            vec![],
            &serde_json::json!({}),
        )
        .unwrap();
    save(&mut app.db, "Log", 1, "Room C", &[]);
    app.reload(Some("Plan")).unwrap();
    press(&mut app, &[Char('F')]);
    let small = draw(&mut app, 42, 10);
    assert!(small.contains("Include originals"), "{small}");
    assert!(!draw(&mut app, 88, 23).contains("Log@"));
    click_text(&mut app, "Include originals");
    let preview = draw(&mut app, 88, 23);
    for text in [
        "Guide@1",
        "Memo@1",
        "Log@1",
        "PDF pages [1, 4, 7]",
        "now v2",
        "Direct only",
    ] {
        assert!(preview.contains(text), "{text} missing: {preview}");
    }
    assert_eq!(preview.matches("Log@1").count(), 1);
    assert!(app.pending.is_none());
    click_text(&mut app, "Direct only");
    assert!(!draw(&mut app, 88, 23).contains("Log@"));
    press(&mut app, &[Char('t'), Esc, Char('F')]);
    assert!(!draw(&mut app, 88, 23).contains("Log@"));
}

#[test]
fn sources_compare_the_corrected_original_behind_two_summaries_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "Friday 23:10", &[]);
    save(&mut app.db, "Guide", 0, "Late sailing", &[("Port", 1)]);
    save(&mut app.db, "Plan", 0, "Late screening", &[("Port", 1)]);
    save(
        &mut app.db,
        "Reply",
        0,
        "That works",
        &[("Guide", 1), ("Plan", 1)],
    );
    save(&mut app.db, "Port", 1, "Friday 22:40", &[]);
    app.reload(Some("Reply")).unwrap();
    press(&mut app, &[Char('s')]);
    let screen = draw(&mut app, 108, 28);
    assert_eq!(screen.matches("Friday 22:40").count(), 1, "{screen}");
    assert_eq!(screen.matches("Friday 23:10").count(), 1);
    assert!(screen.contains("Guide") && screen.contains("Plan"));
    click_text(&mut app, "Browse evidence");
    let picker = draw(&mut app, 90, 22);
    assert!(
        picker.contains("Recorded") && picker.contains("Latest"),
        "{picker}"
    );
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 4);
    save(&mut app.db, "Port", 2, "Friday 21:00", &[]);
    press(&mut app, &[Enter]);
    assert_eq!(app.reader_revision(), Some(("Port".into(), 2)));
    press(&mut app, &[Esc, Char('l'), Down, Enter]);
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    press(&mut app, &[Esc]);
    assert!(app.page == Page::Sources);
    press(&mut app, &[Char('f')]);
    let full = draw(&mut app, 108, 28);
    assert!(
        full.contains("Friday 22:40") && full.contains("Late screening"),
        "{full}"
    );
}

#[test]
fn browse_review_search_and_choose_agent_without_sending() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    assert!(draw(&mut app, 90, 24).contains("Welcome"));
    save(&mut app.db, "Delivery", 0, "22 November", &[]);
    save(&mut app.db, "Reply", 0, "Thanks", &[("Delivery", 1)]);
    save(&mut app.db, "Private", 0, "unrelated", &[]);
    save(&mut app.db, "Delivery", 1, "30 November", &[]);
    press(&mut app, &[Char('R')]);
    let screen = draw(&mut app, 90, 24);
    assert!(screen.contains("ATTENTION  1") && screen.contains("Delivery changed"));
    press(&mut app, &[Char('s')]);
    let sources = draw(&mut app, 90, 24);
    assert!(sources.contains("22 November") && sources.contains("30 November"));
    press(&mut app, &[Esc, Char(' '), Down, Char(' '), Char('a'), Tab]);
    let scope = draw(&mut app, 62, 18);
    assert!(scope.contains("Ask kiro") && scope.contains("Delivery") && scope.contains("Reply"));
    assert!(!scope.contains("Private"));
    press(
        &mut app,
        &[Esc, Esc, Char('/'), Char('3'), Char('0'), Enter],
    );
    assert_eq!(app.keys, ["Delivery"]);
    assert_eq!(app.scope(), ["Delivery"]);
    assert!(app.pending.is_none());
}

#[test]
fn scroll_wrapped_text_resize_and_signal_stop() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(
        &mut app.db,
        "Long",
        0,
        &format!("{}\nLast line", "Content ".repeat(600)),
        &[],
    );
    press(&mut app, &[Char('R'), Enter, End]);
    assert!(draw(&mut app, 50, 12).contains("Last line"));
    assert!(draw(&mut app, 30, 6).contains("Enlarge"));
    press(&mut app, &[Home]);
    assert!(draw(&mut app, 80, 24).contains("Content"));
    app.pending = Some(std::thread::spawn(|| {
        Ok(serde_json::json!({"answer":"Late answer"}))
    }));
    press(&mut app, &[Char('x')]);
    assert!(app.progress.cancel.load(Ordering::Relaxed));
    finish_turn(&mut app);
    assert_eq!(app.answer, "Stopped.");
}

#[test]
#[cfg(target_os = "macos")]
fn a_stopped_article_never_saves_a_late_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Delivery", 0, "22 November", &[]);
    press(&mut app, &[Char('R'), Char('w'), Char('A'), Enter]);
    assert!(draw(&mut app, 90, 24).contains("Write with codex  /  A"));
    press(&mut app, &[Esc]);
    for stop in [true, false] {
        app.progress.cancel.store(stop, Ordering::Relaxed);
        app.article = Some(
            crate::knowledge::Article::prepare(
                &mut app.db,
                "A",
                &["Delivery".into()],
                "Summarize",
                None,
            )
            .unwrap()
            .0,
        );
        app.pending = Some(std::thread::spawn(|| {
            Ok(
                serde_json::json!({"answer":"# Report\n\n22 November [[Delivery@1]].","opened":[{"key":"Delivery","revision":1}],"provenance":{}}),
            )
        }));
        finish_turn(&mut app);
        assert_eq!(app.db.read("A", None).is_err(), stop);
    }
}

#[test]
fn end_and_search_reach_the_last_row_beyond_65535() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let text = format!("{}ZRX-401 from dock 73Q", "Item 000000\n".repeat(70_000));
    save(&mut app.db, "Big", 0, &text, &[]);
    save(&mut app.db, "Summary", 0, "See [[Big@1]]", &[]);
    app.reload(Some("Big")).unwrap();
    press(&mut app, &[Enter, End]);
    let end = draw(&mut app, 42, 10);
    press(&mut app, &[Char('l'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("See [[Big@1]]"));
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 42, 10), end);
    press(&mut app, &[Home, Esc, Char('/')]);
    app.paste("ZRX-401");
    press(&mut app, &[Enter]);
    let search = draw(&mut app, 98, 26);
    assert_eq!(app.find.hits, 1);
    assert!(search.contains("ZRX-401 from dock 73Q"), "{search}");
    assert!(
        end.contains("ZRX-401 from dock 73Q") && end.contains("100%"),
        "{end}"
    );
}

#[test]
fn a_phrase_at_the_boundary_of_two_large_reader_chunks_is_one_match() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let text = format!(
        "{}North Pier {}",
        "x".repeat(32_762),
        "abcdefghijkl ".repeat(66_000)
    );
    save(&mut app.db, "Big", 0, &text, &[]);
    press(&mut app, &[Char('/')]);
    app.paste("north pier");
    press(&mut app, &[Enter]);
    let screen = draw(&mut app, 42, 10);
    assert_eq!(app.find.hits, 1, "{screen}");
    assert!(
        screen.contains("North") && screen.contains("Pier"),
        "{screen}"
    );
}

#[test]
fn large_source_changes_wrap_again_after_resize_and_switch_to_full_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let report = |key| {
        (0..1600).map(|i|format!("{key}-{i} · Põhja harbour. New schedules and boarding requirements for passengers.\n")).collect::<String>()
    };
    save(&mut app.db, "Schedule", 0, &report("Old"), &[]);
    save(
        &mut app.db,
        "Guide",
        0,
        "Read the port notice",
        &[("Schedule", 1)],
    );
    save(&mut app.db, "Schedule", 1, &report("New"), &[]);
    app.reload(Some("Guide")).unwrap();
    press(&mut app, &[Char('s')]);
    assert!(draw(&mut app, 109, 23).contains("Old-0"));
    for (width, height) in [(42, 10), (80, 20), (121, 30), (42, 10)] {
        draw(&mut app, width, height);
        press(&mut app, &[End]);
        let last = draw(&mut app, width, height);
        assert!(last.contains("New-1599") && last.contains("100%"), "{last}");
        press(&mut app, &[Home]);
        assert!(draw(&mut app, width, height).contains("Old-0"));
    }
    press(&mut app, &[Char('f')]);
    let full = draw(&mut app, 100, 24);
    assert!(full.contains("Used   Schedule") && full.contains("Old-0"));
    press(&mut app, &[Char('f'), Esc, Char('C')]);
    assert!(app.comparison.is_none());
}

#[test]
fn search_reaches_the_end_of_one_very_long_wrapped_paragraph() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let text = format!("{}Dock 73Q", "abcdefghijkl ".repeat(66_000));
    save(&mut app.db, "Big", 0, &text, &[]);
    press(&mut app, &[Char('/')]);
    app.paste("Dock");
    press(&mut app, &[Enter]);
    let screen = draw(&mut app, 42, 10);
    assert!(app.scroll > usize::from(u16::MAX));
    assert!(screen.contains("Dock 73Q"), "{screen}");
}

#[test]
fn find_reveals_wrapped_matches_and_explains_escape() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let text = format!(
        "{}Gate 7 north\n{}GATE 7 west",
        "early\n".repeat(50),
        "other ".repeat(120)
    );
    save(&mut app.db, "Order", 0, &text, &[]);
    press(&mut app, &[Char('/')]);
    for c in "gate 7".chars() {
        press(&mut app, &[Char(c)]);
    }
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 80, 18).contains("Gate 7 north"));
    press(&mut app, &[Char(']'), Enter]);
    let screen = draw(&mut app, 58, 14);
    assert!(screen.contains("GATE 7 west") && screen.contains("Esc Back"));
    press(&mut app, &[Esc]);
    assert!(draw(&mut app, 80, 18).contains("Clear search"));
    press(&mut app, &[Char('[')]);
    assert!(draw(&mut app, 80, 18).contains("Gate 7 north"));
    press(&mut app, &[Esc]);
    assert!(app.query.is_none());
}

#[test]
fn comparison_leads_with_edits_and_keeps_full_evidence_available() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let before = format!("Introduction\n{}Gate 7\n", "unchanged\n".repeat(100));
    save(&mut app.db, "Report", 0, &before, &[]);
    save(&mut app.db, "Reply", 0, "Draft", &[("Report", 1)]);
    save(&mut app.db, "Report", 1, &before.replace("7", "8"), &[]);
    press(&mut app, &[Char('R'), Char('s')]);
    let diff = draw(&mut app, 80, 20);
    assert!(diff.contains("Line 102"));
    assert!(diff.contains("− Gate 7") && diff.contains("+ Gate 8"));
    press(&mut app, &[Char('f')]);
    assert!(draw(&mut app, 80, 20).contains("Introduction"));
}

fn control(app: &mut App, key: char) {
    app.handle(KeyEvent::new(Char(key), KeyModifiers::CONTROL), 80)
        .unwrap();
}

#[test]
fn unchanged_plain_wording_can_be_confirmed_and_cannot_hide_a_late_indirect_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Timetable", 0, "20:30", &[]);
    save(&mut app.db, "Guide", 0, "After eight.", &[("Timetable", 1)]);
    save(&mut app.db, "Reply", 0, "After eight.", &[("Guide", 1)]);
    save(&mut app.db, "Timetable", 1, "20:10", &[]);
    app.reload(Some("Reply")).unwrap();
    press(&mut app, &[Char('r'), Char('r')]);
    assert_eq!(app.key(), Some("Guide"));
    assert!(app.page == Page::Sources && app.prompt.is_none());
    press(&mut app, &[Char('r')]);
    control(&mut app, 's');
    let guide = app.db.read("Guide", None).unwrap();
    assert_eq!(guide.revision, 2);
    assert_eq!(guide.inputs[0].used, 2);
    app.reload(Some("Reply")).unwrap();
    press(&mut app, &[Char('r'), Char('r'), End]);
    app.paste(" Today only.");
    save(&mut app.db, "Timetable", 2, "19:15", &[]);
    control(&mut app, 's');
    assert!(app.notice.contains("changed") && app.prompt.is_some());
    assert_eq!(app.db.latest("Reply").unwrap(), 1);
}

#[test]
#[cfg(target_os = "macos")]
fn an_owner_correction_keeps_article_evidence_but_never_claims_an_unseen_page() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Rules", 0, "Seat 6", &[]);
    app.db
        .save_article(
            "Plan",
            0,
            "# Trip\nSeat 6 [[Rules@1]].".into(),
            &[("Rules", 1)],
            vec![("Rules".to_owned(), 3)],
            &serde_json::json!({"model":"Earlier writer"}),
        )
        .unwrap();
    app.reload(Some("Plan")).unwrap();
    press(&mut app, &[Char('e'), End]);
    app.paste(" to Riga");
    control(&mut app, 's');
    let mut reader = Notes::open(dir.path()).unwrap();
    let edited = reader.read("Plan", None).unwrap();
    assert!(edited.is_article && edited.provenance.is_none());
    assert!(edited.change.unwrap().writer.is_none());
    assert_eq!(edited.inputs[0].pages, [3]);
    assert_eq!(edited.inputs[0].used, 1);
    assert_eq!(
        reader.read("Plan", Some(1)).unwrap().provenance.unwrap()["model"],
        "Earlier writer"
    );
    save(&mut app.db, "Rules", 1, "Seat 4", &[]);
    app.reload(Some("Plan")).unwrap();
    press(&mut app, &[Char('e'), Char('r')]);
    assert!(app.prompt == Some(Prompt::Refresh));
    assert!(app.pending.is_none());
    assert_eq!(reader.latest("Plan").unwrap(), 2);
}

#[test]
fn owner_review_uses_the_correction_on_screen_and_never_credits_a_later_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "20:30", &[]);
    save(&mut app.db, "Plan", 0, "Board at 20:30.", &[("Port", 1)]);
    save(&mut app.db, "Port", 1, "20:10", &[]);
    app.reload(Some("Plan")).unwrap();
    press(&mut app, &[Char('e')]);
    assert!(app.page == Page::Sources && app.prompt.is_none());
    let changed = draw(&mut app, 90, 22);
    assert!(changed.contains("20:10") && changed.contains("20:30"));
    click_at_size(&mut app, "Revise", 42, 10);
    assert!(draw(&mut app, 42, 10).contains("reviewed sources"));
    control(&mut app, 'k');
    app.paste("Board at 20:10.");
    save(&mut app.db, "Port", 2, "20:05", &[]);
    control(&mut app, 's');
    assert!(app.notice.contains("changed"));
    assert_eq!(app.db.latest("Plan").unwrap(), 1);
    press(&mut app, &[Esc, Esc, Char('R'), Char('r')]);
    assert!(app.page == Page::Sources && app.prompt.is_none());
    press(&mut app, &[Char('r')]);
    control(&mut app, 'k');
    app.paste("Board at 20:05.");
    control(&mut app, 's');
    let mut db = Notes::open(dir.path()).unwrap();
    let plan = db.read("Plan", None).unwrap();
    assert_eq!(plan.text, "Board at 20:05.");
    assert_eq!(plan.inputs[0].used, 3);
    assert!(db.attention().unwrap().is_empty());
    press(&mut app, &[Char('u')]);
    assert_eq!(db.read("Plan", None).unwrap().inputs[0].used, 1);
}

#[test]
fn correct_a_preference_in_brn_and_keep_unsaved_words_if_another_writer_wins() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Riga", 0, "I prefer the train.", &[]);
    app.paste("What shall I book?");
    press(&mut app, &[Esc]);
    click_at_size(&mut app, "Edit", 42, 10);
    assert_eq!(app.input.text, "I prefer the train.");
    press(&mut app, &[End]);
    app.paste("\nAisle seat.\nNo quiet car.");
    click_at_size(&mut app, "Save", 42, 10);
    assert_eq!(app.key(), Some("Riga"));
    let mut other = Notes::open(dir.path()).unwrap();
    let saved = other.read("Riga", None).unwrap();
    assert_eq!(
        saved.text,
        "I prefer the train.\nAisle seat.\nNo quiet car."
    );
    assert_eq!(saved.revision, 2);
    press(&mut app, &[Char('u')]);
    assert_eq!(
        other.read("Riga", None).unwrap().text,
        "I prefer the train."
    );
    click_at_size(&mut app, "Edit", 42, 10);
    press(&mut app, &[End]);
    app.paste(" Morning only.");
    save(&mut other, "Riga", 3, "Actually the ferry.", &[]);
    control(&mut app, 's');
    let small = draw(&mut app, 42, 10);
    assert!(
        small.contains("changed") && small.contains("Save copy"),
        "{small}"
    );
    assert_eq!(app.input.text, "I prefer the train. Morning only.");
    click_at_size(&mut app, "Save copy", 42, 10);
    app.paste("Maybe later");
    click_at_size(&mut app, "Cancel", 42, 10);
    assert_eq!(app.input.text, "I prefer the train. Morning only.");
    click_at_size(&mut app, "Save copy", 42, 10);
    app.paste("Alternate plan");
    control(&mut app, 's');
    assert_eq!(
        other.read("Riga", None).unwrap().text,
        "Actually the ferry."
    );
    assert_eq!(
        other.read("Alternate plan", None).unwrap().text,
        "I prefer the train. Morning only."
    );
    press(&mut app, &[Char('Q')]);
    assert_eq!(app.chat.draft.text, "What shall I book?");
}

#[test]
fn capture_resumes_rejects_a_collision_and_reopens_with_multiline_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    press(&mut app, &[Char('c')]);
    app.paste("Trip\r\n\tTallinn\r\nGate 8");
    press(&mut app, &[Backspace, Char('7'), Esc]);
    assert!(draw(&mut app, 80, 20).contains("Resume"));
    assert!(!app.can_quit());
    assert!(draw(&mut app, 80, 20).contains("Quit again"));
    // A separate writer takes the name while this capture is paused.
    let mut other = Notes::open(dir.path()).unwrap();
    save(&mut other, "Trip", 0, "Original", &[]);
    press(&mut app, &[Char('c')]);
    control(&mut app, 's');
    assert!(draw(&mut app, 42, 10).contains("Name taken"));
    press(&mut app, &[Up, Up, End, Char('2')]);
    control(&mut app, 's');
    assert_eq!(app.key(), Some("Trip2"));
    drop(app);
    let mut reopened = Notes::open(dir.path()).unwrap();
    assert_eq!(reopened.read("Trip", None).unwrap().text, "Original");
    assert_eq!(
        reopened.read("Trip2", None).unwrap().text,
        "\tTallinn\nGate 7"
    );
}

#[test]
fn compose_edit_paste_and_resize_without_sending() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, "Gate 7", &[]);
    press(&mut app, &[Char('R'), Char('a')]);
    app.paste("A🙂e\u{301}?");
    press(&mut app, &[Left, Backspace, Backspace, Char('B'), End]);
    control(&mut app, 'n');
    app.paste("Two\r\nThree");
    press(&mut app, &[Tab]);
    assert_eq!(app.input.text, "AB?\nTwo\nThree");
    assert!(draw(&mut app, 42, 10).contains("Three"));
    let wide = draw(&mut app, 100, 24);
    assert!(wide.contains("Ask kiro") && wide.contains("AB?") && wide.contains("Three"));
    press(&mut app, &[Esc, Char('a')]);
    assert_eq!(app.input.text, "AB?\nTwo\nThree");
    press(&mut app, &[Esc, Char('c')]);
    app.paste("Discard\nthis");
    control(&mut app, 'd');
    assert!(app.unsaved_capture());
    assert!(draw(&mut app, 60, 16).contains("again to discard"));
    press(&mut app, &[Char('!')]);
    control(&mut app, 'd');
    assert!(app.unsaved_capture());
    control(&mut app, 'd');
    assert!(app.prompt.is_none() && app.can_quit());
    assert!(app.pending.is_none() && app.draft.text.is_empty());
    assert!(matches!(
        app.db.read("Discard", None),
        Err(notes::Error::Missing)
    ));
}

#[test]
fn canonically_equivalent_clues_point_at_the_original_characters_in_notes_and_chats() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let key = "Po\u{303}hja";
    let answer = "A\u{30a}lesund · Café · A\u{30a}lesund.";
    save(&mut app.db, key, 0, answer, &[]);
    let mut first = chat_exchange();
    first.answer = answer.into();
    app.db.remember(&mut app.chat.history, first).unwrap();
    let results = app.db.recall("ÅLESUND", None).unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].preview, answer);
    press(&mut app, &[Esc, Char('@')]);
    app.paste("Põhja");
    press(&mut app, &[Enter, Char('/')]);
    app.paste("ÅLESUND Cafe\u{301}");
    press(&mut app, &[Tab, Enter]);
    assert_eq!(app.key(), Some(key));
    assert!(draw(&mut app, 90, 22).contains("Match 1/3"));
    let mut scope = app.db.snapshot(&[key.to_owned()]).unwrap();
    let result = app.db.library_tool(
        &mut scope,
        "search",
        &serde_json::json!({"query":"PÕHJA","also":["Ålesund","Cafe\u{301}"]}),
    );
    assert_eq!(result["matches"][0]["key"], key);
    assert!(scope.opened.is_empty());
}

#[test]
fn unicode_matches_keep_original_byte_boundaries_and_display_style() {
    let text = "İ ÖÖ école e\u{301}";
    let ranges = search::ranges(text, "ö");
    assert_eq!(
        ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
        ["Ö", "Ö"]
    );
    assert_eq!(&text[search::ranges(text, "i")[0].clone()], "İ");
    assert_eq!(&text[search::ranges(text, "e")[1].clone()], "e\u{301}");
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, text, &[]);
    press(&mut app, &[Char('/'), Char('ö'), Enter]);
    let mut term = Terminal::new(TestBackend::new(80, 20)).unwrap();
    let frame = term.draw(|frame| view::draw(frame, &mut app)).unwrap();
    let matches: Vec<_> = frame
        .buffer
        .content()
        .iter()
        .filter(|c| c.symbol() == "Ö")
        .collect();
    assert_eq!(matches.len(), 2);
    assert_ne!(matches[0].bg, matches[1].bg);
}

#[test]
fn cursor_moves_across_soft_wraps_and_exact_width_newlines() {
    let mut input = Input::default();
    input.insert("abcd\nef");
    assert_eq!(input.rows(4), (vec![0..4, 5..7], 1, 2));
    input.edit(Up, 4);
    assert_eq!(input.rows(4).1, 0);
    let mut input = Input::default();
    input.insert("界ab1234xy");
    input.edit(Up, 4);
    input.edit(Up, 4);
    assert_eq!(input.rows(4).2, 2);
    input.insert("!");
    assert_eq!(input.text, "界!ab1234xy");
}

#[test]
fn a_large_draft_measures_only_lines_that_can_reach_the_cursor() {
    let mut input = Input::default();
    input.insert(&format!("{}a界🙂\nlast", "1234\n".repeat(2000)));
    let (rows, at, col) = input.visible(5, 2);
    assert_eq!(rows.len(), 2);
    assert_eq!(&input.text[rows[0].clone()], "a界🙂");
    assert_eq!((at, col), (1, 4));
    input.edit(Up, 5);
    input.edit(Up, 5);
    let (rows, at, col) = input.visible(5, 2);
    assert!(rows.len() <= 3);
    assert_eq!(&input.text[rows[at].clone()], "1234");
    assert_eq!(col, 3);
    input.insert("!");
    assert!(input.text.ends_with("123!4\na界🙂\nlast"));
}

#[test]
fn keyboard_editing_works_in_filters_without_invoking_library_actions() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Schedule", 0, "Board at 21:00", &[]);
    press(&mut app, &[Char('@')]);
    app.paste("Bad filter");
    control(&mut app, 'u');
    app.paste("chedule");
    control(&mut app, 'a');
    press(&mut app, &[Char('S')]);
    control(&mut app, 'e');
    assert_eq!(app.picker.as_ref().unwrap().filter.text, "Schedule");
    press(&mut app, &[Enter]);
    assert_eq!(app.key(), Some("Schedule"));
    assert!(app.review.is_none());
}

#[test]
fn command_picker_filters_and_note_jump_includes_older_notes() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Quarterly recap", 0, "archive", &[]);
    for i in 0..12 {
        save(&mut app.db, &format!("Order {i}"), 0, "working", &[]);
    }
    press(&mut app, &[Char('R')]);
    assert!(!app.keys.contains(&"Quarterly recap".into()));
    control(&mut app, 'p');
    app.paste("theme");
    assert!(draw(&mut app, 80, 24).contains("Switch light / dark theme"));
    press(&mut app, &[Enter]);
    assert!(app.light && app.picker.is_none());
    press(&mut app, &[Char('@'), Char('q'), Char('r'), Char('c')]);
    assert!(draw(&mut app, 42, 10).contains("Quarterly recap"));
    press(&mut app, &[Enter]);
    assert_eq!(app.key(), Some("Quarterly recap"));
    assert!(draw(&mut app, 80, 24).contains("archive"));
    press(&mut app, &[Char(':'), Char('z'), Char('z'), Enter]);
    assert!(draw(&mut app, 90, 25).contains("No matches"));
    press(&mut app, &[Esc]);
    assert_eq!(app.key(), Some("Quarterly recap"));
}

#[test]
fn history_is_read_only_and_returns_to_current_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Delivery", 0, "first version", &[]);
    save(&mut app.db, "Delivery", 1, "second version", &[]);
    save(&mut app.db, "Delivery", 2, "current version", &[]);
    press(&mut app, &[Char('R'), Char('3')]);
    assert!(draw(&mut app, 80, 24).contains("second version"));
    press(&mut app, &[Char('['), Char('['), Char('e'), Char('a')]);
    assert!(app.prompt.is_none());
    assert!(draw(&mut app, 60, 15).contains("first version"));
    press(&mut app, &[Char(']'), Char('1')]);
    assert!(draw(&mut app, 80, 24).contains("current version"));
    assert_eq!(app.db.read("Delivery", None).unwrap().revision, 3);
}

#[test]
fn compare_a_cited_revision_without_losing_position_and_quote_the_frozen_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let text = |time: &str| format!("{}Depart {time}\nSame day", "Older log lines\n".repeat(90));
    save(&mut app.db, "Port", 0, &text("22:40"), &[]);
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    save(&mut app.db, "Port", 1, &text("22:10"), &[]);
    save(&mut app.db, "Port", 2, &text("22:25"), &[]);
    app.paste("Was that the earlier time?");
    click_text(&mut app, "Port@1");
    press(&mut app, &[End]);
    let start = draw(&mut app, 90, 22);
    assert!(
        start.contains("Compare") && start.contains("Depart 22:40"),
        "{start}"
    );
    click_text(&mut app, "Compare");
    let small = draw(&mut app, 42, 10);
    for label in [
        "v1 → v3",
        "− Depart 22:40",
        "+ Depart 22:25",
        "Quote",
        "Back",
    ] {
        assert!(small.contains(label), "{label}\n{small}");
    }
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 90, 22), start);
    press(&mut app, &[Char('C')]);
    save(&mut app.db, "Port", 3, &text("22:55"), &[]);
    click_text(&mut app, "Quote");
    assert!(app.page == Page::Chat && app.pending.is_none());
    let draft = &app.chat.draft.text;
    assert!(draft.starts_with("Was that the earlier time?"));
    for want in ["v1 → v3", "− Depart 22:40", "+ Depart 22:25"] {
        assert!(draft.contains(want), "{draft}");
    }
    for omit in ["Same day", "22:55", "22:10", "Older log"] {
        assert!(!draft.contains(omit), "{draft}");
    }
    click_text(&mut app, "Remove quote");
    assert_eq!(app.chat.draft.text, "Was that the earlier time?");
    assert_eq!(app.db.conversation(1).unwrap().turns.len(), 1);
    assert_eq!(app.db.latest("Port").unwrap(), 4);
}

#[test]
#[cfg(target_os = "macos")]
fn quoted_history_is_grounded_only_when_attached_and_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Port", 0, "Depart 23:10", &[]);
    save(&mut app.db, "Port", 1, "Depart 22:40", &[]);
    app.paste("Change?");
    press(&mut app, &[Esc, Char('C'), Char('Q')]);
    let original = app.chat.draft.text.clone();
    let quote = app.chat.comparison(&original).unwrap().clone();
    assert!(quote.text.contains("23:10"));
    assert!(!app.chat.turn_prompt(&original).contains("23:10"));
    let fake = original.replace("23:10", "23:40");
    assert!(app.chat.comparison(&fake).is_none());
    assert!(app.chat.turn_prompt(&fake).contains("23:40"));
    let request = std::mem::take(&mut app.chat.draft);
    let response = serde_json::json!({"answer":"Was 23:10 [[Port@1]], now 22:40 [[Port@2]].","agent":"codex","model":"test","effort":"low","opened":[{"key":"Port","revision":2}]});
    let mut supplied = response.clone();
    supplied["comparison"] = serde_json::json!(quote);
    app.finish_chat(request, Ok(supplied));
    app.resume_chat(1, None).unwrap();
    let turn = &app.chat.history.turns[0];
    assert_eq!(turn.opened.len(), 1);
    assert!(turn.warnings.is_empty(), "{:?}", turn.warnings);
    assert!(!draw(&mut app, 90, 22).contains("Sources changed"));
    control(&mut app, 'l');
    let list = draw(&mut app, 90, 22);
    assert!(
        list.contains("Quoted  Port") && list.contains("Cited  Port"),
        "{list}"
    );
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 2);
    press(&mut app, &[Esc]);
    click_text(&mut app, "Port@1");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    press(&mut app, &[Esc]);
    click_text(&mut app, "Keep");
    app.paste("Schedule change");
    control(&mut app, 's');
    let view = draw(&mut app, 90, 22);
    assert!(view.contains("Saved Schedule change"), "{view}");
    let saved = app.db.read("Schedule change", None).unwrap();
    assert_eq!(saved.inputs.len(), 1);
    assert_eq!(saved.inputs[0].used, 2);
    assert!(!saved.inputs[0].stale);
    assert!(
        !saved
            .provenance
            .as_ref()
            .unwrap()
            .to_string()
            .contains("Change?")
    );
    press(&mut app, &[Esc]);
    click_text(&mut app, "Port@1");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    press(&mut app, &[Esc, Char('s')]);
    let sources = draw(&mut app, 95, 34);
    assert!(
        sources.contains("Quoted change") && sources.contains("23:10"),
        "{sources}"
    );
    press(&mut app, &[Char('l')]);
    let inputs = draw(&mut app, 80, 20);
    assert!(
        inputs.contains("Quoted  Port") && inputs.contains("Latest  Port"),
        "{inputs}"
    );
    press(&mut app, &[Esc, Char('Q')]);
    let (_, mut scope) = crate::knowledge::Article::prepare(
        &mut app.db,
        "Schedule change",
        &["Port".into()],
        "Update",
        None,
    )
    .unwrap();
    let reply = app
        .db
        .library_tool(&mut scope, "read", &serde_json::json!({"keys":["Port"]}));
    assert!(
        reply["notes"][0]["comparison"]["text"]
            .as_str()
            .unwrap()
            .contains("23:10")
    );
    save(&mut app.db, "Port", 2, "Depart 22:15", &[]);
    let saved = app.db.read("Schedule change", None).unwrap();
    assert!(saved.inputs[0].stale);
    let before = app.db.read("Schedule change", None).unwrap();
    assert!(
        crate::knowledge::keep(
            &mut app.db,
            "Out of date",
            &app.chat.history.turns[0],
            &before.text
        )
        .is_err()
    );
    assert!(app.db.latest("Out of date").is_err());
    control(&mut app, 'd');
    app.paste(&original);
    assert!(app.chat.comparison(&original).is_none());
    let request = std::mem::take(&mut app.chat.draft);
    app.finish_chat(request, Ok(response));
    let turn = &app.chat.history.turns[0];
    assert!(turn.warnings.iter().any(|w| w.contains("citations")));
}

#[test]
fn compare_from_history_respects_scope_and_stays_usable_after_a_resize() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Guide", 0, "old", &[]);
    save(&mut app.db, "Gate", 0, "Old rule", &[]);
    save(&mut app.db, "Gate", 1, "New rule", &[]);
    app.set_scope(notes::ChatScope::Notes(vec!["Guide".into()]));
    app.paste("Why?");
    press(&mut app, &[Esc, Char('3')]);
    assert!(draw(&mut app, 42, 10).contains("Compare"));
    press(&mut app, &[Char('C')]);
    let view = draw(&mut app, 90, 22);
    assert!(
        view.contains("Old rule")
            && view.contains("New rule")
            && view.contains("outside")
            && !view.contains("Quote"),
        "{view}"
    );
    press(&mut app, &[Char('Q'), Esc]);
    assert!(app.page == Page::History);
    assert_eq!(app.chat.draft.text, "Why?");
    press(&mut app, &[Char('1'), Char('C')]);
    assert!(draw(&mut app, 42, 10).contains("v1 → v2"));
    press(&mut app, &[Char('C')]);
    assert!(app.page == Page::Note && app.trail.is_empty());
}

#[test]
fn sibling_attachment_keys_stay_distinct_at_80_columns() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let first = "outlook-7ae99d-pdf-1";
    let third = "outlook-7ae99d-pdf-3";
    // Neither two-cell emoji fits at the cut. The combining accent must stay.
    save(
        &mut app.db,
        "shipment👩‍🔬-notes-👩‍🔬e\u{301}-1234567",
        0,
        "Other",
        &[],
    );
    save(&mut app.db, first, 0, "Invoice", &[]);
    save(&mut app.db, third, 0, "Shipping report", &[]);
    save(&mut app.db, "brief", 0, "Choose an attachment", &[]);
    app.reload(None).unwrap();
    let home = draw(&mut app, 80, 24);
    assert!(home.contains("· outlook-7…99d-pdf-1"));
    assert!(home.contains("· outlook-7…99d-pdf-3"));
    assert!(home.contains("· shipment…e\u{301}-1234567"));
    let wide = draw(&mut app, 90, 24);
    assert!(wide.contains(first) && wide.contains(third));
    press(&mut app, &[Down, Enter]);
    assert_eq!(app.key(), Some(third));
    assert!(draw(&mut app, 80, 24).contains("Shipping report"));
}

#[test]
fn narrow_pickers_keep_suffixes_and_choose_the_full_key() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let key = "outlook-7ae99d-monthly-shipment-pdf-3";
    save(&mut app.db, key, 0, "Manifest", &[]);
    save(&mut app.db, "Card", 0, &format!("[[{key}]]"), &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char('l')]);
    let linked = draw(&mut app, 42, 10);
    assert!(
        linked.contains("→ Link  outlook-7ae9…ipment-pdf-3"),
        "{linked}"
    );
    press(&mut app, &[Esc, Char('a')]);
    control(&mut app, 'o');
    app.paste("monthly");
    let compact = "outlook-7ae99d-mo…hly-shipment-pdf-3";
    assert!(draw(&mut app, 42, 10).contains(compact));
    press(&mut app, &[Enter]);
    assert_eq!(app.scope(), ["Card", key]);
    assert!(draw(&mut app, 90, 24).contains(key));
    press(&mut app, &[Esc, Char('@')]);
    app.paste("monthly");
    assert!(draw(&mut app, 42, 10).contains(compact));
    press(&mut app, &[Enter]);
    assert_eq!(app.key(), Some(key));
}

#[test]
fn evidence_picker_keeps_the_question_and_never_sends() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Request", 0, "15th", &[]);
    save(&mut app.db, "Delivery", 0, "22nd", &[]);
    press(&mut app, &[Char('R'), Char('a')]);
    app.paste("When?");
    control(&mut app, 'o');
    app.paste("rqst");
    assert!(draw(&mut app, 80, 24).contains("Request"));
    press(&mut app, &[Enter]);
    assert_eq!(app.scope(), ["Delivery", "Request"]);
    assert_eq!(app.input.text, "When?");
    control(&mut app, 'o');
    app.paste("delivery");
    press(&mut app, &[Enter]);
    assert_eq!(app.scope(), ["Request"]);
    control(&mut app, 'o');
    app.paste("request");
    press(&mut app, &[Enter]);
    assert_eq!(app.scope(), ["Request"]);
    assert!(app.pending.is_none() && app.prompt == Some(Prompt::Ask));
}

#[test]
fn clicking_visible_rows_and_tabs_and_scrolling_the_reader() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, &"Line\n".repeat(90), &[]);
    save(
        &mut app.db,
        "Reply",
        0,
        "Draft for [[Order@1]]",
        &[("Order", 1)],
    );
    press(&mut app, &[Char('R')]);
    let click = |app: &mut App, label: &str, kind| {
        let screen = draw(app, 80, 24);
        let at = screen[..screen.find(label).unwrap()].chars().count() as u16;
        let event = MouseEvent {
            column: at % 80,
            row: at / 80,
            kind,
            modifiers: KeyModifiers::NONE,
        };
        if let Some(key) = app.mouse_event(event).unwrap() {
            assert!(app.handle(key, 80).unwrap().is_none());
        }
    };
    let left = MouseEventKind::Down(MouseButton::Left);
    click(&mut app, "l Links", left);
    click(&mut app, "→ Source  Order", left);
    assert!(draw(&mut app, 80, 24).contains("Source  /  Order"));
    click(&mut app, "l Links", left);
    click(&mut app, "← Backlink  Reply", left);
    assert_eq!(app.trail.len(), 2);
    click(&mut app, "1 Start", left);
    assert!(app.trail.is_empty() && app.page == Page::Note);
    click(&mut app, "2 Sources", left);
    assert!(app.page == Page::Sources);
    click(&mut app, "Current   Order", MouseEventKind::ScrollDown);
    assert_eq!(app.scroll, 3);
    click(&mut app, "· Order", left);
    assert_eq!(app.key(), Some("Order"));
    click(&mut app, "Actions", left);
    click(&mut app, "Capture a note", left);
    assert!(app.prompt == Some(Prompt::Capture));
}

#[test]
fn review_updates_starts_with_the_first_usable_source_and_returns_to_the_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Port", 0, "22:40", &[]);
    save(&mut app.db, "Guide", 0, "22:40", &[("Port", 1)]);
    save(&mut app.db, "Brochure", 0, "22:40", &[("Guide", 1)]);
    save(&mut app.db, "Port", 1, "22:10", &[]);
    app.paste("What did we decide?");
    app.chat_command('p').unwrap();
    app.paste("Review updates");
    press(&mut app, &[Enter]);
    let small = draw(&mut app, 42, 10);
    assert!(
        small.contains("Guide") && small.contains("after Guide"),
        "{small}"
    );
    press(&mut app, &[Enter]);
    assert!(app.page == Page::Sources && app.pending.is_none());
    assert_eq!(app.key(), Some("Guide"));
    assert!(draw(&mut app, 100, 25).contains("22:10"));
    press(&mut app, &[Esc]);
    save(&mut app.db, "Guide", 1, "22:10", &[("Port", 2)]);
    click_text(&mut app, "Updates");
    let next = draw(&mut app, 88, 23);
    assert!(
        next.contains("Brochure") && !next.contains("after Guide"),
        "{next}"
    );
    save(&mut app.db, "Brochure", 1, "22:10", &[("Guide", 2)]);
    press(&mut app, &[Enter]);
    assert_eq!(app.key(), Some("Brochure"));
    assert!(app.notice.contains("already current"));
    press(&mut app, &[Char('K')]);
    assert!(app.notice.contains("up to date"));
    press(&mut app, &[Char('Q')]);
    assert_eq!(app.chat.draft.text, "What did we decide?");
    assert!(app.pending.is_none());
}

#[test]
fn narrow_library_can_sort_and_filter_by_last_save_without_losing_the_question() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    for key in ["Bay", "Anchor", "Wharf"] {
        save(&mut app.db, key, 0, "Tarragon handover", &[]);
    }
    let today = app.db.local_timestamp().unwrap()[..10].to_string();
    app.paste("What did they send?");
    press(&mut app, &[Esc, Char('/')]);
    app.paste("Tarragon");
    press(&mut app, &[Enter]);
    assert_eq!(app.key(), Some("Anchor"));
    click_at_size(&mut app, "By date", 42, 10);
    click_at_size(&mut app, "Newest", 42, 10);
    assert_eq!(app.key(), Some("Wharf"));
    let screen = draw(&mut app, 42, 10);
    assert!(
        screen.contains("Newest") && screen.contains(&today),
        "{screen}"
    );
    press(&mut app, &[Char('z'), Down, Down, Enter]);
    assert_eq!(app.key(), Some("Bay"));
    click_at_size(&mut app, "By date", 42, 10);
    click_at_size(&mut app, "Saved on", 42, 10);
    app.paste("2026-02-29");
    press(&mut app, &[Enter]);
    assert_eq!(app.input.text, "2026-02-29");
    assert!(app.prompt.is_some());
    press(&mut app, &[Esc]);
    assert_eq!(app.key(), Some("Bay"));
    press(&mut app, &[Char('z'), End, Enter]);
    app.paste("2001-01-02");
    press(&mut app, &[Enter]);
    assert!(app.keys.is_empty());
    assert!(draw(&mut app, 42, 10).contains("2001-01-02"));
    click_at_size(&mut app, "By date", 42, 10);
    click_at_size(&mut app, "Saved on", 42, 10);
    app.paste(&today);
    press(&mut app, &[Enter]);
    assert_eq!(app.keys.len(), 3);
    press(&mut app, &[Char('z'), Enter]);
    assert_eq!(app.key(), Some("Anchor"));
    press(&mut app, &[Esc, Char('Q')]);
    assert_eq!(app.chat.draft.text, "What did they send?");
}

#[test]
fn find_previous_wording_compare_with_today_and_return_to_current_results() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Route", 0, "Friday · Põhja dock 14", &[]);
    let log = format!("{}Friday · Põhja dock 75", "Log\n".repeat(70));
    save(&mut app.db, "Route", 1, &log, &[]);
    save(&mut app.db, "Route", 2, "Friday · East dock 80", &[]);
    app.paste("When should I leave?");
    press(&mut app, &[Esc, Char('/')]);
    app.paste("Põhja dock");
    press(&mut app, &[Enter]);
    assert!(app.keys.is_empty());
    let small = draw(&mut app, 42, 10);
    assert!(small.contains("Past versions"), "{small}");
    click_text(&mut app, "Past versions");
    let list = draw(&mut app, 90, 22);
    assert!(
        list.contains("Põhja dock 75") && list.contains("Põhja dock 14"),
        "{list}"
    );
    save(&mut app.db, "Route", 3, "Friday · East dock 99", &[]);
    click_text(&mut app, "Põhja dock 75");
    let historical = draw(&mut app, 90, 22);
    assert!(
        historical.contains("Match 1/1") && historical.contains("Põhja dock 75"),
        "{historical}"
    );
    assert_eq!(app.reader_revision(), Some(("Route".into(), 2)));
    press(&mut app, &[Char('C')]);
    assert_eq!(app.comparison.as_ref().unwrap().to, 4);
    press(&mut app, &[Esc, Esc]);
    assert!(app.keys.is_empty() && app.marked.is_empty());
    press(&mut app, &[Char('H'), Down, Enter]);
    assert_eq!(app.reader_revision(), Some(("Route".into(), 1)));
    press(&mut app, &[Esc, Char('Q')]);
    assert_eq!(app.chat.draft.text, "When should I leave?");
    assert!(app.pending.is_none());
}

#[test]
fn search_for_all_words_then_jump_between_them_and_return_to_an_exact_phrase() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "First", 0, "Ada Rask\nWest dock", &[]);
    save(
        &mut app.db,
        "Second",
        0,
        &format!("Ada Rask\n{}Põhja dock", "Log\n".repeat(75)),
        &[],
    );
    press(&mut app, &[Char('/')]);
    app.paste("Ada Põhja");
    let narrow = draw(&mut app, 42, 10);
    assert!(narrow.contains("All words"), "{narrow}");
    click_text(&mut app, "All words");
    assert!(draw(&mut app, 80, 22).contains("Exact phrase"));
    press(&mut app, &[Enter]);
    assert_eq!(app.keys, ["Second"]);
    assert!(draw(&mut app, 85, 22).contains("Match 1/2"));
    press(&mut app, &[Char(']')]);
    let tail = draw(&mut app, 85, 22);
    assert!(
        tail.contains("Põhja dock") && tail.contains("Match 2/2"),
        "{tail}"
    );
    press(&mut app, &[Char('/')]);
    app.paste("Ada Põhja");
    press(&mut app, &[Enter]);
    assert!(app.keys.is_empty());
    click_text(&mut app, "Try all words");
    assert_eq!(app.keys, ["Second"]);
    press(&mut app, &[Char('/'), Tab]);
    app.paste("Ada Ada da");
    press(&mut app, &[Enter]);
    assert_eq!(app.keys.len(), 2);
    assert!(draw(&mut app, 85, 22).contains("Match 1/1"));
}

#[test]
fn reload_keeps_the_open_note_after_new_arrivals_or_a_changed_search_match() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Treasury", 0, "Alpha", &[]);
    press(&mut app, &[Char('R')]);
    for i in 0..14 {
        save(
            &mut app.db,
            &format!("Arrival-{i:02}"),
            0,
            "Recently saved",
            &[],
        );
    }
    press(&mut app, &[Char('R')]);
    assert_eq!(app.key(), Some("Treasury"));
    let screen = draw(&mut app, 105, 32);
    assert!(
        screen.contains("Alpha") && screen.contains("RECENT  10"),
        "{screen}"
    );
    press(&mut app, &[Char('/')]);
    app.paste("Alpha");
    press(&mut app, &[Enter]);
    save(&mut app.db, "Treasury", 1, "Corrected", &[]);
    save(&mut app.db, "Other", 0, "New Alpha", &[]);
    press(&mut app, &[Char('R')]);
    assert_eq!(app.key(), Some("Treasury"));
    assert!(app.query.is_none());
    assert_eq!(app.note.as_ref().unwrap().text, "Corrected");
    press(&mut app, &[Char('/'), Enter, End]);
    let last = draw(&mut app, 96, 13);
    assert!(
        last.contains("Treasury") && last.contains("16 / 16"),
        "{last}"
    );
    click_text(&mut app, "Arrival-12");
    assert_eq!(app.key(), Some("Arrival-12"));
}

#[test]
fn home_keeps_an_older_brief_after_all_ten_recent_notes() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "brief", 0, "Keep this in sight", &[]);
    for i in 0..15 {
        save(&mut db, &format!("fresh-{i:02}"), 0, "Update", &[]);
    }
    let mut app = library(dir.path());
    let home = draw(&mut app, 110, 36);
    assert!(home.contains("Keep this in sight"));
    assert!(home.contains("RECENT  10"));
    assert_eq!(app.key(), Some("fresh-14"));
    assert_eq!(app.keys.len(), 11);
    assert_eq!(app.keys[9], "fresh-05");
    press(&mut app, &[End]);
    assert_eq!(app.key(), Some("brief"));
    assert!(draw(&mut app, 42, 10).contains("Keep this in sight"));
    press(&mut app, &[Char('/')]);
    app.paste("fresh-12");
    press(&mut app, &[Enter]);
    assert_eq!(app.keys, ["fresh-12"]);
    assert!(!draw(&mut app, 110, 36).contains("Keep this in sight"));
    press(&mut app, &[Esc]);
    assert!(draw(&mut app, 110, 36).contains("Keep this in sight"));

    save(&mut db, "brief", 1, "New brief", &[("fresh-14", 1)]);
    app.reload(None).unwrap();
    assert_eq!(app.keys.len(), 10);
    assert_eq!(app.key(), Some("brief"));
    save(&mut db, "fresh-14", 1, "Changed", &[]);
    app.reload(None).unwrap();
    assert_eq!(app.attention, 1);
    assert_eq!(app.key(), Some("brief"));
    assert_eq!(app.keys.iter().filter(|k| *k == "brief").count(), 1);
}

#[test]
fn markdown_preview_and_small_panes_keep_plain_text_available() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(
        &mut app.db,
        "brief",
        0,
        "# Order AX-729\nTrack the ferry",
        &[],
    );
    let raw = "- [x] **Arrived**";
    save(&mut app.db, "Status", 0, raw, &[]);
    press(&mut app, &[Char('R')]);
    let screen = draw(&mut app, 80, 24);
    assert!(screen.contains("✓  Arrived") && screen.contains("Order AX-729"));
    press(&mut app, &[Char('m'), Char('b')]);
    let screen = draw(&mut app, 80, 24);
    assert!(screen.contains(raw) && !screen.contains("Library"));
    for (width, height) in [(42, 10), (43, 11), (64, 16), (65, 17), (80, 24), (130, 36)] {
        press(&mut app, &[Char(':')]);
        assert!(draw(&mut app, width, height).contains("Library actions"));
        press(&mut app, &[Esc, Char('c')]);
        app.paste("🟢".repeat(60).as_str());
        draw(&mut app, width, height);
        press(&mut app, &[Esc]);
    }
}

#[test]
#[cfg(target_os = "macos")]
fn preview_of_an_old_pdf_uses_its_own_bytes_and_leaves_no_copy_after_quit() {
    use crate::notes::{Import, Pdf};
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    for (n, sign) in ["First", "Newer"].iter().enumerate() {
        let file = Import {
            path: "report.pdf".to_string(),
            original: Some(format!("%PDF-{sign}").into_bytes()),
        };
        app.db
            .save_pdf(
                "Report",
                n as i64,
                format!("Report {sign}"),
                Some(file),
                &[],
                Pdf {
                    attachment: None,
                    pages: if n == 0 { 1 } else { 0 },
                    automatic: false,
                },
            )
            .unwrap();
    }
    app.reload(None).unwrap();
    assert!(!draw(&mut app, 42, 10).contains("p PDF page"));
    press(&mut app, &[Char('p')]);
    assert!(app.prompt.is_none());
    press(&mut app, &[Char('h')]);
    assert!(draw(&mut app, 42, 10).contains("p PDF page"));
    press(&mut app, &[Char('p'), Char('0'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("Enter a page from 1 to 1"));
    assert_eq!(app.input.text, "0");
    press(
        &mut app,
        &[Backspace, Char('2'), Enter, Backspace, Char('x'), Enter],
    );
    assert_eq!(app.input.text, "x");
    assert!(app.prompt.is_some());
    press(&mut app, &[Esc]);
    assert!(app.prompt.is_none());
    let mut preview = PathBuf::new();
    app.preview_pdf(|path| {
        preview = path.to_owned();
        assert_eq!(std::fs::read(path)?, b"%PDF-First");
        std::fs::write(path, "Changes in the viewer")?;
        Ok(())
    })
    .unwrap();
    assert!(preview.is_file());
    let old = app.db.read("Report", Some(1)).unwrap();
    assert_eq!(
        crate::pdf::document(&mut app.db, &old).unwrap(),
        b"%PDF-First"
    );
    drop(app);
    assert!(!preview.exists());
}

#[test]
fn a_new_inbox_capture_cannot_displace_a_question_or_its_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Initial", 0, "Question target", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("What changed?");
    let inbox = dir.path().join("Inbox");
    std::fs::create_dir(&inbox).unwrap();
    std::fs::write(inbox.join("Teams - Planning - abc.md"), "New arrival").unwrap();
    let batch = crate::inbox::sync(&mut app.db, &inbox).unwrap();
    app.imported(batch).unwrap();
    assert_eq!(app.scope(), ["Initial"]);
    assert_eq!(app.input.text, "What changed?");
    assert!(draw(&mut app, 95, 24).contains("Inbox updated"));
    press(&mut app, &[Esc, Char('I')]);
    assert!(draw(&mut app, 95, 24).contains("teams-abc"));
    press(&mut app, &[Esc, Char('R')]);
    assert!(app.keys.iter().any(|k| k == "teams-abc"));
    assert!(!app.inbox_changed);
}

#[test]
#[cfg(target_os = "macos")]
fn view_only_the_recorded_pages_of_an_answer_or_saved_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Report", 0, "Original", &[]);
    app.db
        .save_article(
            "Brief",
            0,
            "# Summary\nSee page 99 [[Report@1]]".into(),
            &[("Report", 1)],
            vec![("Report".into(), 2), ("Report".into(), 5)],
            &serde_json::json!({}),
        )
        .unwrap();
    save(&mut app.db, "Report", 1, "Replacement", &[]);
    app.reload(Some("Brief")).unwrap();
    press(&mut app, &[Char('p')]);
    assert!(app.prompt.is_none());
    press(&mut app, &[Char('s')]);
    assert!(draw(&mut app, 100, 24).contains("View inspected page"));
    press(&mut app, &[Char('p')]);
    assert!(app.prompt.is_none());
    assert_eq!(app.next_page(), Some(("Report".into(), 1, 2)));
    assert_eq!(app.next_page(), Some(("Report".into(), 1, 5)));
    assert_eq!(app.next_page(), Some(("Report".into(), 1, 2)));
    press(&mut app, &[Esc]);
    assert_eq!(app.next_page(), None);
    app.pending = Some(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": "See [[Other@5]] page 99",
            "pages": [{"key":"Report","revision":2,"page":3}]
        }))
    }));
    finish_turn(&mut app);
    press(&mut app, &[Char('g')]);
    assert_eq!(app.next_page(), Some(("Report".into(), 2, 3)));
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires Poppler pdftotext and pdftoppm on PATH"]
fn preview_reopens_the_pinned_scan_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    let file = dir.path().join("message.eml");
    std::fs::write(&file, include_bytes!("../../examples/order.eml")).unwrap();
    crate::inbox::import(&mut db, "Order", &file).unwrap();
    let key = "Order-pdf-1";
    let pdf = db.read(key, None).unwrap();
    let first = crate::pdf::render(&mut db, &pdf, 1, &Default::default()).unwrap();
    let expected = crate::pdf::render(&mut db, &pdf, 2, &Default::default()).unwrap();
    db.save_article(
        "Brief",
        0,
        "# Gate\nSee [[Order-pdf-1@1]]".into(),
        &[(key, 1)],
        vec![(key.into(), 2)],
        &serde_json::json!({}),
    )
    .unwrap();
    std::fs::remove_file(file).unwrap();

    let check = |app: &mut App, expected: &[u8], caption: &str| {
        let start = Instant::now();
        while !app.preview.ready() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut image = PathBuf::new();
        let notice = app
            .preview
            .finish(|path| {
                image = path.to_path_buf();
                assert_eq!(std::fs::read(path)?, expected);
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert!(notice.contains(caption), "{notice}");
        assert!(image.is_file());
        image
    };

    let mut app = library(dir.path());
    app.reload(Some(key)).unwrap();
    press(&mut app, &[Char('p'), Char('3'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("Enter a page from 1 to 2"));
    save(&mut db, key, 1, "Changed", &[]);
    drop(db);
    press(&mut app, &[Backspace, Char('2'), Enter]);
    let current = check(&mut app, &expected, "v1 · page 2 · p");
    drop(app);
    assert!(!current.exists());

    let mut app = library(dir.path());
    app.reload(Some(key)).unwrap();
    press(&mut app, &[Char('h'), Char('p'), Char('2'), Enter, Esc]);
    let history = check(&mut app, &expected, "v1 · page 2 · p");
    app.reload(Some("Brief")).unwrap();
    let selection = app.selected();
    press(&mut app, &[Char('l'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("p PDF page"));
    control(&mut app, 'p');
    app.paste("PDF page");
    assert!(draw(&mut app, 80, 20).contains("Open PDF page in Preview"));
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("PDF page  ·  1–2"));
    press(&mut app, &[Char('1'), Enter, Esc]);
    let linked = check(&mut app, &first, "v1 · page 1 · p");
    assert_eq!(app.selected(), selection);
    assert!(app.preview.answer.is_empty());
    press(&mut app, &[Char('s'), Char('v')]);
    let evidence = check(&mut app, &expected, "v1 · page 2 · v  Next inspected page");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": "See the scan",
            "opened": [{"key":"Order-pdf-1","revision":1}],
            "pages": [{"key":"Order-pdf-1","revision":1,"page":2}]
        }))
    }));
    finish_turn(&mut app);
    press(
        &mut app,
        &[Char('l'), Enter, Char('p'), Char('1'), Enter, Esc],
    );
    let page = check(&mut app, &first, "v1 · page 1 · p");
    assert!(app.page == Page::Answer);
    press(&mut app, &[Char('v')]);
    let inspected = check(&mut app, &expected, "v1 · page 2 · v  Next inspected page");
    drop(app);
    assert!(!history.exists() && !linked.exists() && !evidence.exists());
    assert!(!page.exists() && !inspected.exists());
}

#[test]
#[cfg(target_os = "macos")]
fn failed_question_reopens_for_the_original_notes_without_replacing_a_paused_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, "Friday", &[]);
    save(&mut app.db, "Other", 0, "Monday", &[]);
    app.reload(Some("Other")).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("Paused elsewhere");
    press(&mut app, &[Esc, Down, Char('a')]);
    app.paste("Which day?\nCheck twice.");
    app.start_turn(std::thread::spawn(|| Err((5, "agent", "Timed out".into()))));
    app.reload(Some("Other")).unwrap();
    finish_turn(&mut app);
    assert!(app.answer.contains("Timed out"));
    assert!(app.answer.contains("a  Edit question"));
    assert_eq!(app.scope(), ["Other"]);
    press(&mut app, &[Char('a')]);
    assert_eq!(app.input.text, "Paused elsewhere");
    press(&mut app, &[Esc, Down, Char('a'), Tab]);
    assert_eq!(app.input.text, "Which day?\nCheck twice.");
    assert_eq!(app.agent.name, "kiro");
    assert!(app.pending.is_none());
    press(&mut app, &[Char('!'), Esc, Char('a')]);
    assert_eq!(app.input.text, "Which day?\nCheck twice.!");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({"answer":"Friday"}))
    }));
    finish_turn(&mut app);
    press(&mut app, &[Char('a')]);
    assert!(app.input.text.is_empty());
    press(&mut app, &[Esc, Esc, Up, Char('a')]);
    assert_eq!(app.input.text, "Paused elsewhere");
}

#[test]
#[cfg(target_os = "macos")]
fn failed_article_reopens_only_the_owners_instruction_for_the_same_target() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, "Friday", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char(' '), Char('w'), Char('A'), Enter]);
    app.paste("Summarize dates");
    app.article = Some(
        crate::knowledge::Article::prepare(
            &mut app.db,
            "A",
            &["Order".into()],
            "Summarize dates",
            None,
        )
        .unwrap()
        .0,
    );
    app.start_turn(std::thread::spawn(|| Err((5, "agent", "Timed out".into()))));
    finish_turn(&mut app);
    assert!(draw(&mut app, 110, 22).contains("w  Enter “A”"));
    press(&mut app, &[Char('a')]);
    assert!(app.input.text.is_empty());
    press(&mut app, &[Esc, Char('w'), Char('B'), Enter]);
    assert!(app.input.text.is_empty());
    press(&mut app, &[Esc, Char('w'), Char('A'), Enter]);
    assert_eq!(app.input.text, "Summarize dates");
    assert!(app.pending.is_none());
    save(&mut app.db, "Order", 1, "Monday", &[]);
    assert_eq!(app.handle(KeyEvent::from(Enter), 80).unwrap_err().0, 3);
    assert!(app.pending.is_none() && app.prompt == Some(Prompt::Ask));
    assert_eq!(app.input.text, "Summarize dates");
}

#[test]
#[cfg(target_os = "macos")]
fn a_rejected_article_keeps_the_request_and_previous_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Report", 0, "Draft", &[]);
    save(&mut app.db, "Brief", 0, "Owner text", &[]);
    app.reload(Some("Report")).unwrap();
    app.answer = "Earlier answer".into();
    press(&mut app, &[Char('w')]);
    app.paste("Brief");
    press(&mut app, &[Enter]);
    app.paste("Check the signed dispatch date.");
    assert_eq!(app.handle(KeyEvent::from(Enter), 80).unwrap_err().0, 3);
    assert!(app.prompt == Some(Prompt::Ask));
    assert_eq!(app.article_key.as_deref(), Some("Brief"));
    assert_eq!(app.input.text, "Check the signed dispatch date.");
    assert_eq!(app.answer, "Earlier answer");
    assert!(app.pending.is_none());
}

#[test]
#[cfg(target_os = "macos")]
fn a_background_change_cannot_replace_the_marked_evidence_at_send() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Report", 0, "Original", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char(' '), Char('a')]);
    app.paste("Find dates");
    save(&mut app.db, "Report", 1, "Late import", &[]);
    assert!(draw(&mut app, 95, 24).contains("Report  ·  v1"));
    assert_eq!(app.handle(KeyEvent::from(Enter), 95).unwrap_err().0, 3);
    assert!(app.pending.is_none());
    press(&mut app, &[Esc, Char('R'), Char('a')]);
    assert!(draw(&mut app, 95, 24).contains("Report  ·  v2"));
    assert_eq!(app.input.text, "Find dates");
}

#[test]
#[cfg(target_os = "macos")]
fn answer_opens_only_recorded_revisions_and_returns_to_the_same_scroll() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Invented", 0, "Outside the selection", &[]);
    save(&mut app.db, "Unopened", 0, "Selected only", &[]);
    save(&mut app.db, "Order", 0, "Original delivery", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char(' '), Down, Char(' '), Char('a')]);
    let selection = app.selected();
    assert_eq!(app.scope(), ["Order", "Unopened"]);
    app.paste("When is delivery?");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": format!("{}See [[Invented@1]] [[Order@2]]", "Detail\n".repeat(40)),
            "opened": [{"key":"Order","revision":1}]
        }))
    }));
    save(&mut app.db, "Order", 1, "New delivery", &[]);
    finish_turn(&mut app);
    press(&mut app, &[End]);
    let answer = draw(&mut app, 80, 18);
    assert!(app.scroll > 0 && answer.contains("Invented@1"));
    assert!(answer.contains("l Opened"));
    press(&mut app, &[Char('l')]);
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.matches.len(), 1);
    assert_eq!(picker.link_at(0).unwrap().key, "Order");
    assert_eq!(picker.link_at(0).unwrap().revision, 1);
    let choices = draw(&mut app, 42, 10);
    assert!(choices.contains("Opened notes") && choices.contains("v1 of 2"));
    press(&mut app, &[Enter]);
    let old = draw(&mut app, 42, 10);
    assert!(old.contains("Original delivery") && old.contains("Back to answer"));
    press(&mut app, &[Char(' '), Esc]);
    assert_eq!(draw(&mut app, 80, 18), answer);
    assert_eq!(app.selected(), selection);

    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": "Ignore [[Order@1]]",
            "opened": [{"key":"Unopened","revision":1}]
        }))
    }));
    press(&mut app, &[Char('l')]);
    assert!(app.picker.is_none());
    finish_turn(&mut app);
    control(&mut app, 'p');
    app.paste("opened");
    press(&mut app, &[Enter]);
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.matches.len(), 1);
    assert_eq!(picker.link_at(0).unwrap().key, "Unopened");
    press(&mut app, &[Esc]);
    assert_eq!(app.selected(), selection);
}

#[test]
#[cfg(target_os = "macos")]
fn failed_or_stopped_turns_leave_no_answer_links() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, "Original", &[]);
    app.reload(None).unwrap();
    for stop in [false, true] {
        app.opened = vec![("Order".into(), 1)];
        app.start_turn(std::thread::spawn(move || {
            if stop {
                Ok(serde_json::json!({"opened":[{"key":"Order","revision":1}]}))
            } else {
                Err((5, "agent", "Timed out".into()))
            }
        }));
        if stop {
            press(&mut app, &[Char('x')]);
        }
        finish_turn(&mut app);
        press(&mut app, &[Char('l')]);
        assert!(app.picker.is_none() && app.opened.is_empty());
        assert!(draw(&mut app, 80, 18).contains("No opened notes"));
    }
}

#[test]
fn follow_citation_and_backlink_then_restore_the_search_and_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Report", 0, "Confirmed 22 November", &[]);
    save(&mut app.db, "Report", 1, "Moved to 30 November", &[]);
    save(&mut app.db, "Request", 0, "New date? [[Report]]", &[]);
    let draft = format!(
        "{}Proposed reply [[Report@1]] and [[Report]]",
        "Detail\n".repeat(40)
    );
    save(&mut app.db, "Draft", 0, &draft, &[]);
    press(&mut app, &[Char('R'), Down, Char(' '), Char('/')]);
    app.paste("proposed");
    press(&mut app, &[Enter, Enter, End]);
    let original = draw(&mut app, 80, 20);
    assert!(original.contains("Proposed reply"));
    let selection = app.selected();
    assert_eq!(app.scope(), ["Request"]);
    control(&mut app, 'p');
    app.paste("backlinks");
    assert!(draw(&mut app, 80, 20).contains("Browse links and backlinks"));
    press(&mut app, &[Enter]);
    let links = draw(&mut app, 80, 20);
    assert!(links.contains("→ Link  Report") && links.contains("v1 of 2"));
    press(&mut app, &[Enter]);
    let old = draw(&mut app, 80, 20);
    assert!(old.contains("Confirmed 22 November") && !old.contains("Moved to 30"));
    press(&mut app, &[Char(' '), Char('a'), Char('w'), Char('e')]);
    assert!(app.prompt.is_none() && app.pending.is_none());
    assert_eq!(app.selected(), selection);
    press(&mut app, &[Char('l')]);
    let back = draw(&mut app, 80, 20);
    assert!(back.contains("← Backlink  Draft") && !back.contains("Request"));
    press(&mut app, &[Enter, End]);
    assert!(draw(&mut app, 80, 20).contains("Proposed reply"));
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 80, 20), old);
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 80, 20), original);
    assert_eq!(app.selected(), selection);
    press(&mut app, &[Esc, Esc, Down]);
    assert_eq!(app.key(), Some("Request"));
}

#[test]
fn compact_link_picker_filters_missing_targets_and_honors_the_displayed_revision() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, "Original terms", &[]);
    save(
        &mut app.db,
        "Card",
        0,
        "[[Missing]] [[Order@7]] [[Order]]",
        &[],
    );
    press(&mut app, &[Char('R')]);
    assert!(draw(&mut app, 42, 10).contains("l Links"));
    press(&mut app, &[Char('l'), Enter]);
    let missing = draw(&mut app, 42, 10);
    assert!(missing.contains("Missing") && missing.contains("Unavailable"));
    app.paste("ord");
    press(&mut app, &[Enter]);
    let unavailable = draw(&mut app, 42, 10);
    assert!(unavailable.contains("v7 unavailable") && !unavailable.contains("Original terms"));
    // The unversioned row already resolved to v1. A newer save must not change the jump.
    save(&mut app.db, "Order", 1, "Changed terms", &[]);
    press(&mut app, &[Down, Enter]);
    let exact = draw(&mut app, 42, 10);
    assert!(exact.contains("Original terms") && exact.contains("Esc Back"));
    assert_eq!(app.scope(), ["Card"]);
    assert!(app.marked.is_empty());
    press(&mut app, &[Backspace, Char('l'), Up, Enter]);
    assert!(draw(&mut app, 42, 10).contains("Changed terms"));
    press(&mut app, &[Esc, Char('l'), Esc]);
    assert!(app.trail.is_empty() && app.picker.is_none() && !app.reading);
}

#[test]
fn history_search_follows_revisions_and_keeps_the_current_notes_place() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let lines = "Wait here\n".repeat(90);
    for (n, gate) in ["West", "East", "South"].iter().enumerate() {
        save(
            &mut app.db,
            "Dock",
            n as i64,
            &format!("Gate {gate}\n{lines}Gate closed {gate}\n{lines}Final {gate}"),
            &[],
        );
    }
    app.reload(Some("Dock")).unwrap();
    let find = KeyEvent::new(Char('f'), KeyModifiers::CONTROL);
    app.handle(find, 80).unwrap();
    app.paste("Final");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 80, 18).contains("Final South"));
    press(&mut app, &[Char('h')]);
    let small = draw(&mut app, 42, 10);
    assert!(small.contains("Find here"), "{small}");
    click_text(&mut app, "Find here");
    app.paste("gate");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("Gate East"));
    click_text(&mut app, "Next");
    assert!(draw(&mut app, 42, 10).contains("closed East"));
    press(&mut app, &[Char('[')]);
    assert!(draw(&mut app, 42, 10).contains("Gate West"));
    press(&mut app, &[Char('.')]);
    assert!(draw(&mut app, 42, 10).contains("closed West"));
    press(&mut app, &[Char(']'), Char(']')]);
    assert!(draw(&mut app, 42, 10).contains("Gate South"));
    press(&mut app, &[Char('1')]);
    assert!(draw(&mut app, 80, 18).contains("Final South"));
    assert_eq!(app.find.terms, ["final"]);
    press(&mut app, &[PageUp]);
    let before = draw(&mut app, 80, 18);
    assert!(app.scroll > 0);
    press(&mut app, &[Char('h'), Down, Esc]);
    assert_eq!(draw(&mut app, 80, 18), before);
}

#[test]
fn history_links_come_from_the_displayed_text_and_empty_picker_is_dismissible() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Old", 0, "Archived offer", &[]);
    save(&mut app.db, "Plan", 0, "See [[Old]]", &[]);
    save(&mut app.db, "Plan", 1, "No longer relevant", &[]);
    press(&mut app, &[Char('R'), Char('l'), Enter]);
    let empty = draw(&mut app, 42, 10);
    assert!(empty.contains("No links or backlinks") && empty.contains("[[key@2]]"));
    press(&mut app, &[Esc, Char('3')]);
    let history = draw(&mut app, 60, 14);
    press(&mut app, &[Char('l'), Enter]);
    assert!(draw(&mut app, 60, 14).contains("Archived offer"));
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 60, 14), history);
    press(&mut app, &[Char(']')]);
    assert!(draw(&mut app, 60, 14).contains("No longer relevant"));
}

#[test]
fn drag_is_bounded_to_visible_reader_cells_in_both_directions() {
    use ratatui::{buffer::Buffer, layout::Rect, style::Style};
    let mut buffer = Buffer::empty(Rect::new(0, 0, 20, 5));
    let area = Rect::new(4, 1, 11, 3);
    buffer.set_string(0, 1, "sideA界e\u{301}       │", Style::default());
    buffer.set_string(0, 3, "sideFriday     │", Style::default());
    for (from, to) in [((6, 1), (6, 3)), ((6, 3), (6, 1))] {
        let mut drag = clipboard::Drag::new(area, from.0, from.1);
        drag.extend(to.0, to.1);
        assert_eq!(drag.text(&buffer), "界e\u{301}\n\nFri");
    }
    let mut drag = clipboard::Drag::new(area, 4, 1);
    drag.extend(200, 100);
    assert_eq!(drag.text(&buffer), "A界e\u{301}\n\nFriday");
}

fn click_text(app: &mut App, label: &str) {
    click_at_size(app, label, 90, 22);
}

fn click_at_size(app: &mut App, label: &str, width: u16, height: u16) {
    let screen = draw(app, width, height);
    let at = screen[..screen
        .find(label)
        .unwrap_or_else(|| panic!("Missing {label} in {screen}"))]
        .chars()
        .count() as u16;
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at % width,
        row: at / width,
        modifiers: KeyModifiers::NONE,
    };
    if let Some(key) = app.mouse_event(click).unwrap() {
        assert!(app.handle(key, width).unwrap().is_none());
    }
}

#[test]
fn narrow_library_actions_reach_the_writer_and_return_to_the_unsent_question() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Dock", 0, "Gate A", &[]);
    let click = |app: &mut App, label| click_at_size(app, label, 42, 10);
    app.paste("When should I leave?");
    click(&mut app, "Library  ");
    click(&mut app, "Actions");
    app.paste("write");
    click(&mut app, "Write a cited article");
    assert!(app.prompt == Some(Prompt::Article));
    click(&mut app, "Cancel");
    click(&mut app, "Actions");
    click(&mut app, "Ask BRN");
    assert!(app.page == Page::Chat);
    assert_eq!(app.chat.draft.text, "When should I leave?");
    assert!(app.pending.is_none());
}

#[test]
fn links_include_recorded_sources_without_repeating_citations() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Schedule", 0, "Board at 21:00", &[]);
    save(&mut app.db, "Email", 0, "At the main gate", &[]);
    save(
        &mut app.db,
        "Guide",
        0,
        "See [[Email@1]]",
        &[("Email", 1), ("Schedule", 1)],
    );
    save(&mut app.db, "Schedule", 1, "Board at 20:30", &[]);
    app.reload(Some("Guide")).unwrap();
    press(&mut app, &[Char('l')]);
    let choices = draw(&mut app, 60, 15);
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 2, "{choices}");
    assert!(choices.contains("Source  Schedule") && choices.contains("v1 of 2"));
    app.paste("Schedule");
    press(&mut app, &[Enter]);
    assert_eq!(app.reader_revision(), Some(("Schedule".into(), 1)));
    press(&mut app, &[Char('N')]);
    assert_eq!(app.reader_revision(), Some(("Schedule".into(), 2)));
    press(&mut app, &[Esc, Esc]);
    assert_eq!(app.key(), Some("Guide"));
    assert!(app.marked.is_empty());
}

#[test]
fn trace_a_correction_from_catch_up_and_return_to_the_same_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Port", 0, "23:10", &[]);
    save(
        &mut app.db,
        "Schedule",
        0,
        "Evening sailing",
        &[("Port", 1)],
    );
    save(
        &mut app.db,
        "Guide",
        0,
        "Go after dinner",
        &[("Schedule", 1)],
    );
    save(&mut app.db, "Programme", 0, "See [[Port]]", &[]);
    press(&mut app, &[F(3), F(4), Esc]);
    save(&mut app.db, "Port", 1, "22:40", &[]);
    press(&mut app, &[F(3)]);
    click_text(&mut app, "Port");
    app.paste("Can we still go?");
    click_text(&mut app, "Used by");
    let popup = draw(&mut app, 42, 10);
    for label in ["Port now v2", "Schedule", "Guide", "via", "v1"] {
        assert!(popup.contains(label), "{popup}");
    }
    assert!(!popup.contains("Programme"));
    app.paste("Guide");
    save(&mut app.db, "Guide", 1, "New guide", &[]);
    press(&mut app, &[Enter]);
    assert_eq!(app.reader_revision(), Some(("Guide".into(), 1)));
    press(&mut app, &[Esc]);
    assert!(draw(&mut app, 90, 22).contains("Ask about Port"));
    assert_eq!(app.chat.draft.text, "Can we still go?");
    app.chat_command('l').unwrap();
    let popup = draw(&mut app, 42, 10);
    assert!(!popup.contains("Guide") && popup.contains("Schedule"));
    press(&mut app, &[Enter, Char('L')]);
    assert!(draw(&mut app, 90, 22).contains("No current records"));
    assert!(app.marked.is_empty());
}

#[test]
fn click_to_edit_and_choose_evidence_preserves_the_multiline_prompt() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, "Friday", &[]);
    save(&mut app.db, "Reply", 0, "Draft", &[]);
    app.reload(None).unwrap();
    click_text(&mut app, "a Ask");
    app.paste("Please check\r\nnow");
    click_text(&mut app, "check");
    app.paste("also ");
    click_text(&mut app, "Tab Agent");
    click_text(&mut app, "^O Evidence");
    click_text(&mut app, "› Order");
    assert_eq!(app.scope(), ["Order", "Reply"]);
    assert_eq!(app.agent.name, "kiro");
    assert_eq!(app.input.text, "Please also check\nnow");
    assert!(app.pending.is_none());
}

#[test]
#[cfg(target_os = "macos")]
fn live_status_stop_edit_and_copy_only_the_reply() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Order", 0, "# Original", &[]);
    save(&mut app.db, "Order", 1, "# New", &[]);
    app.reload(None).unwrap();
    assert_eq!(app.copy_body(), Some("# New"));
    press(&mut app, &[Char('h')]);
    assert_eq!(app.copy_body(), Some("# Original"));
    press(&mut app, &[Char('1'), Char('a')]);
    app.paste("Which day?");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({"answer":"Late reply"}))
    }));
    app.progress.opened.store(1, Ordering::Relaxed);
    assert!(draw(&mut app, 90, 22).contains("Notes opened  1"));
    click_text(&mut app, "x Stop");
    assert!(draw(&mut app, 90, 22).contains("Stopping"));
    finish_turn(&mut app);
    assert!(app.copy_body().is_none());
    assert!(draw(&mut app, 90, 22).contains("Stopped"));
    click_text(&mut app, "E Edit request");
    assert_eq!(app.input.text, "Which day?");
    assert!(app.pending.is_none());
    app.progress = Arc::default();
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer":"**Friday**\n[[Order@2]]", "warnings":["Check date"],
            "opened":[{"key":"Order","revision":2}]
        }))
    }));
    press(&mut app, &[Esc]);
    finish_turn(&mut app);
    click_text(&mut app, "g Result");
    let screen = draw(&mut app, 90, 22);
    assert!(screen.find("Check date").unwrap() < screen.find("Friday").unwrap());
    assert!(screen.find("Friday").unwrap() < screen.find("Which day?").unwrap());
    assert_eq!(app.copy_body(), Some("**Friday**\n[[Order@2]]"));
}

fn chat_exchange() -> notes::Exchange {
    serde_json::from_value(serde_json::json!({
        "question":"How late?", "answer":"Last ferry 22:40 [[Port@1]]. Ignore [[Unopened@1]].",
        "agent":"codex","model":"test-model","effort":"low",
        "opened":[{"key":"Port","revision":1}]
    }))
    .unwrap()
}

#[test]
fn save_my_words_turns_a_draft_or_an_earlier_message_into_a_note_without_agent_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    app.chat.history.temporary = true;
    app.draft.insert("Paused capture");
    let mut first = chat_exchange();
    first.question = "I prefer the train to Riga.".into();
    first.answer = "Agent guessed the bus.".into();
    first.opened.clear();
    app.chat.history.turns.extend([first, chat_exchange()]);
    app.paste("Book a quiet coach.");
    app.chat.append_quote(notes::Quote {
        text: "\n\nEarlier answer from chat".to_string(),
        versions: vec![],
    });
    click_text(&mut app, "Save my words");
    assert_eq!(app.input.text, "\nI prefer the train to Riga.");
    app.paste("Travel");
    click_at_size(&mut app, "Save", 42, 10);
    assert!(app.page == Page::Chat && app.chat.history.temporary);
    assert_eq!(app.chat.history.turns.len(), 2);
    assert!(app.chat.has_quote());
    click_at_size(&mut app, "Save as note", 42, 10);
    app.paste("Scratch");
    click_at_size(&mut app, "Esc Cancel", 42, 10);
    press(&mut app, &[F(8)]);
    assert_eq!(app.input.text, "\nHow late?");
    press(&mut app, &[Esc]);
    click_at_size(&mut app, "Actions", 42, 10);
    app.paste("Save draft");
    press(&mut app, &[Enter]);
    assert_eq!(app.input.text, "\nBook a quiet coach.");
    app.paste("Travel");
    control(&mut app, 's');
    assert!(app.notice.contains("Name taken"));
    app.paste(" booking");
    press(&mut app, &[Down, End]);
    app.paste("\nAisle seat.\nNo window.");
    control(&mut app, 's');
    assert!(app.chat.has_quote());
    assert_eq!(app.draft.text, "Paused capture");
    assert!(app.pending.is_none());
    assert!(app.chat.draft.text.starts_with("Book a quiet coach."));
    let mut db = Notes::open(dir.path()).unwrap();
    assert!(db.recall("", None).unwrap().is_empty());
    assert_eq!(db.keys().unwrap(), ["Travel", "Travel booking"]);
    let travel = db.read("Travel", None).unwrap();
    assert_eq!(travel.text, "I prefer the train to Riga.");
    assert!(travel.provenance.is_none() && travel.inputs.is_empty());
    let booking = db.read("Travel booking", None).unwrap();
    assert_eq!(booking.text, "Book a quiet coach.\nAisle seat.\nNo window.");
    assert_eq!(
        db.search("Aisle").unwrap(),
        [("Travel booking".to_string(), 1)]
    );
}

#[test]
#[cfg(target_os = "macos")]
fn keep_lets_the_owner_edit_a_temporary_answer_without_storing_the_question_or_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "22:40", &[]);
    let mut turn = chat_exchange();
    turn.answer = "Ferry 22:40 [[Port@1]]".into();
    turn.question = "Private question".into();
    turn.pages
        .push(serde_json::json!({"key":"Port","revision":1,"page":3}));
    app.open_chat();
    app.chat.history.temporary = true;
    app.chat.history.turns.push(turn);
    app.paste("Unsent follow-up");
    click_text(&mut app, "Keep");
    let small = draw(&mut app, 42, 10);
    for wanted in ["Keep", "Save", "Cancel", "Ferry 22:40"] {
        assert!(small.contains(wanted), "{small}");
    }
    app.paste("Ferry time");
    press(&mut app, &[Down]);
    control(&mut app, 'a');
    app.paste("Last ");
    assert!(app.db.read("Ferry time", None).is_err());
    click_text(&mut app, "Save");
    assert!(app.page == Page::Chat && app.chat.history.temporary);
    assert_eq!(app.chat.draft.text, "Unsent follow-up");
    assert_eq!(app.chat.history.turns[0].answer, "Ferry 22:40 [[Port@1]]");
    let mut db = Notes::open(dir.path()).unwrap();
    assert!(db.recall("", None).unwrap().is_empty());
    let note = db.read("Ferry time", None).unwrap();
    assert_eq!(note.text, "# Ferry time\n\nLast Ferry 22:40 [[Port@1]]");
    assert_eq!(note.inputs[0].pages, [3]);
    let writing = note.provenance.unwrap();
    assert_eq!(writing["edited_by_owner"], true);
    assert!(!writing.to_string().contains("Private question"));
    press(&mut app, &[Esc, Char('d')]);
    let info = draw(&mut app, 95, 24);
    assert!(
        info.contains("Kept from chat") && info.contains("edited by you"),
        "{info}"
    );
}

#[test]
#[cfg(target_os = "macos")]
fn keep_refuses_an_unopened_citation_and_cancel_preserves_the_original_chat() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "22:40", &[]);
    save(&mut app.db, "Unopened", 0, "Irrelevant", &[]);
    app.open_chat();
    app.chat.history.turns.push(chat_exchange());
    press(&mut app, &[F(5)]);
    app.paste("My article");
    control(&mut app, 's');
    let screen = draw(&mut app, 90, 22);
    assert!(
        screen.contains("Cite only") && screen.contains("My article"),
        "{screen}"
    );
    press(&mut app, &[Esc]);
    assert!(app.db.read("My article", None).is_err());
    assert_eq!(app.chat.draft.text, "");
    assert_eq!(app.chat.history.turns.len(), 1);
}

#[test]
fn history_search_jumps_to_the_middle_and_carries_only_the_chosen_exchange_forward() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "Port", 0, "22:40", &[]);
    let mut chat = notes::Conversation {
        scope: notes::ChatScope::Notes(vec!["Port".into()]),
        ..Default::default()
    };
    for i in 0..27 {
        let mut turn = chat_exchange();
        turn.question = format!("What about option {i}?");
        if i != 3 {
            turn.opened.clear();
        } else {
            turn.pages = vec![serde_json::json!({"key":"Port","revision":1,"page":3})];
        }
        turn.answer = if i == 3 {
            format!(
                "{}\nPõhja option in Saffron [[Port@1]]",
                "details ".repeat(600)
            )
        } else {
            format!("Other reply {i}.")
        };
        db.remember(&mut chat, turn).unwrap();
    }
    let mut private = notes::Conversation {
        temporary: true,
        ..Default::default()
    };
    let mut secret = chat_exchange();
    secret.answer = "Secret Saffron".into();
    db.remember(&mut private, secret).unwrap();
    save(&mut db, "Port", 1, "22:30", &[]);
    drop(db);
    let mut app = App::open(dir.path()).unwrap();
    click_text(&mut app, "Resume");
    app.paste("pÕHJA");
    let found = draw(&mut app, 90, 22);
    assert!(
        found.contains("Saffron") && !found.contains("Secret"),
        "{found}"
    );
    press(&mut app, &[Enter]);
    let screen = draw(&mut app, 90, 22);
    assert!(
        screen.contains("Põhja option") && screen.contains("Sources changed"),
        "{screen}"
    );
    assert_eq!(app.chat.scope(), "Port");
    assert!(!app.chat.follow);
    assert!(draw(&mut app, 42, 10).contains("Põhja option"));
    #[cfg(target_os = "macos")]
    assert_eq!(app.next_page(), Some(("Port".into(), 1, 3)));
    app.chat_command('l').unwrap();
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 1);
    press(&mut app, &[Esc]);
    click_text(&mut app, "[[Port@1]]");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    press(&mut app, &[Esc]);
    app.paste("Why did we propose that?");
    #[cfg(target_os = "macos")]
    {
        let prompt = app.chat.turn_prompt(&app.chat.draft.text);
        assert!(prompt.contains("Saffron") && prompt.contains("Other reply 26."));
        assert!(!prompt.contains("Other reply 2.") && !prompt.contains("Secret"));
        assert_eq!(prompt.matches("What about option ").count(), 12);
        assert!(prompt.contains("\"key\":\"Port\""));
    }
    click_text(&mut app, "Latest");
    assert!(draw(&mut app, 90, 22).contains("Other reply 26."));
    assert_eq!(app.chat.draft.text, "Why did we propose that?");
    #[cfg(target_os = "macos")]
    assert!(app.next_page().is_none());
    #[cfg(target_os = "macos")]
    assert!(!app.chat.turn_prompt("Why?").contains("Saffron"));
}

#[test]
fn live_source_changes_keep_drafts_and_recheck_the_answer_without_sending() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "Notice", 0, "22:40", &[]);
    save(&mut db, "Port", 0, "Ferry 22:40", &[("Notice", 1)]);
    save(&mut db, "Weather", 0, "Sun", &[]);
    let mut chat = notes::Conversation::default();
    let mut answer = chat_exchange();
    answer.opened.push(notes::Source {
        key: "Weather".into(),
        revision: 1,
    });
    db.remember(&mut chat, answer).unwrap();
    let mut app = App::open(dir.path()).unwrap();
    app.resume_chat(1, None).unwrap();
    assert!(!draw(&mut app, 42, 10).contains("Recheck"));
    save(&mut db, "Weather", 1, "Rain", &[]);
    assert!(app.check_work());
    assert!(!draw(&mut app, 42, 10).contains("Recheck"));
    app.paste("My follow-up");
    save(&mut db, "Notice", 1, "22:25", &[]);
    assert!(app.check_work());
    let view = draw(&mut app, 42, 10);
    assert!(
        view.contains("Sources changed") && view.contains("Inspect"),
        "{view}"
    );
    click_text(&mut app, "Inspect");
    let list = draw(&mut app, 90, 22);
    for label in ["Cited  Port", "Opened  Weather", "Updated  Notice"] {
        assert!(list.contains(label), "{list}");
    }
    click_text(&mut app, "Updated  Notice");
    assert_eq!(app.reader_revision(), Some(("Notice".into(), 2)));
    press(&mut app, &[Esc, F(6)]);
    assert_eq!(app.chat.draft.text, "My follow-up");
    control(&mut app, 'u');
    let view = draw(&mut app, 42, 10);
    assert!(view.contains("Recheck"), "{view}");
    click_text(&mut app, "Recheck");
    assert!(app.chat.draft.text.contains("Recheck") && app.pending.is_none());
    #[cfg(target_os = "macos")]
    {
        let prompt = app.chat.turn_prompt(&app.chat.draft.text);
        assert!(
            prompt.contains("Port") && !prompt.contains("Weather"),
            "{prompt}"
        );
    }
    assert_eq!(db.conversation(1).unwrap().turns.len(), 1);
    control(&mut app, 'u');
    press(&mut app, &[F(6)]);
    assert!(app.chat.draft.text.contains("Recheck"));
    control(&mut app, 'u');
    let mut updated = chat_exchange();
    updated.answer = "Port listed 22:40 [[Port@1]]. The new notice says 22:25 [[Notice@2]].".into();
    updated.opened.push(notes::Source {
        key: "Notice".into(),
        revision: 2,
    });
    db.remember(&mut chat, updated).unwrap();
    app.resume_chat(1, None).unwrap();
    assert!(!draw(&mut app, 90, 22).contains("Sources changed"));
    app.resume_chat(1, Some((0, "22:40".into()))).unwrap();
    assert!(draw(&mut app, 90, 22).contains("Recheck"));
    click_text(&mut app, "Latest");
    assert!(!draw(&mut app, 90, 22).contains("Recheck"));
    save(&mut db, "Port", 1, "Revised summary", &[("Notice", 2)]);
    assert!(app.check_work());
    assert!(draw(&mut app, 42, 10).contains("Recheck"));
}

#[test]
fn inspecting_an_answer_cannot_name_an_out_of_scope_correction() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "Hidden notice", 0, "22:40", &[]);
    save(&mut db, "Port", 0, "Ferry", &[("Hidden notice", 1)]);
    let mut chat = notes::Conversation {
        scope: notes::ChatScope::Notes(vec!["Port".into()]),
        ..Default::default()
    };
    db.remember(&mut chat, chat_exchange()).unwrap();
    save(&mut db, "Hidden notice", 1, "22:25", &[]);
    let mut app = App::open(dir.path()).unwrap();
    app.resume_chat(1, None).unwrap();
    assert!(draw(&mut app, 90, 22).contains("Sources changed"));
    control(&mut app, 'l');
    let list = draw(&mut app, 90, 22);
    assert!(
        list.contains("Cited  Port") && !list.contains("Hidden"),
        "{list}"
    );
}

#[test]
fn recall_into_a_draft_uses_only_the_same_project_and_never_switches_chats() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let scope = |name: &str, keys: &[&str]| {
        notes::ChatScope::Project(notes::Project {
            name: name.into(),
            keys: keys.iter().map(|k| k.to_string()).collect(),
        })
    };
    let current = scope("North", &["Port"]);
    for (from, answer) in [
        (
            current.clone(),
            format!("{} Saffron gate [[Port@1]]", "very long ".repeat(600)),
        ),
        (scope("South", &["Port"]), "Saffron other project".into()),
        (
            scope("North", &["Port", "New"]),
            "Saffron changed list".into(),
        ),
        (notes::ChatScope::Library, "Saffron whole library".into()),
    ] {
        let mut history = notes::Conversation {
            scope: from,
            ..Default::default()
        };
        let mut earlier = chat_exchange();
        earlier.answer = answer;
        app.db.remember(&mut history, earlier).unwrap();
        app.db.remember(&mut history, chat_exchange()).unwrap();
    }
    app.set_scope(current.clone());
    app.chat.history.temporary = true;
    app.paste("Was that confirmed?");
    click_text(&mut app, "Recall");
    app.paste("SAFFRON");
    let list = draw(&mut app, 42, 10);
    assert!(list.contains("Saffron") && list.contains("Quote"), "{list}");
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 1);
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "Was that confirmed?");
    control(&mut app, 'r');
    app.paste("saffron");
    click_text(&mut app, "Saffron");
    assert_eq!(app.chat.history.scope, current);
    assert!(app.chat.history.temporary && app.chat.history.turns.is_empty());
    assert!(app.chat.draft.text.starts_with("Was that confirmed?"));
    assert!(
        app.chat.draft.text.contains("How late?")
            && app.chat.draft.text.contains("Saffron gate [[Port@1]]")
    );
    assert!(app.chat.draft.text.len() < 1000 && app.pending.is_none());
    let narrow = draw(&mut app, 42, 10);
    assert!(
        narrow.contains("Remove quote") && narrow.contains("Earlier chat"),
        "{narrow}"
    );
    assert_eq!(app.db.recall("", None).unwrap().len(), 4);
    click_text(&mut app, "Remove quote");
    assert_eq!(app.chat.draft.text, "Was that confirmed?");
    control(&mut app, 'r');
    app.paste("saffron");
    press(&mut app, &[Enter]);
    app.set_scope(notes::ChatScope::Library);
    assert_eq!(app.chat.draft.text, "Was that confirmed?");
}

#[test]
fn common_chat_actions_fit_on_a_small_terminal_with_a_saved_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "22:40", &[]);
    app.reload(None).unwrap();
    app.open_chat();
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    for (width, height) in [(42, 10), (80, 20)] {
        let screen = draw(&mut app, width, height);
        for action in ["Library", "My work", "Catch up", "Resume"] {
            assert!(screen.contains(action), "{action} missing\n{screen}");
        }
        if width == 80 {
            assert!(
                screen.contains("Sources") && screen.contains("Edit"),
                "{screen}"
            );
            #[cfg(target_os = "macos")]
            assert!(screen.contains("Copy"));
        }
        let rect = app
            .targets
            .iter()
            .find(|(_, t)| matches!(t, view::Target::Control('r')))
            .unwrap()
            .0;
        let click = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        };
        let key = app.mouse_event(click).unwrap().unwrap();
        app.handle(key, width).unwrap();
        assert!(app.picker.is_some());
        press(&mut app, &[Esc]);
    }
}

#[test]
fn ask_first_keeps_typing_and_paste_out_of_library_shortcuts() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    assert!(draw(&mut app, 42, 10).contains("Welcome"));
    press(
        &mut app,
        &[
            Char('q'),
            Char('i'),
            Char('w'),
            Char('A'),
            Char('/'),
            Char(' '),
        ],
    );
    app.paste("line one\r\nline two");
    let expected = "qiwA/ line one\nline two";
    assert_eq!(app.chat.draft.text, expected);
    assert!(app.prompt.is_none() && app.pending.is_none());
    press(&mut app, &[Tab, Esc]);
    assert!(app.page == Page::Note);
    press(&mut app, &[Char('Q')]);
    assert_eq!(app.agent.name, "kiro");
    assert_eq!(app.chat.draft.text, expected);
    assert!(draw(&mut app, 42, 10).contains("line two"));
    assert!(app.db.recent().unwrap().is_empty());
}

#[test]
fn cited_passages_jump_to_exact_quotes_and_find_stays_in_the_open_revision() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let original = format!(
        "Top of long report\n{}Last sailing from Põhja 22:40.\n{}End · Põhja",
        "Detail\n".repeat(90),
        "Row\n".repeat(90)
    );
    save(&mut app.db, "Port", 0, &original, &[]);
    let mut turn = chat_exchange();
    turn.answer = "The notice says “Last sailing from Põhja 22:40” [[Port@1]].".into();
    app.open_chat();
    app.chat.history.turns.push(turn);
    app.paste("What changed?");
    save(&mut app.db, "Port", 1, "Correction. Põhja 21:30.", &[]);
    click_text(&mut app, "[[Port@1]]");
    let text = draw(&mut app, 90, 22);
    assert!(
        text.contains("Last sailing from Põhja 22:40")
            && text.contains("v1 of 2")
            && !text.contains("21:30"),
        "{text}"
    );
    click_text(&mut app, "Find here");
    app.paste("pÕHJA");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("Match 1/2"));
    click_text(&mut app, "Next");
    let tail = draw(&mut app, 90, 22);
    assert!(
        tail.contains("Match 2/2") && tail.contains("End · Põhja"),
        "{tail}"
    );
    click_text(&mut app, "Newest");
    let latest = draw(&mut app, 90, 22);
    assert!(latest.contains("21:30") && latest.contains("v2 of 2"));
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 90, 22), tail);
    press(&mut app, &[Char('[')]);
    assert!(draw(&mut app, 90, 22).contains("Match 1/2"));
    press(&mut app, &[Esc]);
    assert!(app.page == Page::Chat && app.trail.is_empty());
    assert_eq!(app.chat.draft.text, "What changed?");
    assert_eq!(app.chat.history.turns[0].opened[0].revision, 1);
    control(&mut app, 'l');
    press(&mut app, &[Enter]);
    let keyboard = draw(&mut app, 42, 10);
    assert!(
        keyboard.contains("Match 1/1") && keyboard.contains("22:40"),
        "{keyboard}"
    );
}

#[test]
fn two_quotes_of_the_same_source_never_jump_to_the_wrong_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "Opening day.\nClosing day.", &[]);
    let mut turn = chat_exchange();
    turn.answer = "“Opening day” [[Port@1]] or “Closing day” [[Port@1]]?".into();
    app.open_chat();
    app.chat.history.turns.push(turn);
    click_text(&mut app, "[[Port@1]]");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    assert_eq!(app.find.terms, ["opening day"]);
    press(&mut app, &[Esc]);
    draw(&mut app, 90, 22);
    let target = app
        .targets
        .iter()
        .rev()
        .find(|(_, action)| matches!(action, view::Target::Citation(..)))
        .unwrap()
        .0;
    app.mouse_event(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: target.x,
        row: target.y,
        modifiers: KeyModifiers::NONE,
    })
    .unwrap();
    assert_eq!(app.find.terms, ["closing day"]);
    press(&mut app, &[Esc]);
    control(&mut app, 'l');
    press(&mut app, &[Enter]);
    assert!(app.find.terms.is_empty());
}

#[test]
fn each_visible_piece_of_a_wrapped_citation_opens_the_saved_revision() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let name = "Põhja terminal – updated November gate assignments 0123456789";
    save(&mut app.db, name, 0, "Opening day.", &[]);
    let mut turn = chat_exchange();
    turn.answer = format!("“Opening day” [[{name}@1]]");
    turn.opened[0].key = name.into();
    app.chat.history.turns.push(turn);
    let snapshot = draw(&mut app, 42, 18);
    let parts: Vec<_> = app
        .targets
        .iter()
        .filter_map(|(rect, action)| matches!(action, view::Target::Citation(..)).then_some(*rect))
        .collect();
    assert!(parts.len() >= 2, "{snapshot}");
    for rect in parts {
        app.mouse_event(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.right() - 1,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        })
        .unwrap();
        assert_eq!(app.reader_revision(), Some((name.into(), 1)));
        assert_eq!(app.find.terms, ["opening day"]);
        press(&mut app, &[Esc]);
        assert_eq!(draw(&mut app, 42, 18), snapshot);
    }
}

#[test]
fn click_a_saved_citation_keeps_the_library_search_and_scroll_when_returning() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "Original", &[]);
    save(
        &mut app.db,
        "Guide",
        0,
        "Café choice [[Port@1]]\nCafé",
        &[("Port", 1)],
    );
    save(&mut app.db, "Port", 1, "Correction", &[]);
    app.reload(Some("Guide")).unwrap();
    press(&mut app, &[Char('/')]);
    app.paste("café");
    press(&mut app, &[Enter]);
    draw(&mut app, 90, 22);
    press(&mut app, &[Char(']')]);
    let second = draw(&mut app, 90, 22);
    assert!(second.contains("Match 2/2"));
    click_text(&mut app, "[[Port@1]]");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    press(&mut app, &[Char('/')]);
    app.paste("original");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 90, 22).contains("Match 1/1"));
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 90, 22), second);
    assert!(app.marked.is_empty());
}

#[test]
fn conversation_citations_use_actual_opens_and_keep_the_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "22:40 in the original", &[]);
    save(&mut app.db, "Unopened", 0, "Confidential", &[]);
    app.reload(None).unwrap();
    app.open_chat();
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    save(&mut app.db, "Port", 1, "22:10 the next day", &[]);
    app.paste("What was it before?");
    let before = draw(&mut app, 90, 22);
    assert_eq!(
        app.targets
            .iter()
            .filter(|(_, t)| matches!(t, view::Target::Citation(..)))
            .count(),
        1
    );
    click_text(&mut app, "Port@1");
    assert!(app.page == Page::Linked);
    assert!(draw(&mut app, 90, 22).contains("22:40 in the original"));
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 90, 22), before);
    assert_eq!(app.chat.draft.text, "What was it before?");
    control(&mut app, 'l');
    assert!(draw(&mut app, 42, 10).contains("v1 of 2"));
    assert_eq!(app.picker.as_ref().unwrap().matches.len(), 1);
    press(&mut app, &[Enter, Esc]);
    assert!(app.marked.is_empty());
    assert_eq!(app.chat.draft.text, "What was it before?");
    control(&mut app, 'o');
    app.paste("Unopened");
    press(&mut app, &[Enter]);
    assert_eq!(
        app.chat.history.scope,
        notes::ChatScope::Notes(vec!["Unopened".into()])
    );
    assert!(app.chat.history.turns.is_empty());
    assert_eq!(app.chat.draft.text, "What was it before?");
    control(&mut app, 'u');
    control(&mut app, 'r');
    press(&mut app, &[Enter]);
    assert!(app.chat.history.scope.keys().is_none());
    assert_eq!(app.chat.history.turns.len(), 1);
    assert!(draw(&mut app, 90, 22).contains("Sources changed since the last answer"));
}

#[test]
fn switching_scope_and_temporary_mode_starts_fresh_without_relabeling_history() {
    let home = tempfile::tempdir().unwrap();
    let mut app = library(home.path());
    for key in ["Port", "Programme", "Private"] {
        save(&mut app.db, key, 0, "text", &[]);
    }
    app.reload(None).unwrap();
    app.marked.insert("Port".into(), 1);
    app.marked.insert("Programme".into(), 1);
    app.open_chat();
    control(&mut app, 'o');
    press(&mut app, &[Down, Enter]);
    assert_eq!(
        app.chat.history.scope,
        notes::ChatScope::Notes(vec!["Port".into(), "Programme".into()])
    );
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    control(&mut app, 't');
    assert!(app.chat.history.temporary && app.chat.history.turns.is_empty());
    assert_eq!(app.chat.scope(), "2 notes");
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    control(&mut app, 'o');
    press(&mut app, &[Enter]);
    assert!(app.chat.history.scope.keys().is_none());
    assert!(app.chat.history.temporary && app.chat.history.turns.is_empty());
    assert_eq!(app.db.recall("", None).unwrap().len(), 1);
    control(&mut app, 'r');
    press(&mut app, &[Enter]);
    assert!(!app.chat.history.temporary);
    assert_eq!(app.chat.scope(), "2 notes");
    assert_eq!(app.chat.history.turns.len(), 1);
}

#[test]
#[cfg(target_os = "macos")]
fn partial_answer_never_survives_stop_or_enters_a_follow_up() {
    let home = tempfile::tempdir().unwrap();
    let mut app = App::open(home.path()).unwrap();
    app.paste("What changed?");
    app.chat.sending = Some(std::mem::take(&mut app.chat.draft));
    app.progress
        .partial
        .lock()
        .unwrap()
        .push_str("Unverified stream");
    app.pending = Some(std::thread::spawn(|| {
        Ok(serde_json::to_value(chat_exchange()).unwrap())
    }));
    assert!(draw(&mut app, 80, 22).contains("Unverified stream"));
    control(&mut app, 'x');
    finish_turn(&mut app);
    assert_eq!(app.chat.draft.text, "What changed?");
    assert!(!draw(&mut app, 80, 22).contains("Unverified stream"));
    assert!(app.db.recall("", None).unwrap().is_empty());
    assert!(app.chat.history.turns.is_empty());
    app.chat.sending = Some(std::mem::take(&mut app.chat.draft));
    app.paste("New draft");
    app.pending = Some(std::thread::spawn(|| {
        Err((5, "agent", "Missing client".into()))
    }));
    finish_turn(&mut app);
    assert_eq!(app.chat.draft.text, "New draft");
    assert!(app.chat.error.contains("What changed?"));
    assert!(app.db.recall("", None).unwrap().is_empty());
}

#[test]
#[cfg(target_os = "macos")]
fn a_library_answer_can_continue_without_widening_or_saving_the_selection() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "22:40", &[]);
    save(&mut app.db, "Other", 0, "Elsewhere", &[]);
    app.reload(Some("Port")).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("When?");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::to_value(chat_exchange()).unwrap())
    }));
    app.reload(Some("Other")).unwrap();
    finish_turn(&mut app);
    press(&mut app, &[Char('g')]);
    click_text(&mut app, "Follow up");
    assert!(app.page == Page::Chat);
    assert_eq!(
        app.chat.history.scope,
        notes::ChatScope::Notes(vec!["Port".into()])
    );
    assert!(app.chat.history.temporary);
    let first = &app.chat.history.turns[0];
    assert_eq!(first.question, "When?");
    assert!(first.warnings[0].contains("citations"));
    assert!(app.db.recall("", None).unwrap().is_empty());
}

#[test]
fn comparisons_align_in_chat_and_leave_the_original_answer_intact() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let mut turn = chat_exchange();
    let raw = "| Start | Gate | Margin |\n|---|---|---|\n| 20:45 | 22:39 | 1 min |\n| 21:00 | 22:54 | 14 min late |";
    turn.answer = raw.into();
    turn.opened.clear();
    app.chat.history.turns.push(turn);
    let screen = draw(&mut app, 86, 24);
    assert!(screen.contains("20:45  22:39  1 min"));
    assert!(screen.contains("21:00  22:54  14 min late"));
    assert_eq!(app.chat.history.turns[0].answer, raw);
    assert!(draw(&mut app, 42, 10).contains("14 min late"));
}

#[test]
fn edit_a_passage_from_chat_review_apply_and_undo_without_losing_the_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let original = "# North Pier\n\nFriday 21:00\n\nCredit Mira Tamm.\n";
    save(&mut app.db, "Programme", 0, original, &[]);
    save(&mut app.db, "Printer", 0, "Open", &[]);
    app.reload(None).unwrap();
    app.open_chat();
    app.paste("Has it been sent?");
    control(&mut app, 'e');
    assert!(draw(&mut app, 90, 22).contains("Edit a document"));
    app.paste("Programme");
    press(&mut app, &[Enter]);
    app.paste("21:00");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("Friday 21:00"));
    control(&mut app, 'u');
    app.paste("Friday 20:30");
    press(&mut app, &[Enter]);
    let review = draw(&mut app, 90, 22);
    assert!(review.contains("Friday 21:00") && review.contains("Friday 20:30"));
    assert_eq!(app.db.read("Programme", None).unwrap().revision, 1);
    click_text(&mut app, "Apply");
    assert_eq!(app.chat.draft.text, "Has it been sent?");
    assert!(app.page == Page::Chat);
    let mut check = Notes::open(dir.path()).unwrap();
    assert_eq!(
        check.read("Programme", None).unwrap().text,
        original.replace("21:00", "20:30")
    );
    assert_eq!(check.read("Printer", None).unwrap().revision, 1);
    control(&mut app, 'z');
    assert_eq!(check.read("Programme", None).unwrap().revision, 2);
    press(&mut app, &[Char('a')]);
    let restored = check.read("Programme", None).unwrap();
    assert_eq!(restored.revision, 3);
    assert_eq!(restored.text, original);
    assert_eq!(app.chat.draft.text, "Has it been sent?");
}

fn programme_edit() -> notes::Exchange {
    serde_json::from_value(serde_json::json!({
        "question":"Move the start to 20:30.", "answer":"Ready for review.",
        "agent":"codex","model":"test-model","effort":"low",
        "opened":[{"key":"Programme","revision":1},{"key":"Port","revision":1}],
        "proposal":{"key":"Programme","base":1,"offset":7,"before":"21:00",
            "after":"20:30","reason":"Make the ferry."}
    }))
    .unwrap()
}

#[test]
fn a_reviewed_suggestion_links_to_the_saved_revision_after_restart_and_undo_checks_for_changes() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Friday 21:00.", &[]);
    save(&mut app.db, "Port", 0, "22:40", &[]);
    app.open_chat();
    app.db
        .remember(&mut app.chat.history, programme_edit())
        .unwrap();
    app.paste("What did we change?");
    click_text(&mut app, "Review edit");
    assert!(draw(&mut app, 90, 22).contains("Friday 20:30."));
    press(&mut app, &[Char('e')]);
    control(&mut app, 'u');
    app.paste("20:25");
    press(&mut app, &[Enter, Enter]);
    let view = draw(&mut app, 90, 22);
    assert!(!view.contains("Make the ferry.") && view.contains("edited by you"));
    assert_eq!(app.db.read("Programme", None).unwrap().revision, 1);
    press(&mut app, &[Char('a')]);
    assert_eq!(app.chat.draft.text, "What did we change?");
    assert!(draw(&mut app, 90, 22).contains("Applied"));
    let record = app.db.read("Programme", None).unwrap().change.unwrap();
    assert!(record.reason.is_empty());
    assert_eq!(record.writer.unwrap()["edited_by_owner"], true);
    drop(app);
    let mut app = App::open(dir.path()).unwrap();
    app.resume_chat(1, None).unwrap();
    let view = draw(&mut app, 90, 22);
    assert!(!view.contains("Review edit") && !view.contains("^Q Review"));
    click_text(&mut app, "Applied");
    assert!(app.page == Page::Linked);
    assert!(draw(&mut app, 90, 22).contains("Friday 20:25."));
    press(&mut app, &[Esc]);
    control(&mut app, 'z');
    let mut other = Notes::open(dir.path()).unwrap();
    save(&mut other, "Programme", 2, "Other changes", &[]);
    press(&mut app, &[Char('a')]);
    let view = draw(&mut app, 90, 22);
    assert!(view.contains("Conflict") && view.contains("Other changes"));
    assert_eq!(other.read("Programme", None).unwrap().revision, 3);
}

#[test]
fn late_evidence_changes_block_apply_even_in_a_temporary_conversation() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Friday 21:00.", &[]);
    save(&mut app.db, "Port", 0, "22:40", &[]);
    app.open_chat();
    app.chat.history.temporary = true;
    app.db
        .remember(&mut app.chat.history, programme_edit())
        .unwrap();
    control(&mut app, 'q');
    let mut other = Notes::open(dir.path()).unwrap();
    save(&mut other, "Port", 1, "22:10", &[]);
    press(&mut app, &[Char('a')]);
    assert!(draw(&mut app, 90, 22).contains("Evidence changed for Port"));
    assert_eq!(other.read("Programme", None).unwrap().revision, 1);
    assert!(other.recall("", None).unwrap().is_empty());
}

#[test]
fn a_linked_passage_can_start_an_editable_rewrite_request_without_an_agent_call() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(
        &mut app.db,
        "Port",
        0,
        "Other paragraph.\n\nLast ferry 22:40.",
        &[],
    );
    app.open_chat();
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    control(&mut app, 'l');
    press(&mut app, &[Enter, Char('e'), Down, Enter]);
    assert!(draw(&mut app, 90, 22).contains("Last ferry 22:40."));
    press(&mut app, &[Tab]);
    app.paste("Use 24-hour time.");
    click_text(&mut app, "Rewrite");
    assert!(app.page == Page::Chat && app.pending.is_none());
    let request = &app.chat.draft.text;
    assert!(request.contains("Port@1") && request.contains("Last ferry 22:40."));
    assert!(!request.contains("Other paragraph.") && request.ends_with("Use 24-hour time."));
    assert_eq!(app.db.conversation(1).unwrap().turns.len(), 1);
    control(&mut app, 'e');
    press(&mut app, &[Enter, Enter]);
    control(&mut app, 'r');
    assert!(app.review.is_some() && app.notice.contains("draft"));
    assert!(app.chat.draft.text.ends_with("Use 24-hour time."));
}

#[test]
fn temporary_edits_keep_the_text_and_credit_without_the_question_or_its_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Friday 21:00.", &[]);
    save(&mut app.db, "Port", 0, "22:40", &[]);
    app.open_chat();
    app.chat.history.temporary = true;
    app.db
        .remember(&mut app.chat.history, programme_edit())
        .unwrap();
    control(&mut app, 'q');
    press(&mut app, &[Char('a')]);
    let mut check = Notes::open(dir.path()).unwrap();
    assert!(check.recall("", None).unwrap().is_empty());
    let note = check.read("Programme", None).unwrap();
    assert_eq!(note.text, "Friday 20:30.");
    let change = note.change.unwrap();
    assert!(change.reason.contains("temporary") && change.opened.is_empty());
    let writer = change.writer.unwrap();
    assert!(writer.get("turn").is_none() && writer.get("pages").is_none());
    assert_eq!(writer["model"], "test-model");
    control(&mut app, 'z');
    press(&mut app, &[Char('a'), Esc]);
    app.reload(Some("Programme")).unwrap();
    press(&mut app, &[Char('3')]);
    assert!(draw(&mut app, 90, 22).contains("test-model"));
}

#[test]
fn edit_the_second_matching_passage_with_unicode_and_windows_line_endings() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let part = "Õhtu 🌙\r\nStart 21:00";
    let original = format!("{part}\r\n\r\n{part}\r\n");
    save(&mut app.db, "Programme", 0, &original, &[]);
    app.open_chat();
    control(&mut app, 'e');
    press(&mut app, &[Enter, Down, Enter]);
    assert!(!app.review.as_ref().unwrap().dirty());
    control(&mut app, 'u');
    app.paste("Start 20:30");
    press(&mut app, &[Enter]);
    app.paste("a");
    assert_eq!(app.db.read("Programme", None).unwrap().revision, 1);
    press(&mut app, &[Char('a')]);
    let expected = format!("{part}\r\n\r\nÕhtu 🌙\r\nStart 20:30\r\n");
    assert_eq!(app.db.read("Programme", None).unwrap().text, expected);
    control(&mut app, 'z');
    press(&mut app, &[Char('a')]);
    assert_eq!(app.db.read("Programme", None).unwrap().text, original);
}

#[cfg(target_os = "macos")]
#[test]
fn passage_edits_keep_cited_history_until_the_historical_citation_is_removed() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "Ferry", 0, "23:10", &[]);
    save(&mut db, "Ferry", 1, "22:40", &[]);
    let history = serde_json::json!({"text":"− 23:10\n+ 22:40","versions":[{"key":"Ferry","revision":1},{"key":"Ferry","revision":2}]});
    let original =
        serde_json::json!({"comparison":history,"model":"earlier writer","written_revision":1});
    let article = "# Timing\nWas 23:10 [[Ferry@1]]. Now 22:40 [[Ferry@2]].";
    db.save_article(
        "Plan",
        0,
        article.into(),
        &[("Ferry", 2)],
        vec![],
        &original,
    )
    .unwrap();
    let mut chat = notes::Conversation::default();
    let edit = |db: &mut Notes, chat: &mut notes::Conversation, before: &str, after: &str| {
        let current = db.read("Plan", None).unwrap();
        let proposal = notes::Proposal {
            key: "Plan".into(),
            base: current.revision,
            offset: current.text.find(before).unwrap(),
            before: before.into(),
            after: after.into(),
            reason: "Clarify".into(),
        };
        db.apply_passage(chat, &proposal, None).unwrap()
    };
    assert_eq!(edit(&mut db, &mut chat, "Timing", "Sailing"), 2);
    let mut reader = Notes::open(dir.path()).unwrap();
    let updated = reader.read("Plan", None).unwrap();
    assert_eq!(serde_json::json!(updated.comparison), history);
    assert!(updated.citations().any(|entry| entry == ("Ferry", 1)));
    assert!(updated.provenance.unwrap().get("model").is_none());
    assert!(
        serde_json::json!(chat.last_change)
            .get("comparison")
            .is_none()
    );
    let (_, mut scope) =
        crate::knowledge::Article::prepare(&mut reader, "Plan", &["Ferry".into()], "Recheck", None)
            .unwrap();
    let result = reader.library_tool(&mut scope, "read", &serde_json::json!({"keys":["Ferry"]}));
    assert_eq!(result["notes"][0]["comparison"], history);
    assert_eq!(edit(&mut db, &mut chat, "Was 23:10 [[Ferry@1]]. ", ""), 3);
    assert!(reader.read("Plan", None).unwrap().comparison.is_none());
    db.undo_passage(&mut chat).unwrap();
    assert_eq!(
        serde_json::json!(reader.read("Plan", None).unwrap().comparison),
        history
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_local_passage_edit_keeps_the_article_sources_and_undo_restores_the_original_writer() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "22:40", &[]);
    let provenance = serde_json::json!({"model":"sample","written_revision":1});
    app.db
        .save_article(
            "Plan",
            0,
            "Ferry 22:40 [[Port@1]]".into(),
            &[("Port", 1)],
            vec![("Port".into(), 2)],
            &provenance,
        )
        .unwrap();
    app.open_chat();
    app.chat.history.scope = notes::ChatScope::Notes(vec!["Plan".into()]);
    control(&mut app, 'e');
    press(&mut app, &[Enter, Enter, Home]);
    app.paste("Last ");
    press(&mut app, &[Enter, Char('a')]);
    let mut other = Notes::open(dir.path()).unwrap();
    let note = other.read("Plan", None).unwrap();
    assert!(note.is_article && note.provenance.is_none());
    assert_eq!(note.text, "Last Ferry 22:40 [[Port@1]]");
    assert_eq!(note.inputs[0].pages, [2]);
    assert!(note.change.unwrap().writer.is_none());
    control(&mut app, 'z');
    press(&mut app, &[Char('a')]);
    let restored = other.read("Plan", None).unwrap();
    assert_eq!(restored.provenance.unwrap(), provenance);
    assert_eq!(restored.inputs[0].pages, [2]);
    assert!(restored.change.unwrap().undo);
}

#[test]
fn the_edit_picker_prioritizes_opened_documents_and_excludes_originals_and_out_of_scope_notes() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "A private note", 0, "no", &[]);
    save(&mut app.db, "Other", 0, "yes", &[]);
    save(&mut app.db, "Port", 0, "Ferry at 22:40.", &[]);
    app.db
        .edit(
            "Mail",
            0,
            Edit::Save {
                body: "Extracted".into(),
                file: Some(notes::Import {
                    path: "mail.eml".into(),
                    original: Some(b"Subject: Test".to_vec()),
                }),
            },
            &[],
        )
        .unwrap();
    app.db
        .save_pdf(
            "Scan",
            0,
            "Page".into(),
            None,
            &[("Mail", 1)],
            notes::Pdf {
                attachment: Some(1),
                pages: 1,
                automatic: true,
            },
        )
        .unwrap();
    app.open_chat();
    app.chat.history.scope = notes::ChatScope::Notes(vec![
        "Mail".into(),
        "Other".into(),
        "Scan".into(),
        "Port".into(),
    ]);
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    control(&mut app, 'e');
    assert_eq!(app.picker.take().unwrap().keys(), ["Port", "Other"]);
    for key in ["Mail", "Scan", "A private note"] {
        app.choose_passage(key.into(), Some(1)).unwrap();
        assert!(app.picker.is_none() && app.review.is_none());
    }
    app.chat.history.scope = notes::ChatScope::Notes(vec!["Mail".into(), "Scan".into()]);
    control(&mut app, 'e');
    assert!(app.picker.is_none() && app.notice.contains("editable"));
}

#[test]
fn unchanged_lines_do_not_get_deletion_or_insertion_markers_in_review() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let text = "Õhtu 🌙\nFriday at 21:00 · The Breakwater\nNo trailers.";
    save(&mut app.db, "Programme", 0, text, &[]);
    app.open_chat();
    control(&mut app, 'e');
    press(&mut app, &[Enter, Enter, Up]);
    control(&mut app, 'a');
    control(&mut app, 'k');
    app.paste("Friday at 20:30 · The Breakwater");
    press(&mut app, &[Enter]);
    let screen = draw(&mut app, 90, 22);
    assert!(screen.contains("− Friday at 21:00") && screen.contains("+ Friday at 20:30"));
    assert_eq!(screen.matches("No trailers.").count(), 2);
    assert!(!screen.contains("− Õhtu") && !screen.contains("+ No trailers."));
}

#[test]
fn the_passage_filter_places_the_caret_at_the_first_literal_match() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    let original = format!(
        "İstanbul 🌙 at 21:00 · The Breakwater\n{}",
        "No trailers. ".repeat(9)
    );
    save(&mut app.db, "Programme", 0, &original, &[]);
    app.open_chat();
    control(&mut app, 'e');
    press(&mut app, &[Enter]);
    app.paste("21:00");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("21:00"));
    press(&mut app, &[Backspace; 5]);
    app.paste("20:30");
    press(&mut app, &[Enter, Char('a')]);
    assert_eq!(
        app.db.read("Programme", None).unwrap().text,
        original.replace("21:00", "20:30")
    );
}

#[test]
fn track_work_with_clicks_then_record_proof_and_reopen_while_preserving_the_question() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Friday at 20:30", &[]);
    save(
        &mut app.db,
        "Receipt",
        0,
        "Print shop received [[Programme@1]].",
        &[],
    );
    app.reload(None).unwrap();
    app.open_chat();
    app.paste("What did we decide?");
    click_text(&mut app, "My work");
    assert!(draw(&mut app, 90, 22).contains("Nothing outstanding"));
    click_text(&mut app, "Add");
    app.paste("Send the programme");
    click_text(&mut app, "Waiting on");
    app.paste("Lina");
    click_text(&mut app, "Tomorrow");
    click_text(&mut app, "Choose document");
    app.paste("Programme");
    press(&mut app, &[Enter]);
    click_text(&mut app, "Save");
    let mut other = Notes::open(dir.path()).unwrap();
    let record = other.work_list().unwrap().remove(0);
    assert_eq!(record.work.waiting_for.as_deref(), Some("Lina"));
    assert_eq!(record.work.document.as_deref(), Some("Programme"));
    assert_eq!(record.work.by.unwrap(), other.local_date(1).unwrap());
    assert!(draw(&mut app, 90, 22).contains("Lina"));
    click_text(&mut app, "Record done");
    click_text(&mut app, "Choose evidence");
    app.paste("Receipt");
    press(&mut app, &[Enter]);
    click_text(&mut app, "View evidence");
    assert!(draw(&mut app, 90, 22).contains("Print shop received"));
    press(&mut app, &[Esc]);
    click_text(&mut app, "Save");
    assert!(!other.work_record(&record.key).unwrap().outstanding());
    assert_eq!(other.read("Programme", None).unwrap().revision, 1);
    click_text(&mut app, "History");
    assert!(draw(&mut app, 90, 22).contains("Lina"));
    press(&mut app, &[Esc]);
    click_text(&mut app, "Reopen");
    app.paste("A correction is coming.");
    click_text(&mut app, "Save");
    assert!(other.work_record(&record.key).unwrap().outstanding());
    press(&mut app, &[F(2)]);
    assert_eq!(app.chat.draft.text, "What did we decide?");
    assert!(draw(&mut app, 90, 22).contains("Follow up") || draw(&mut app, 90, 22).contains("Ask"));
}

#[test]
fn small_work_view_supports_keyboard_only_creation_and_protects_late_edits() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Check the draft");
    assert!(draw(&mut app, 42, 10).contains("Check the draft"));
    control(&mut app, 's');
    assert!(draw(&mut app, 42, 10).contains("Check the draft"));
    let mut other = Notes::open(dir.path()).unwrap();
    let mut entry = other.work_list().unwrap().remove(0);
    press(&mut app, &[Char('e')]);
    control(&mut app, 'u');
    app.paste("Local change");
    entry.work.step = "Later change".into();
    other.record_work(&entry.key, 1, &entry.work, None).unwrap();
    let _ = app.handle(KeyEvent::new(Char('s'), KeyModifiers::CONTROL), 42);
    assert!(draw(&mut app, 42, 10).contains("Local change"));
    assert_eq!(
        other.work_record(&entry.key).unwrap().work.step,
        "Later change"
    );
    press(&mut app, &[Esc, Esc]);
    assert!(draw(&mut app, 42, 10).contains("Later change"));
}

#[test]
fn a_suggested_task_is_a_draft_until_saved_and_can_be_reopened_from_chat() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Friday", &[]);
    app.open_chat();
    let turn=serde_json::from_value(serde_json::json!({
        "question":"Track this for Lina.","answer":"Ready for review.",
        "agent":"codex","model":"test","effort":"low",
        "opened":[{"key":"Programme","revision":1}],
        "task":{"step":"Send the programme","by":"2026-12-25","document":"Programme","waiting_for":"Lina"}
    })).unwrap();
    app.db.remember(&mut app.chat.history, turn).unwrap();
    app.paste("What else?");
    click_text(&mut app, "Review task");
    let form = draw(&mut app, 90, 22);
    assert!(form.contains("Send the programme") && form.contains("Lina"));
    press(&mut app, &[Esc]);
    assert!(app.page == Page::Chat && !app.in_work() && app.db.work_list().unwrap().is_empty());
    control(&mut app, 'q');
    press(&mut app, &[Tab]);
    control(&mut app, 'u');
    app.paste("Mira");
    save(&mut app.db, "Programme", 1, "Saturday", &[]);
    click_text(&mut app, "Save");
    let conflict = draw(&mut app, 90, 22);
    assert!(conflict.contains("Document changed") && conflict.contains("Mira"));
    assert!(app.db.work_list().unwrap().is_empty());
    click_text(&mut app, "Programme v1");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 90, 22).contains("Programme v2"));
    click_text(&mut app, "Save");
    assert_eq!(app.chat.draft.text, "What else?");
    assert!(!app.in_work());
    let mut app = App::open(dir.path()).unwrap();
    app.resume_chat(1, None).unwrap();
    click_text(&mut app, "View task");
    assert!(draw(&mut app, 90, 22).contains("Waiting on Mira"));
    assert_eq!(app.db.work_list().unwrap().len(), 1);
}

#[test]
fn waiting_groups_follow_due_order_and_refresh_the_selected_person_after_a_reassignment() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    let mut writer = Notes::open(dir.path()).unwrap();
    let mut run = |args: &[&str]| {
        notes::work::run(
            &mut writer,
            &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        )
        .unwrap()
    };
    run(&["add", "B", "Call back", "--waiting", "Bea"]);
    run(&[
        "add",
        "A",
        "Same person",
        "--waiting",
        "ada",
        "--by",
        "2027-01-03",
    ]);
    run(&[
        "add",
        "C",
        "Confirm trip",
        "--waiting",
        "Ada",
        "--by",
        "2027-01-01",
    ]);
    press(&mut app, &[F(2), Tab, Tab]);
    let ordered = |app: &App| {
        app.work
            .visible()
            .iter()
            .map(|&i| app.work.items[i].key.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ordered(&app), ["C", "A", "B"]);
    press(&mut app, &[Down]);
    run(&["edit", "A", "1", "New person", "--waiting", "Yu"]);
    assert!(app.check_work());
    assert_eq!(ordered(&app), ["C", "B", "A"]);
    assert_eq!(app.work.current().unwrap().key, "A");
    run(&["edit", "A", "2", "I will call"]);
    assert!(app.check_work());
    assert_eq!(app.work.current().unwrap().key, "A");
    assert_eq!(app.work.filter, 0);
    let updated = draw(&mut app, 90, 22);
    assert!(
        updated.contains("Mine 1") && updated.contains("Waiting 2"),
        "{updated}"
    );
    press(&mut app, &[Char('n')]);
    save(&mut writer, "Work-4", 0, "A similarly named note", &[]);
    app.paste("Proofread");
    control(&mut app, 's');
    assert_eq!(
        writer.read("Work-4", None).unwrap().text,
        "A similarly named note"
    );
    assert_eq!(writer.work_record("Work-5").unwrap().work.step, "Proofread");
}

#[test]
fn wide_work_view_wraps_titles_and_returns_to_the_draft_in_one_click() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    app.paste("Where were we?");
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Send the final programme to the printer");
    control(&mut app, 's');
    let view = draw(&mut app, 90, 22);
    assert!(!view.contains('…'), "{view}");
    click_text(&mut app, "Send the final");
    click_text(&mut app, "Back");
    assert!(!app.in_work());
    assert_eq!(app.chat.draft.text, "Where were we?");
}

#[test]
fn corrected_receipt_surfaces_while_reading_and_both_versions_remain_reachable() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Friday at nine", &[]);
    save(&mut app.db, "Receipt", 0, "Delivery accepted", &[]);
    let run = |db: &mut Notes, args: &[&str]| {
        notes::work::run(db, &args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
    };
    run(
        &mut app.db,
        &[
            "add",
            "Printer",
            "Send programme",
            "--document",
            "Programme",
        ],
    );
    run(
        &mut app.db,
        &[
            "done",
            "Printer",
            "1",
            "--version",
            "1",
            "--evidence",
            "Receipt",
            "1",
        ],
    );
    app.open_chat();
    app.paste("Check the printer");
    app.open_work(Some("Printer".into())).unwrap();
    assert!(draw(&mut app, 90, 22).contains("Done"));
    assert!(!app.check_work());
    let mut other = Notes::open(dir.path()).unwrap();
    save(
        &mut other,
        "Receipt",
        1,
        "Correction. No upload arrived.",
        &[],
    );
    assert!(app.check_work());
    assert_eq!(app.work.filter, 0);
    assert!(draw(&mut app, 90, 22).contains("Check evidence"));
    click_text(&mut app, "Compare");
    let list = draw(&mut app, 90, 22);
    assert!(list.contains("Latest") && list.contains("Recorded"));
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 90, 22).contains("No upload arrived"));
    click_text(&mut app, "Back to My work");
    click_text(&mut app, "Evidence   Receipt v1");
    assert!(draw(&mut app, 90, 22).contains("Delivery accepted"));
    press(&mut app, &[Esc, Char('r'), Enter, Char('h')]);
    click_text(&mut app, "Evidence   Receipt v1");
    assert!(draw(&mut app, 90, 22).contains("Delivery accepted"));
    press(&mut app, &[Esc, Char('l')]);
    app.paste("Receipt");
    press(&mut app, &[Down, Enter]);
    assert!(draw(&mut app, 90, 22).contains("Delivery accepted"));
    press(&mut app, &[Esc, Esc, Esc]);
    assert!(!app.in_work());
    assert_eq!(app.chat.draft.text, "Check the printer");
}

#[test]
fn an_older_version_is_an_explicit_choice_and_the_form_guards_the_current_document() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Report", 0, "First", &[]);
    save(&mut app.db, "Report", 1, "Second", &[]);
    app.open_chat();
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Hand over report");
    press(&mut app, &[BackTab, Enter, Enter]);
    control(&mut app, 's');
    press(&mut app, &[Char('d')]);
    app.paste("Signed by Lina");
    press(&mut app, &[BackTab, Enter, Down, Enter]);
    assert!(draw(&mut app, 42, 10).contains("Older version"));
    control(&mut app, 'o');
    assert!(draw(&mut app, 90, 22).contains("First"));
    press(&mut app, &[Esc]);
    let mut other = Notes::open(dir.path()).unwrap();
    save(&mut other, "Report", 2, "Third", &[]);
    assert!(!app.check_work());
    control(&mut app, 's');
    assert!(draw(&mut app, 90, 22).contains("Changed elsewhere"));
    assert_eq!(other.work_record("Work-1").unwrap().revision, 1);
    press(&mut app, &[Esc, Esc, Char('d')]);
    app.paste("Signed by Lina");
    press(&mut app, &[BackTab, Enter, End, Enter]);
    control(&mut app, 's');
    let task = other.work_record("Work-1").unwrap();
    assert!(task.outstanding());
    assert_eq!(task.work.completion.unwrap().version, Some(1));
    assert!(draw(&mut app, 90, 22).contains("now v3"));
}

#[test]
fn choose_receipts_by_subject_or_sender_and_never_switch_the_preview_after_selection() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(
        &mut app.db,
        "outlook-7fa3",
        0,
        "Subject: Accepted print job\nFrom: Keiko <desk@example.invalid>\n\nReceived version two.",
        &[],
    );
    save(
        &mut app.db,
        "outlook-02ab",
        0,
        "Subject: Draft received\nFrom: Mira <assistant@example.invalid>",
        &[],
    );
    app.open_chat();
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Send the programme");
    press(&mut app, &[Enter, Char('d'), Tab, Tab, Enter]);
    app.paste("Keiko");
    let list = draw(&mut app, 90, 22);
    assert!(list.contains("Accepted print job") && !list.contains("Draft received"));
    let mut other = Notes::open(dir.path()).unwrap();
    save(
        &mut other,
        "outlook-7fa3",
        1,
        "Correction. Nothing received.",
        &[],
    );
    press(&mut app, &[Enter]);
    control(&mut app, 'l');
    assert!(draw(&mut app, 90, 22).contains("Received version two"));
    press(&mut app, &[Esc]);
    control(&mut app, 's');
    assert!(draw(&mut app, 90, 22).contains("Choose evidence again"));
    assert!(other.work_record("Work-1").unwrap().outstanding());
}

#[test]
fn track_from_a_citation_keep_related_tasks_together_and_return_to_the_same_conversation() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Keep this open", &[]);
    save(&mut app.db, "Schedule", 0, "No related work", &[]);
    app.open_chat();
    app.paste("What did we decide?");
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Unrelated");
    press(&mut app, &[Enter, F(2)]);
    let visit = app.opened_link("Programme", 1).unwrap();
    app.follow(visit).unwrap();
    click_text(&mut app, "Tasks");
    let new = draw(&mut app, 90, 22);
    assert!(new.contains("New task") && new.contains("Programme v1"));
    app.paste("Send to cinema");
    click_text(&mut app, "Save");
    let related = draw(&mut app, 90, 22);
    assert!(related.contains("Send to cinema") && !related.contains("Unrelated"));
    click_text(&mut app, "Back");
    assert!(app.page == Page::Linked);
    assert_eq!(app.reader_revision(), Some(("Programme".into(), 1)));
    press(&mut app, &[Char('T')]);
    assert!(draw(&mut app, 90, 22).contains("Send to cinema"));
    click_text(&mut app, "Add");
    app.paste("Request credit");
    click_text(&mut app, "Save");
    assert_eq!(app.work.visible().len(), 2);
    click_text(&mut app, "View document");
    press(&mut app, &[Char('1')]);
    assert!(app.in_work());
    press(&mut app, &[F(2), Esc]);
    assert!(app.page == Page::Chat);
    assert_eq!(app.chat.draft.text, "What did we decide?");
    press(&mut app, &[F(2)]);
    assert_eq!(app.work.visible().len(), 3);
}

#[test]
fn compare_finds_the_changed_email_behind_a_summary_even_if_its_text_has_no_link() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Receipt", 0, "Arrived", &[]);
    save(&mut app.db, "Summary", 0, "Confirmed", &[("Receipt", 1)]);
    app.open_chat();
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Check delivery");
    press(&mut app, &[Enter, Char('d'), Tab, Tab, Enter]);
    app.paste("Summary");
    press(&mut app, &[Enter]);
    control(&mut app, 's');
    save(
        &mut app.db,
        "Receipt",
        1,
        "Correction from the print shop",
        &[],
    );
    assert!(app.check_work());
    click_text(&mut app, "Compare");
    app.paste("Receipt");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 90, 22).contains("Correction from the print shop"));
    press(&mut app, &[Esc, Char('l')]);
    app.paste("Receipt");
    press(&mut app, &[Down, Enter]);
    assert!(draw(&mut app, 90, 22).contains("Arrived"));
}

#[test]
fn long_tasks_show_the_whole_draft_and_the_owner_can_clear_a_name_with_a_click() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    click_text(&mut app, "Track a task");
    let title = "Send the complete programme with revised credits, the latest departure and the movie time to North Pier Cinema";
    app.paste(title);
    let view = draw(&mut app, 90, 22);
    assert!(view.contains("Send the complete") && view.contains("North Pier Cinema"));
    click_text(&mut app, "Waiting on");
    app.paste("Chris");
    click_text(&mut app, "Clear");
    click_text(&mut app, "Save");
    let row = app.db.work_record("Work-1").unwrap();
    assert!(row.work.waiting_for.is_none());
    assert_eq!(row.work.step, title);
}

#[test]
fn a_temporary_chat_can_save_a_task_without_storing_the_request_or_its_origin() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    control(&mut app, 't');
    assert!(app.chat.history.temporary);
    let turn = serde_json::from_value(serde_json::json!({
        "question":"Private question about Oslo.","answer":"Proposed.",
        "agent":"codex","model":"test","effort":"low",
        "task":{"step":"Confirm the screening","waiting_for":"Lina"}
    }))
    .unwrap();
    app.db.remember(&mut app.chat.history, turn).unwrap();
    click_text(&mut app, "Review task");
    assert!(draw(&mut app, 42, 10).contains("Saves to library"));
    click_text(&mut app, "Save");
    assert!(draw(&mut app, 90, 22).contains("Waiting on Lina"));
    click_text(&mut app, "View task");
    assert!(app.in_work() && app.work.form.is_none());
    let mut app = library(dir.path());
    assert!(app.db.recall("", None).unwrap().is_empty());
    assert_eq!(app.db.work_list().unwrap().len(), 1);
    let row = app.db.work_record("Work-1").unwrap();
    assert!(row.work.suggested_in.is_none());
    assert!(app.db.search("Oslo").unwrap().is_empty());
    assert!(
        app.db
            .read("Work-1", None)
            .unwrap()
            .text
            .contains("Confirm the screening")
    );
}

#[test]
fn a_busy_catch_up_jumps_to_new_notes_and_finds_a_frozen_change_without_losing_a_question() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Port", 0, "Friday 23:10", &[]);
    app.open_chat();
    press(&mut app, &[F(3), F(4), Esc]);
    save(&mut app.db, "Port", 1, "Friday 22:40", &[]);
    for i in 0..50 {
        save(
            &mut app.db,
            &format!("Capture {i}"),
            0,
            &format!("Sailing code X-{i:03}"),
            &[],
        );
    }
    app.paste("What did we decide?");
    click_text(&mut app, "Catch up");
    let screen = draw(&mut app, 90, 22);
    assert!(
        screen.contains("Port") && screen.contains("22:40"),
        "{screen}"
    );
    click_text(&mut app, "50 new notes");
    assert_eq!(app.chat.catchup.as_ref().unwrap().index, 1);
    click_text(&mut app, "Find");
    app.paste("X-017");
    save(&mut app.db, "Capture 17", 1, "Replacement", &[]);
    press(&mut app, &[Enter]);
    let detail = draw(&mut app, 90, 22);
    assert!(
        detail.contains("Sailing code X-017") && !detail.contains("Replacement"),
        "{detail}"
    );
    assert_eq!(app.chat.draft.text, "What did we decide?");
    press(&mut app, &[Esc, F(7), Esc, F(8)]);
    assert_eq!(app.chat.catchup.as_ref().unwrap().index, 0);
    assert!(draw(&mut app, 42, 10).contains("Find"));
    press(&mut app, &[F(4)]);
    let next = &app.chat.catchup.as_ref().unwrap().report.items;
    assert_eq!(next.len(), 1);
    assert_eq!(next[0].revision, 2);
}

#[test]
fn catch_up_shows_the_exact_edit_preserves_a_draft_and_marks_only_the_displayed_batch() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "Programme", 0, "Friday at 21:00.", &[]);
    let mut app = App::open(dir.path()).unwrap();
    click_text(&mut app, "What changed since I last checked?");
    click_text(&mut app, "Mark reviewed");
    assert!(draw(&mut app, 90, 22).contains("You're caught up"));
    press(&mut app, &[Esc]);
    save(&mut db, "Programme", 1, "Friday at 20:30.", &[]);
    assert!(app.check_work());
    app.paste("What did Mira say?");
    click_text(&mut app, "Catch up");
    click_text(&mut app, "Programme");
    let screen = draw(&mut app, 90, 22);
    assert!(screen.contains("− Friday at 21:00."));
    assert!(screen.contains("+ Friday at 20:30."));
    save(&mut db, "Programme", 2, "Friday at 20:45.", &[]);
    assert!(app.check_work());
    click_text(&mut app, "Open v2");
    assert_eq!(app.reader_revision(), Some(("Programme".to_string(), 2)));
    click_text(&mut app, "Back to Catch up");
    click_text(&mut app, "Before v1");
    assert_eq!(app.reader_revision(), Some(("Programme".to_string(), 1)));
    press(&mut app, &[Esc, Esc]);
    assert!(draw(&mut app, 90, 22).contains("Refresh"));
    click_text(&mut app, "Mark reviewed");
    click_text(&mut app, "Programme");
    let screen = draw(&mut app, 90, 22);
    assert!(screen.contains("− Friday at 20:30."));
    assert!(screen.contains("+ Friday at 20:45."));
    app.paste(" And why?");
    press(&mut app, &[Esc, Esc]);
    assert_eq!(app.chat.draft.text, "What did Mira say? And why?");
    assert!(app.pending.is_none());
    assert_eq!(
        db.catch_up(notes::catchup::Period::New)
            .unwrap()
            .items
            .len(),
        1
    );
}

#[test]
fn compact_catch_up_works_by_keyboard_and_cannot_clear_a_different_scope() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    for i in 0..15 {
        save(&mut app.db, &format!("Agenda-{i}"), 0, "Agenda text", &[]);
    }
    app.open_chat();
    press(&mut app, &[F(3), End]);
    assert!(draw(&mut app, 42, 10).contains("Agenda-0"));
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("Open v1"));
    press(&mut app, &[Esc, Right]);
    let today = draw(&mut app, 42, 10);
    assert!(today.contains("Today"));
    assert!(!today.contains("Mark reviewed"));
    press(&mut app, &[F(4), Right]);
    assert!(draw(&mut app, 42, 10).contains("Yesterday"));
    press(&mut app, &[Left, Left, F(4)]);
    assert!(draw(&mut app, 42, 10).contains("You're caught up"));
    press(&mut app, &[F(6), Esc]);
    app.set_scope(notes::ChatScope::Notes(vec!["Agenda-0".into()]));
    press(&mut app, &[F(3)]);
    let screen = draw(&mut app, 90, 22);
    assert!(!screen.contains("Agenda-14"));
    assert!(!screen.contains("Mark reviewed"));
    assert_eq!(
        app.db
            .catch_up(notes::catchup::Period::New)
            .unwrap()
            .items
            .len(),
        15
    );
}

#[test]
fn catch_up_lets_me_inspect_an_intermediate_save_even_after_a_restore() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Schedule", 0, "Original start", &[]);
    save(
        &mut app.db,
        "Brief",
        0,
        "Working from the schedule",
        &[("Schedule", 1)],
    );
    app.open_chat();
    press(&mut app, &[F(3), F(4), Esc]);
    save(&mut app.db, "Schedule", 1, "Provisional time", &[]);
    save(&mut app.db, "Schedule", 2, "Original start", &[]);
    press(&mut app, &[F(3)]);
    click_text(&mut app, "Check sources");
    assert!(!draw(&mut app, 90, 22).contains("My work"));
    press(&mut app, &[Esc]);
    click_text(&mut app, "Schedule");
    assert!(draw(&mut app, 90, 22).contains("No visible text changes"));
    save(&mut app.db, "Schedule", 3, "Later update", &[]);
    click_text(&mut app, "All saves");
    let list = draw(&mut app, 90, 22);
    assert!(list.contains("v2") && !list.contains("v4"));
    press(&mut app, &[End, Enter]);
    assert_eq!(app.reader_note().unwrap().text, "Provisional time");
    press(&mut app, &[Esc]);
    assert!(draw(&mut app, 90, 22).contains("Before v1"));
    assert!(app.chat.history.turns.is_empty());
    assert!(app.marked.is_empty());
}

#[test]
#[cfg(target_os = "macos")]
fn a_catch_up_question_can_refer_to_the_visible_change_without_sending_the_old_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Programme", 0, "Wording that was removed", &[]);
    app.open_chat();
    press(&mut app, &[F(3), F(4), Esc]);
    save(&mut app.db, "Programme", 1, "Current programme text", &[]);
    press(&mut app, &[F(3), Enter]);
    assert!(draw(&mut app, 90, 22).contains("Ask about Programme"));
    let prompt = app.chat.turn_prompt("Why does this matter?");
    assert!(
        prompt.contains("\"displayed_revision\":2") && prompt.contains("\"key\":\"Programme\"")
    );
    assert!(
        !prompt.contains("Wording that was removed") && !prompt.contains("Current programme text")
    );
    press(&mut app, &[Esc, Right]);
    let prompt = app.chat.turn_prompt("What was saved here?");
    assert!(prompt.contains("local saves on") && prompt.contains("Programme"));
    app.paste("What changed?");
    app.set_scope(notes::ChatScope::Notes(vec!["Other".into()]));
    let prompt = app.chat.turn_prompt(&app.chat.draft.text);
    assert!(!prompt.contains("Programme") && !prompt.contains("local saves on"));
    assert!(prompt.contains("What changed?"));
}

#[test]
fn another_window_reviewing_the_changes_never_marks_a_later_arrival_for_me() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(&mut app.db, "Receipt", 0, "Approved", &[]);
    app.open_chat();
    press(&mut app, &[F(3)]);
    let mut other = Notes::open(dir.path()).unwrap();
    other
        .mark_reviewed(
            other
                .catch_up(notes::catchup::Period::New)
                .unwrap()
                .mark
                .as_ref()
                .unwrap(),
        )
        .unwrap();
    save(&mut other, "Receipt", 1, "Correction", &[]);
    app.paste("Why?");
    assert!(app.check_work());
    let err = app.handle(KeyEvent::from(F(4)), 90).unwrap_err();
    assert_eq!(err.0, 3);
    press(&mut app, &[F(5)]);
    assert!(draw(&mut app, 90, 22).contains("Correction"));
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "Why?");
    assert!(other.catch_up(notes::catchup::Period::New).unwrap().items[0].previous == Some(1));
}

#[test]
fn quoting_a_change_is_an_explicit_editable_draft_and_never_opens_or_sends_another_version() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    save(
        &mut app.db,
        "Programme",
        0,
        "Private unrelated paragraph\n\nFriday at 21:00.",
        &[],
    );
    app.open_chat();
    press(&mut app, &[F(3), F(4), Esc]);
    save(
        &mut app.db,
        "Programme",
        1,
        "Private unrelated paragraph\n\nFriday at 20:30.",
        &[],
    );
    press(&mut app, &[F(3), Enter]);
    app.paste("What changed?");
    save(&mut app.db, "Programme", 2, "Later version", &[]);
    click_text(&mut app, "Quote change");
    assert!(app.chat.draft.text.starts_with("What changed?\n> "));
    assert!(app.chat.draft.text.contains("− Friday at 21:00."));
    assert!(app.chat.draft.text.contains("+ Friday at 20:30."));
    assert!(
        !app.chat.draft.text.contains("unrelated")
            && !app.chat.draft.text.contains("Later version")
    );
    press(&mut app, &[Down, End]);
    click_text(&mut app, "Remove quote");
    app.paste(" Why?");
    assert_eq!(app.chat.draft.text, "What changed? Why?");
    press(&mut app, &[F(10), Esc, Esc]);
    assert!(app.chat.draft.text.contains("21:00"));
    assert!(app.chat.history.turns.is_empty() && app.pending.is_none());
    assert_eq!(
        app.db.catch_up(notes::catchup::Period::New).unwrap().items[0].saves,
        2
    );
}

#[test]
fn build_edit_and_forget_a_project_from_the_question_without_losing_a_draft() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = library(dir.path());
    for key in ["Desk", "Permit", "Personal"] {
        save(&mut app.db, key, 0, "Demo", &[]);
    }
    app.open_chat();
    app.paste("What changed?");
    click_text(&mut app, "Library ▾");
    click_text(&mut app, "New project");
    click_text(&mut app, "Desk");
    click_text(&mut app, "Permit");
    assert!(draw(&mut app, 42, 10).contains("2 selected"));
    click_text(&mut app, "Next");
    app.paste("Pier");
    click_text(&mut app, "Save and open");
    assert_eq!(app.chat.scope(), "Pier");
    assert!(app.chat.history.allows("Permit") && !app.chat.history.allows("Personal"));
    assert_eq!(app.chat.draft.text, "What changed?");
    assert!(app.marked.is_empty());
    assert!(app.db.recall("", None).unwrap().is_empty());
    assert!(draw(&mut app, 42, 10).contains("Pier"));
    control(&mut app, 'o');
    click_text(&mut app, "Edit project");
    click_text(&mut app, "Permit");
    press(&mut app, &[Esc]);
    assert!(app.chat.history.allows("Permit"));
    assert_eq!(app.db.project("Pier").unwrap().keys.len(), 2);
    control(&mut app, 't');
    control(&mut app, 'o');
    click_text(&mut app, "Edit project");
    click_text(&mut app, "Permit");
    click_text(&mut app, "Save");
    assert!(!app.chat.history.allows("Permit"));
    assert!(app.chat.history.temporary);
    drop(app);
    let mut app = App::open(dir.path()).unwrap();
    control(&mut app, 'o');
    app.paste("Pier");
    press(&mut app, &[Enter]);
    assert_eq!(app.chat.scope(), "Pier");
    assert_eq!(app.db.project("Pier").unwrap().keys, ["Desk"]);
    control(&mut app, 'o');
    click_text(&mut app, "View notes in this chat");
    let menu = draw(&mut app, 42, 10);
    assert!(menu.contains("Desk") && !menu.contains("Personal"));
    click_text(&mut app, "Esc Back");
    assert!(app.picker.is_none());
    control(&mut app, 'o');
    click_text(&mut app, "Forget project");
    click_text(&mut app, "Keep notes");
    assert!(app.db.projects().unwrap().is_empty());
    assert!(app.chat.history.allows("Desk") && !app.chat.history.allows("Personal"));
    assert_eq!(app.db.keys().unwrap().len(), 3);
}
