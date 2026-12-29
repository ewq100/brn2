use super::*;

#[test]
fn a_busy_catch_up_jumps_to_new_notes_and_finds_a_frozen_change_without_losing_a_question() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Port", 0, "Friday 23:10", &[]);
    app.open_chat();
    press(&mut app, &[F(3), F(11), Esc]);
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
    press(&mut app, &[F(11)]);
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
    let (_dir, mut app) = in_library();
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
    press(&mut app, &[F(11), Right]);
    assert!(draw(&mut app, 42, 10).contains("Yesterday"));
    press(&mut app, &[Left, Left, F(11)]);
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
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Schedule", 0, "Original start", &[]);
    save(
        &mut app.db,
        "Brief",
        0,
        "Working from the schedule",
        &[("Schedule", 1)],
    );
    app.open_chat();
    press(&mut app, &[F(3), F(11), Esc]);
    save(&mut app.db, "Schedule", 1, "Provisional time", &[]);
    save(&mut app.db, "Schedule", 2, "Original start", &[]);
    press(&mut app, &[F(3)]);
    click_text(&mut app, "Check sources");
    draw(&mut app, 90, 22);
    assert!(
        !app.targets
            .iter()
            .any(|(_, target)| matches!(target, view::Target::Catch(catchup::Action::Work)))
    );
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
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Programme", 0, "Wording that was removed", &[]);
    app.open_chat();
    press(&mut app, &[F(3), F(11), Esc]);
    save(&mut app.db, "Programme", 1, "Current programme text", &[]);
    press(&mut app, &[F(3), Enter]);
    assert!(draw(&mut app, 90, 22).contains("Question about Programme"));
    let prompt = app
        .chat
        .turn_prompt("Why does this matter?", &app.db.withdrawn().unwrap());
    assert!(
        prompt.contains("\"displayed_revision\":2") && prompt.contains("\"key\":\"Programme\"")
    );
    assert!(
        !prompt.contains("Wording that was removed") && !prompt.contains("Current programme text")
    );
    press(&mut app, &[Esc, Right]);
    let prompt = app
        .chat
        .turn_prompt("What was saved here?", &app.db.withdrawn().unwrap());
    assert!(prompt.contains("local saves on") && prompt.contains("Programme"));
    app.paste("What changed?");
    app.set_scope(notes::ChatScope::Notes(vec!["Other".into()]));
    let prompt = app
        .chat
        .turn_prompt(&app.chat.draft.text, &app.db.withdrawn().unwrap());
    assert!(!prompt.contains("Programme") && !prompt.contains("local saves on"));
    assert!(prompt.contains("What changed?"));
}

#[test]
fn another_window_reviewing_the_changes_never_marks_a_later_arrival_for_me() {
    let (dir, mut app) = in_library();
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
    let err = app.handle(KeyEvent::from(F(11)), 90).unwrap_err();
    assert_eq!(err.0, 3);
    press(&mut app, &[F(5)]);
    assert!(draw(&mut app, 90, 22).contains("Correction"));
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "Why?");
    assert!(other.catch_up(notes::catchup::Period::New).unwrap().items[0].previous == Some(1));
}

#[test]
fn quoting_a_change_is_an_explicit_editable_draft_and_never_opens_or_sends_another_version() {
    let (_dir, mut app) = in_library();
    save(
        &mut app.db,
        "Programme",
        0,
        "Private unrelated paragraph\n\nFriday at 21:00.",
        &[],
    );
    app.open_chat();
    press(&mut app, &[F(3), F(11), Esc]);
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
fn catch_up_browses_before_resuming_an_existing_question() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    save(&mut app.db, "Pier", 0, "Gate A", &[]);
    app.refresh_home().unwrap();
    app.paste("When?");
    click_at_size(&mut app, "Catch up", 80, 24);
    press(&mut app, &[F(2), F(2), Down]);
    assert_eq!(app.chat.catchup.as_ref().unwrap().index, 1);
    press(&mut app, &[Enter, Left]);
    assert_eq!(app.chat.catchup.as_ref().unwrap().index, 0);
    assert!(app.chat.catchup.as_ref().unwrap().detail.is_some());
    assert!(app.pending.is_none());
    press(&mut app, &[Tab, Left, Char('!')]);
    assert_eq!(app.chat.draft.text, "When!?");
    press(&mut app, &[BackTab, Right]);
    assert_eq!(app.chat.catchup.as_ref().unwrap().index, 1);
    press(&mut app, &[Esc, Esc]);
    assert!(app.chat.catchup.is_none());
    assert_eq!(app.chat.draft.text, "When!?");
}

