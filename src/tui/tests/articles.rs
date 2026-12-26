use super::*;

#[test]
#[cfg(target_os = "macos")]
fn update_moves_to_the_outdated_source_first_and_stops_before_a_paid_turn() {
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    let (dir, mut app) = fresh();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    press(&mut app, &[F(1), Down, Enter]);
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
    let (dir, mut app) = in_library();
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
    let (dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Report", 0, "Original", &[]);
    let details = serde_json::json!({
        "app_version":"0.2.0-example", "agent":"codex","model":"test-writer","effort":"high",
        "build_revision":"a1234567bcde",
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
        "a1234567bcde",
        "First writing instruction",
        "Evidence only",
        "Read selected notes",
    ] {
        assert!(details.contains(text), "{text} missing: {details}");
    }
    press(&mut app, &[End, Esc, Char(':')]);
    app.paste("Check facts");
    press(&mut app, &[Enter, F(1), Down, Enter]);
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
        small.contains("Check with kiro") && small.contains("F1"),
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
#[cfg(target_os = "macos")]
fn a_stopped_article_never_saves_a_late_answer() {
    let (_dir, mut app) = in_library();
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
fn review_updates_starts_with_the_first_usable_source_and_returns_to_the_draft() {
    let (_dir, mut app) = fresh();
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
#[cfg(target_os = "macos")]
fn a_later_reply_can_be_inspected_then_added_to_an_article_explicitly() {
    let (dir, mut app) = in_library();
    let mail = |app: &mut App, key: &str, headers: &str| {
        let path = dir.path().join(format!("{key}.eml"));
        std::fs::write(&path,format!(
            "From: Depot <depot@test.invalid>\r\nMessage-ID: <{key}@x>\r\n{headers}\r\n\r\nDispatch."
        )).unwrap();
        crate::inbox::import(&mut app.db, key, &path).unwrap();
    };
    mail(&mut app, "Slip", "");
    app.db
        .save_article(
            "Guide",
            0,
            "Gate A [[Slip@1]]".into(),
            &[("Slip", 1)],
            vec![],
            &serde_json::json!({}),
        )
        .unwrap();
    mail(&mut app, "Update", "In-Reply-To: <Slip@x>");
    for n in 0..15 {
        save(&mut app.db, &format!("A{n}"), 0, "Other", &[]);
    }
    app.reload(Some("Guide")).unwrap();
    assert!(draw(&mut app, 42, 10).contains("Later reply"));
    press(&mut app, &[Char('e'), Home]);
    app.paste("Use ");
    control(&mut app, 's');
    assert!(draw(&mut app, 42, 10).contains("Later reply"));
    click_at_size(&mut app, "Replies", 42, 10);
    click_at_size(&mut app, "Update", 42, 10);
    assert_eq!(app.reader_revision(), Some(("Update".into(), 1)));
    press(&mut app, &[Esc, Char('2'), Char('l')]);
    assert!(draw(&mut app, 42, 10).contains("Reply  Update"));
    press(&mut app, &[Esc, Char('F')]);
    assert!(draw(&mut app, 42, 10).contains("outside this check"));
    press(&mut app, &[Esc, Char('U')]);
    let preview = draw(&mut app, 42, 10);
    assert!(
        preview.contains("1 source") && preview.contains("Later reply"),
        "{preview}"
    );
    click_at_size(&mut app, "Choose sources", 42, 10);
    click_at_size(&mut app, "○ Reply · Update", 42, 10);
    click_at_size(&mut app, "Review", 42, 10);
    let preview = draw(&mut app, 42, 10);
    assert!(
        preview.contains("2 sources") && preview.contains("+ Update@1"),
        "{preview}"
    );
    assert!(app.marked.is_empty() && app.pending.is_none());
    assert_eq!(app.db.read("Guide", None).unwrap().inputs.len(), 1);
}
