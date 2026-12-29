use super::*;

#[test]
fn track_work_with_clicks_then_record_proof_and_reopen_while_preserving_the_question() {
    let (dir, mut app) = in_library();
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
    let (dir, mut app) = fresh();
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
    let (dir, mut app) = in_library();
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
    let (dir, mut app) = fresh();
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
    let (_dir, mut app) = fresh();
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
    let (dir, mut app) = in_library();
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
    let (dir, mut app) = in_library();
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
    let screen = draw(&mut app, 90, 22);
    assert!(
        screen.contains("Document changed") && screen.contains("v3"),
        "{screen}"
    );
    assert_eq!(other.work_record("Work-1").unwrap().revision, 1);
    press(&mut app, &[End, Enter]);
    assert!(draw(&mut app, 90, 22).contains("Signed by Lina"));
    control(&mut app, 's');
    let task = other.work_record("Work-1").unwrap();
    assert!(task.outstanding());
    assert_eq!(task.work.completion.unwrap().version, Some(1));
    assert!(draw(&mut app, 90, 22).contains("now v3"));
}

#[test]
fn choose_receipts_by_subject_or_sender_and_never_switch_the_preview_after_selection() {
    let (dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = fresh();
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
    let (dir, mut app) = fresh();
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
    assert!(app.db.recall(&[], None).unwrap().is_empty());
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
fn explicit_confirmation_can_finish_a_simple_task_without_claiming_a_receipt() {
    let (dir, mut app) = fresh();
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Collect tickets");
    press(&mut app, &[Enter, Char('d')]);
    click_at_size(&mut app, "F5 Confirm done", 80, 24);
    let task = Notes::open(dir.path())
        .unwrap()
        .work_record("Work-1")
        .unwrap();
    assert!(!task.outstanding());
    let done = task.work.completion.unwrap();
    assert!(done.evidence.is_none());
    assert_eq!(done.note.as_deref(), Some("Confirmed by owner"));
}

#[test]
fn enter_confirms_a_simple_task_but_still_opens_the_evidence_picker() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Ticket", 0, "Paid", &[]);
    press(&mut app, &[F(2), Char('n')]);
    app.paste("Collect tickets");
    press(&mut app, &[Enter, Char('d'), Tab, Tab, Enter]);
    assert!(app.picker.is_some());
    assert!(app.db.work_record("Work-1").unwrap().outstanding());
    press(&mut app, &[Esc, BackTab, BackTab]);
    assert!(draw(&mut app, 80, 24).contains("Enter confirms done"));
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 80, 24).contains("›Closed 1"));
    let record = Notes::open(dir.path())
        .unwrap()
        .work_record("Work-1")
        .unwrap();
    assert!(!record.outstanding());
    assert!(record.work.completion.unwrap().evidence.is_none());
}
