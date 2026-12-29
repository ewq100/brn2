use super::*;

#[test]
fn history_is_read_only_and_returns_to_current_text() {
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = fresh();
    let text = |time: &str| format!("{}Depart {time}\nSame day", "Older log lines\n".repeat(90));
    save(&mut app.db, "Port", 0, &text("22:40"), &[]);
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    save(&mut app.db, "Port", 1, &text("22:10"), &[]);
    save(&mut app.db, "Port", 2, &text("22:25"), &[]);
    app.paste("Was that the earlier time?");
    click_text(&mut app, "↗ Port v1");
    press(&mut app, &[End]);
    let start = draw(&mut app, 90, 22);
    assert!(
        start.contains("Compare") && start.contains("Depart 22:40"),
        "{start}"
    );
    click_text(&mut app, "Compare");
    let times = draw(&mut app, 80, 24);
    for version in [1, 3] {
        let saved = app.db.saved_local("Port", version).unwrap().unwrap();
        assert!(times.contains(&saved), "{times}");
    }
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
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Depart 23:10", &[]);
    save(&mut app.db, "Port", 1, "Depart 22:40", &[]);
    app.paste("Change?");
    press(&mut app, &[Esc, Char('C'), Char('Q')]);
    let original = app.chat.draft.text.clone();
    let quote = app.chat.comparison(&original).unwrap().clone();
    assert!(quote.text.contains("23:10"));
    assert!(
        !app.chat
            .turn_prompt(&original, &app.db.withdrawn().unwrap())
            .contains("23:10")
    );
    let fake = original.replace("23:10", "23:40");
    assert!(app.chat.comparison(&fake).is_none());
    assert!(
        app.chat
            .turn_prompt(&fake, &app.db.withdrawn().unwrap())
            .contains("23:40")
    );
    let request = app.chat.replace_draft(Default::default());
    let answer = "Was 23:10 [[Port@1]], now 22:40 [[Port@2]].";
    let supplied = port_answer(&app.db, answer, Some(quote));
    let response = port_answer(&app.db, answer, None);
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
    click_text(&mut app, "↗ Port v1");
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
    let request = app.chat.replace_draft(Default::default());
    app.finish_chat(request, Ok(response));
    let turn = &app.chat.history.turns[0];
    assert!(turn.warnings.iter().any(|w| w.contains("citations")));
}

#[test]
fn compare_from_history_respects_scope_and_stays_usable_after_a_resize() {
    let (_dir, mut app) = fresh();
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
fn history_search_follows_revisions_and_keeps_the_current_notes_place() {
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
