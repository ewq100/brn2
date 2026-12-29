use super::*;

#[test]
fn edit_a_passage_from_chat_review_apply_and_undo_without_losing_the_draft() {
    let (dir, mut app) = in_library();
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
    assert_eq!(app.keys.first().map(String::as_str), Some("Programme"));
    assert_eq!(app.note.as_ref().unwrap().revision, 2);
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

#[test]
fn a_reviewed_suggestion_links_to_the_saved_revision_after_restart_and_undo_checks_for_changes() {
    let (dir, mut app) = in_library();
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
    let (dir, mut app) = in_library();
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
    assert!(other.recall(&[], None).unwrap().is_empty());
}

#[test]
fn a_linked_passage_can_start_an_editable_rewrite_request_without_an_agent_call() {
    let (_dir, mut app) = in_library();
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
    let (dir, mut app) = in_library();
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
    assert!(check.recall(&[], None).unwrap().is_empty());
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
    let (_dir, mut app) = in_library();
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
    assert!(updated.citation_issues.is_empty());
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
    let (dir, mut app) = in_library();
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
    assert!(note.is_article && note.provenance.unwrap().get("model").is_none());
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
