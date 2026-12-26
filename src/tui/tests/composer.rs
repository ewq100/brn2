use super::*;

#[test]
#[cfg(target_os = "macos")]
fn an_edited_citation_can_be_checked_and_repaired_in_a_small_window() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Rules", 0, "Gate A", &[]);
    app.db
        .save_article(
            "Plan",
            0,
            "# Plan\nGate A [[Rules@1]].".into(),
            &[("Rules", 1)],
            vec![],
            &serde_json::json!({}),
        )
        .unwrap();
    app.reload(Some("Plan")).unwrap();
    press(&mut app, &[Char('e'), End]);
    app.paste(" [[Rules@9]]");
    control(&mut app, 's');
    let screen = draw(&mut app, 42, 10);
    assert!(screen.contains("Check citations"), "{screen}");
    click_at_size(&mut app, "s Sources", 42, 10);
    let screen = draw(&mut app, 42, 10);
    assert!(screen.contains("[[Rules@9]] is outside"), "{screen}");
    press(&mut app, &[Esc]);
    click_at_size(&mut app, "e Edit", 42, 10);
    assert!(app.prompt.is_some());
    app.input.text = app.input.text.replace("[[Rules@9]]", "[[Elsewhere]]");
    control(&mut app, 's');
    assert!(!draw(&mut app, 42, 10).contains("Check citations"));
    let current = app.db.read("Plan", None).unwrap();
    assert_eq!(current.revision, 3);
    assert!(current.citation_issues.is_empty());
    assert_eq!(
        app.db.read("Plan", Some(2)).unwrap().citation_issues.len(),
        1
    );
}

#[test]
fn unchanged_plain_wording_can_be_confirmed_and_cannot_hide_a_late_indirect_change() {
    let (_dir, mut app) = in_library();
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
    let (dir, mut app) = in_library();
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
    assert!(edited.is_article && edited.provenance.unwrap().get("model").is_none());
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
    let (dir, mut app) = in_library();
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
    let (dir, mut app) = fresh();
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
    let (dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, "Gate 7", &[]);
    press(&mut app, &[Char('R'), Char('a')]);
    app.paste("A🙂e\u{301}?");
    press(&mut app, &[Left, Backspace, Backspace, Char('B'), End]);
    control(&mut app, 'n');
    app.paste("Two\r\nThree");
    press(&mut app, &[F(1), Down, Enter]);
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
    let (_dir, mut app) = in_library();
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
fn click_to_edit_and_choose_evidence_preserves_the_multiline_prompt() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, "Friday", &[]);
    save(&mut app.db, "Reply", 0, "Draft", &[]);
    app.reload(None).unwrap();
    click_text(&mut app, "a Ask");
    app.paste("Please check\r\nnow");
    click_text(&mut app, "check");
    app.paste("also ");
    click_text(&mut app, "F1 Agent");
    click_text(&mut app, "kiro");
    click_text(&mut app, "^O Evidence");
    click_text(&mut app, "› Order");
    assert_eq!(app.scope(), ["Order", "Reply"]);
    assert_eq!(app.agent.name, "kiro");
    assert_eq!(app.input.text, "Please also check\nnow");
    assert!(app.pending.is_none());
}

#[test]
fn edit_starts_at_the_active_match_and_preserves_original_line_endings() {
    let (dir, mut app) = in_library();
    let raw = format!(
        "First: Café, closed.\r\n{}Last:\tCafe\u{301} open\r\nTiming follows.\r\n",
        "Another line.\r\n".repeat(90)
    );
    save(&mut app.db, "Schedule", 0, &raw, &[]);
    press(&mut app, &[Char('R'), Char('/')]);
    app.paste("café");
    press(&mut app, &[Enter, Enter]);
    draw(&mut app, 42, 10);
    press(&mut app, &[Char(']')]);
    assert!(draw(&mut app, 42, 10).contains("open"));
    press(&mut app, &[Char('e')]);
    let screen = draw(&mut app, 42, 10);
    assert!(
        screen.contains("open") && screen.contains("Timing follows"),
        "{screen}"
    );
    app.paste(" South");
    press(&mut app, &[End, Char('!'), Enter]);
    app.paste("On Saturday.");
    control(&mut app, 's');
    let after = draw(&mut app, 42, 10);
    assert!(
        after.contains("South open!") && after.contains("On Saturday."),
        "{after}"
    );
    let mut db = Notes::open(dir.path()).unwrap();
    let expected = raw.replace(" open", " South open!\r\nOn Saturday.");
    assert_eq!(db.read("Schedule", None).unwrap().text, expected);
    assert_eq!(db.read("Schedule", Some(1)).unwrap().text, raw);
}

#[test]
fn inserting_a_base_character_or_a_joiner_never_leaves_the_cursor_inside_a_grapheme() {
    for (before, insert, expected) in [
        ("\u{301} on", "e", "e\u{301}! on"),
        ("🚢 stop", "🧑\u{200d}", "🧑\u{200d}🚢! stop"),
    ] {
        let mut input = Input::default();
        input.text = before.into();
        input.insert(insert);
        input.insert("!");
        assert_eq!(input.text, expected);
    }
}

#[test]
fn new_note_has_separate_fields_and_opens_in_library_without_losing_chat() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    app.refresh_home().unwrap();
    app.paste("What time?");
    click_text(&mut app, "New note");
    let screen = draw(&mut app, 42, 10);
    assert!(screen.contains("Title") && screen.contains("Body"));
    app.paste("Tickets");
    click_at_size(&mut app, "Write or paste", 42, 10);
    press(&mut app, &[Backspace]);
    app.paste("Põhja\nGate 2");
    press(&mut app, &[BackTab, Delete]);
    app.paste(" 2026");
    press(&mut app, &[Enter, Backspace]);
    assert_eq!(app.input.text, "Tickets 2026\nPõhja\nGate 2");
    click_at_size(&mut app, "Save", 42, 10);
    assert!(app.page == Page::Note && app.reading);
    assert_eq!(app.key(), Some("Tickets 2026"));
    click_at_size(&mut app, "Edit", 42, 10);
    press(&mut app, &[End, Char('!')]);
    assert!(draw(&mut app, 80, 24).contains("Unsaved changes  ·  Line 1  ·  Col 7"));
    control(&mut app, 's');
    assert_eq!(
        Notes::open(dir.path())
            .unwrap()
            .read("Tickets 2026", None)
            .unwrap()
            .text,
        "Põhja!\nGate 2"
    );
    press(&mut app, &[Char('Q')]);
    assert_eq!(app.chat.draft.text, "What time?");
    assert!(app.pending.is_none());
}
