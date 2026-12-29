use super::*;

#[test]
fn follow_citation_and_backlink_then_restore_the_search_and_evidence() {
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
fn links_include_recorded_sources_without_repeating_citations() {
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = fresh();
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
    press(&mut app, &[F(3), F(11), Esc]);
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
    assert!(draw(&mut app, 90, 22).contains("Question about Port"));
    assert_eq!(app.chat.draft.text, "Can we still go?");
    app.chat_command('l').unwrap();
    let popup = draw(&mut app, 42, 10);
    assert!(!popup.contains("Guide") && popup.contains("Schedule"));
    press(&mut app, &[Enter, Char('L')]);
    assert!(draw(&mut app, 90, 22).contains("No current records"));
    assert!(app.marked.is_empty());
}

#[test]
fn cited_passages_jump_to_exact_quotes_and_find_stays_in_the_open_revision() {
    let (_dir, mut app) = in_library();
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
    click_text(&mut app, "↗ Port v1");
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
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Port", 0, "Opening day.\nClosing day.", &[]);
    let mut turn = chat_exchange();
    turn.answer = "“Opening day” [[Port@1]] or “Closing day” [[Port@1]]?".into();
    app.open_chat();
    app.chat.history.turns.push(turn);
    click_text(&mut app, "↗ Port v1");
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
    let (_dir, mut app) = fresh();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    click_text(&mut app, "↗ Port v1");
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
    assert!(draw(&mut app, 90, 22).contains("Sources changed · Check the last answer"));
}

#[test]
fn email_replies_are_clickable_without_becoming_selected_evidence() {
    let (dir, mut app) = in_library();
    let mail = |app: &mut App, key: &str, headers: &str, text: &str| {
        let path = dir.path().join(format!("{key}.eml"));
        std::fs::write(
            &path,
            format!(
                "From: Depot <depot@test.invalid>\r\nSubject: Dispatch\r\n{headers}\r\n\r\n{text}"
            ),
        )
        .unwrap();
        crate::inbox::import(&mut app.db, key, &path).unwrap();
    };
    mail(&mut app, "Slip", "Message-ID: <A@x>", "Use gate W14.");
    mail(
        &mut app,
        "Change",
        "Message-ID: <B@x>\r\nIn-Reply-To: <A@x>",
        "Use gate B82.",
    );
    #[cfg(target_os = "macos")]
    let mut scoped = app.db.snapshot(&["Slip".into(), "Change".into()]).unwrap();
    mail(
        &mut app,
        "Private",
        "Message-ID: <C@x>\r\nIn-Reply-To: <A@x>",
        "Private reply",
    );
    press(&mut app, &[Char('/')]);
    app.paste("W14");
    press(&mut app, &[Enter, Enter]);
    click_at_size(&mut app, "Replies", 42, 10);
    let screen = draw(&mut app, 42, 10);
    assert!(
        screen.contains("Reply") && screen.contains("Change"),
        "{screen}"
    );
    mail(&mut app, "Change", "Message-ID: <D@x>", "New message");
    click_at_size(&mut app, "Change", 42, 10);
    assert!(draw(&mut app, 42, 10).contains("Use gate B82."));
    press(&mut app, &[Char('l')]);
    let screen = draw(&mut app, 42, 10);
    assert!(
        screen.contains("In reply to") && screen.contains("Slip"),
        "{screen}"
    );
    press(&mut app, &[Enter, Esc, Esc]);
    assert!(app.marked.is_empty());
    assert_eq!(app.reader_revision(), Some(("Slip".into(), 1)));
    #[cfg(target_os = "macos")]
    {
        let result =
            app.db
                .library_tool(&mut scoped, "read", &serde_json::json!({"keys":["Slip"]}));
        assert_eq!(
            result["notes"][0]["replies"],
            serde_json::json!([{"key":"Change","revision":1}])
        );
        for hidden in ["Private", "@x", "B82", "New message"] {
            assert!(!result.to_string().contains(hidden));
        }
        assert_eq!(scoped.opened.len(), 1);
        let result =
            app.db
                .library_tool(&mut scoped, "read", &serde_json::json!({"keys":["Change"]}));
        assert_eq!(
            result["notes"][0]["in_reply_to"],
            serde_json::json!([{"key":"Slip","revision":1}])
        );
    }
}

#[test]
fn only_verified_answer_citations_get_a_readable_source_label() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Confirmed", &[]);
    let mut turn = chat_exchange();
    turn.answer = "Port v1 is prose. See [[Port@1]] and [[Unopened@1]].".into();
    app.chat.history.turns.push(turn);
    let screen = draw(&mut app, 120, 25);
    assert!(
        screen.contains("↗ Port v1") && screen.contains("[[Unopened@1]]"),
        "{screen}"
    );
    assert_eq!(
        app.targets
            .iter()
            .filter(|(_, t)| matches!(t, view::Target::Citation(..)))
            .count(),
        1
    );
    click_at_size(&mut app, "↗ Port v1", 120, 25);
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    assert!(draw(&mut app, 120, 25).contains("↗ Port v1"));
    press(&mut app, &[Esc]);
    assert!(app.chat.history.turns[0].answer.contains("[[Port@1]]"));
    app.markdown = false;
    assert!(draw(&mut app, 120, 25).contains("[[Port@1]]"));
}

#[test]
fn short_source_labels_stay_together_at_the_right_margin() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port notice", 0, "22:40", &[]);
    let mut turn = chat_exchange();
    turn.opened[0].key = "Port notice".into();
    turn.answer =
        "The last ferry leaves at 22:40, thirty minutes earlier than before. [[Port notice@1]]"
            .into();
    app.chat.history.turns.push(turn);
    assert!(draw(&mut app, 80, 24).contains("↗ Port notice v1"));
    save(&mut app.db, "Port notice", 1, "22:15", &[]);
    assert!(app.check_work());
    assert!(draw(&mut app, 80, 24).contains("↗ Port notice v1 · newer v2"));
    click_at_size(&mut app, "newer v2", 80, 24);
    assert_eq!(app.reader_revision(), Some(("Port notice".into(), 1)));
    press(&mut app, &[Char('n')]);
    assert_eq!(app.reader_revision(), Some(("Port notice".into(), 2)));
}