#[test]
fn a_new_note_edited_twice_appears_in_updates() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "23:10", &[]);
    save(&mut app.db, "Port", 1, "22:40", &[]);
    save(&mut app.db, "Pier", 0, "Gate A", &[]);
    press(&mut app, &[F(3)]);
    let screen = draw(&mut app, 80, 24);
    assert!(screen.contains("1 update") && screen.contains("1 new note"));
    assert!(screen.contains("Added & edited") && screen.matches("Added").count() == 2);
    press(&mut app, &[Enter]);
    let detail = draw(&mut app, 80, 24);
    assert!(
        detail.contains("− 23:10") && detail.contains("+ 22:40"),
        "{detail}"
    );
    click_at_size(&mut app, "First v1", 80, 24);
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    press(&mut app, &[Esc, F(9)]);
    let saves = draw(&mut app, 80, 24);
    assert!(saves.contains("v1") && saves.contains("v2"));
}

#[test]
fn an_empty_change_list_stops_claiming_it_is_current_after_an_external_save() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Cinema", 0, "Friday", &[]);
    press(&mut app, &[F(3), F(11)]);
    assert!(draw(&mut app, 80, 24).contains("You're caught up"));
    save(
        &mut Notes::open(dir.path()).unwrap(),
        "Cinema",
        1,
        "Saturday",
        &[],
    );
    assert!(app.check_work());
    let screen = draw(&mut app, 80, 24);
    assert!(!screen.contains("You're caught up") && !screen.contains("No new saves"));
    click_at_size(&mut app, "F5 Refresh", 80, 24);
    assert!(draw(&mut app, 80, 24).contains("Cinema"));
}

#[test]
fn local_captures_stay_in_the_report_without_masking_external_edits() {
    let (dir, mut app) = fresh();
    app.paste("Visit guide");
    press(&mut app, &[Enter]);
    control(&mut app, 's');
    assert!(!draw(&mut app, 80, 24).contains("Catch up •"));
    let mut other = Notes::open(dir.path()).unwrap();
    let report = other.catch_up(notes::catchup::Period::New).unwrap();
    assert!(report.last_check.is_none());
    assert_eq!(report.items.len(), 1);
    save(&mut other, "Visit guide", 1, "Gate A", &[]);
    assert!(app.check_work());
    assert!(draw(&mut app, 80, 24).contains("Catch up •"));
    control(&mut app, 's');
    app.paste("Tickets\nBring a badge");
    control(&mut app, 's');
    assert!(draw(&mut app, 80, 24).contains("Catch up •"));
    press(&mut app, &[F(3)]);
    assert_eq!(app.chat.catchup.as_ref().unwrap().report.items.len(), 2);
}

#[test]
fn restored_new_note_shows_its_contents_since_review() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Original departure", &[]);
    save(&mut app.db, "Port", 1, "Early departure", &[]);
    save(&mut app.db, "Port", 2, "Original departure", &[]);
    press(&mut app, &[F(3), Enter]);
    let screen = draw(&mut app, 80, 24);
    assert!(
        screen.contains("Original departure") && !screen.contains("No visible text changes"),
        "{screen}"
    );
}
