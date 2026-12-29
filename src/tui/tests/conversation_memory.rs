use super::*;

#[test]
#[cfg(target_os = "macos")]
fn save_my_words_after_restart_keeps_recalled_model_text_out_of_personal_memory() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Gate 4.", &[]);
    let mut previous = notes::Conversation::default();
    app.db.remember(&mut previous, chat_exchange()).unwrap();
    let own = "I prefer Põhja. Is that possible?";
    app.paste(own);
    app.quote_chat(previous.id.unwrap(), 0, "").unwrap();
    assert!(app.chat.draft.text.contains("Last ferry"));
    let sent = app.chat.replace_draft(Default::default());
    app.finish_chat(sent, Ok(port_answer(&app.db, "Yes. [[Port@1]]", None)));
    let id = app.chat.history.id.unwrap();
    drop(app);
    let mut app = App::open(dir.path()).unwrap();
    app.resume_chat(id, None).unwrap();
    assert!(app.chat.history.turns[0].question.contains("Last ferry"));
    press(&mut app, &[F(8)]);
    assert_eq!(app.input.text, format!("\n{own}"));
}

#[test]
fn a_new_quote_replaces_the_attached_quote_and_switching_scope_removes_it() {
    let (_dir, mut app) = fresh();
    app.paste("What changed?");
    for text in ["\n> earlier response", "\n> new response"] {
        app.chat.append_quote(notes::Quote {
            text: text.into(),
            versions: vec![],
        });
    }
    assert_eq!(app.chat.own_draft(), "What changed?");
    assert_eq!(app.chat.draft.text, "What changed?\n> new response");
    app.set_scope(notes::ChatScope::Notes(vec!["Visit".into()]));
    assert_eq!(app.chat.draft.text, "What changed?");
}

#[test]
fn a_new_arrival_does_not_turn_a_local_draft_into_an_agent_request() {
    let (_dir, mut app) = fresh();
    press(&mut app, &[Char('a')]);
    save(&mut app.db, "New mail", 0, "Reply received", &[]);
    assert!(app.check_work());
    assert_eq!(app.key(), Some("New mail"));
    app.paste(" private note");
    assert!(draw(&mut app, 42, 10).contains("Create note"));
    press(&mut app, &[Enter]);
    assert!(app.pending.is_none());
    assert_eq!(app.input.text, "\na private note");
}

#[test]
fn paste_into_an_empty_library_then_ask_about_the_saved_note_offline() {
    let (dir, mut app) = fresh();
    let screen = draw(&mut app, 42, 10);
    assert!(
        screen.contains("First note") && !screen.contains("All notes ▾"),
        "{screen}"
    );
    let body = "The gate is R13.\nBring a badge.";
    app.paste(body);
    click_at_size(&mut app, "Create note", 42, 10);
    assert!(app.pending.is_none() && app.db.keys().unwrap().is_empty());
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, body);
    press(&mut app, &[Enter]);
    app.paste("Visit guide");
    click_at_size(&mut app, "Save", 42, 10);
    assert!(app.chat.draft.text.is_empty() && app.pending.is_none());
    assert_eq!(
        Notes::open(dir.path())
            .unwrap()
            .read("Visit guide", None)
            .unwrap()
            .text,
        body
    );
    assert!(app.page == Page::Chat && app.chat.focus == chat::Focus::Draft);
    assert!(draw(&mut app, 42, 10).contains("All notes ▾"));
    for letter in "What should I bring?".chars() {
        press(&mut app, &[Char(letter)]);
    }
    click_text(&mut app, "Visit guide");
    assert_eq!(app.reader_revision(), Some(("Visit guide".into(), 1)));
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "What should I bring?");
    assert!(app.page == Page::Chat && app.pending.is_none());
}

#[test]
fn suggested_questions_after_first_capture_are_ready_to_send() {
    let (_dir, mut app) = fresh();
    app.paste("Five people are coming.");
    press(&mut app, &[Enter]);
    app.paste("Visit guide");
    click_text(&mut app, "Save");
    assert!(app.page == Page::Chat);
    click_text(&mut app, "What’s happening?");
    assert_eq!(app.chat.draft.text, "What’s happening?");
    assert!(draw(&mut app, 42, 10).contains("All notes ▾"));
}

#[test]
fn pin_for_library_questions_without_losing_a_draft_or_changing_the_selection() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Receipt", 0, "Filed", &[]);
    app.refresh_home().unwrap();
    app.paste("Book a quiet coach with a window.");
    click_at_size(&mut app, "Save as note", 42, 10);
    app.paste("Train trips");
    click_at_size(&mut app, "Save & pin", 42, 10);
    assert_eq!(
        Notes::open(dir.path()).unwrap().pins().unwrap(),
        ["Train trips"]
    );
    assert!(app.page == Page::Chat && app.notice.contains("unsent"));
    assert_eq!(app.key(), Some("Train trips"));
    click_at_size(&mut app, "More", 42, 10);
    app.paste("Pinned notes");
    assert!(!draw(&mut app, 42, 10).contains("^P"));
    press(&mut app, &[Enter]);
    click_at_size(&mut app, "✓ Train trips", 42, 10);
    click_at_size(&mut app, "F5 Save", 42, 10);
    assert!(app.db.pins().unwrap().is_empty());
    assert!(app.page == Page::Chat && app.pending.is_none());
    assert_eq!(app.chat.draft.text, "Book a quiet coach with a window.");
    press(&mut app, &[Esc, Char(' '), Char('*')]);
    assert_eq!(app.db.pins().unwrap(), ["Train trips"]);
    assert_eq!(app.marked.len(), 1);
    click_text(&mut app, "Unpin");
    assert!(app.db.pins().unwrap().is_empty());
    assert_eq!(app.db.latest("Train trips").unwrap(), 1);
}

#[test]
fn a_full_pin_list_keeps_the_unsaved_draft_and_allows_ordinary_save() {
    let (_dir, mut app) = fresh();
    for i in 0..brn2::scope::READ_LIMIT {
        app.db
            .capture(&format!("Other {i}"), "Example", true)
            .unwrap();
    }
    app.paste("Save me");
    press(&mut app, &[F(9)]);
    app.paste("New");
    press(&mut app, &[F(5)]);
    assert!(app.notice.contains("pins in use"));
    assert!(app.db.latest("New").is_err());
    assert_eq!(app.input.text, "New\nSave me");
    control(&mut app, 's');
    assert_eq!(app.db.latest("New").unwrap(), 1);
    assert_eq!(app.db.pins().unwrap().len(), brn2::scope::READ_LIMIT);
}

#[test]
fn save_my_words_turns_a_draft_or_an_earlier_message_into_a_note_without_agent_text() {
    let (dir, mut app) = fresh();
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
    assert_eq!(app.key(), Some("Travel"));
    assert_eq!(app.chat.history.turns.len(), 2);
    assert!(app.chat.has_quote());
    click_at_size(&mut app, "Save as note", 42, 10);
    app.paste("Scratch");
    click_at_size(&mut app, "Esc Cancel", 42, 10);
    assert!(app.notice.contains("discard") && app.input.text.contains("Scratch"));
    press(&mut app, &[Esc, F(8)]);
    assert_eq!(app.input.text, "\nHow late?");
    press(&mut app, &[Esc]);
    click_at_size(&mut app, "More", 42, 10);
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
    assert!(db.recall(&[], None).unwrap().is_empty());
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
    let (dir, mut app) = in_library();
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
    click_text(&mut app, "Library");
    assert_eq!(app.key(), Some("Ferry time"));
    assert!(draw(&mut app, 100, 24).contains("1 Article"));
    assert_eq!(app.chat.draft.text, "Unsent follow-up");
    assert_eq!(app.chat.history.turns[0].answer, "Ferry 22:40 [[Port@1]]");
    let mut db = Notes::open(dir.path()).unwrap();
    assert!(db.recall(&[], None).unwrap().is_empty());
    let note = db.read("Ferry time", None).unwrap();
    assert_eq!(note.text, "# Ferry time\n\nLast Ferry 22:40 [[Port@1]]");
    assert_eq!(note.inputs[0].pages, [3]);
    let writing = note.provenance.unwrap();
    assert_eq!(writing["edited_by_owner"], true);
    assert!(!writing.to_string().contains("Private question"));
    press(&mut app, &[Char('d')]);
    let info = draw(&mut app, 95, 24);
    assert!(
        info.contains("Kept from chat") && info.contains("edited by you"),
        "{info}"
    );
}

#[test]
#[cfg(target_os = "macos")]
fn keep_refuses_an_unopened_citation_and_cancel_preserves_the_original_chat() {
    let (_dir, mut app) = in_library();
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
    press(&mut app, &[Esc, Esc]);
    assert!(app.prompt.is_none());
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
    click_text(&mut app, "Chats");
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
    click_text(&mut app, "↗ Port v1");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    press(&mut app, &[Esc]);
    app.paste("Why did we propose that?");
    #[cfg(target_os = "macos")]
    {
        let prompt = app
            .chat
            .turn_prompt(&app.chat.draft.text, &app.db.withdrawn().unwrap());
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
    assert!(
        !app.chat
            .turn_prompt("Why?", &app.db.withdrawn().unwrap())
            .contains("Saffron")
    );
}

#[test]
fn find_a_question_and_answer_together_then_resume_or_quote_the_matching_turn() {
    let (_dir, mut app) = fresh();
    let mut earlier = notes::Conversation::default();
    let mut t = chat_exchange();
    t.question = "Which card?".into();
    t.answer = format!(
        "{}Po\u{303}hja desk gate H21.\n{}",
        "row\n".repeat(220),
        "end\n".repeat(220)
    );
    t.opened.clear();
    app.db.remember(&mut earlier, t).unwrap();
    let mut later = chat_exchange();
    later.opened.clear();
    app.db.remember(&mut earlier, later).unwrap();
    control(&mut app, 'r');
    app.paste("card Põhja");
    assert!(draw(&mut app, 42, 10).contains("No matches"));
    click_at_size(&mut app, "All words", 42, 10);
    click_at_size(&mut app, "gate H21", 42, 10);
    assert!(draw(&mut app, 42, 10).contains("gate H21"));
    assert_eq!(app.chat.active_index(), Some(0));
    control(&mut app, 'd');
    app.paste("Is that still correct?");
    control(&mut app, 'r');
    app.paste("card Põhja");
    press(&mut app, &[F(4), Enter]);
    assert!(app.chat.draft.text.contains("gate H21"));
    assert_eq!(app.chat.own_draft(), "Is that still correct?");
    assert!(app.pending.is_none());
}

#[test]
fn opening_a_correction_without_citing_it_does_not_clear_a_stale_answer() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Notice", 0, "22:40", &[]);
    save(&mut app.db, "Port", 0, "Last ferry 22:40", &[("Notice", 1)]);
    save(&mut app.db, "Notice", 1, "Correction 22:25", &[]);
    let mut answer = chat_exchange();
    answer.opened.push(notes::Source {
        key: "Notice".into(),
        revision: 2,
    });
    app.db.remember(&mut app.chat.history, answer).unwrap();
    drop(app);
    let mut app = App::open(dir.path()).unwrap();
    app.resume_chat(1, None).unwrap();
    let home = draw(&mut app, 42, 10);
    assert!(home.contains("Recheck"), "{home}");
    control(&mut app, 'l');
    let list = draw(&mut app, 90, 22);
    assert!(
        list.contains("Updated  Notice") && list.contains("Cited  Port"),
        "{list}"
    );
    assert_eq!(list.matches("Notice").count(), 1);
    press(&mut app, &[Enter]);
    assert_eq!(app.reader_revision(), Some(("Notice".into(), 2)));
}

#[test]
fn citing_the_old_side_of_a_comparison_keeps_its_live_dependency() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Old", &[]);
    save(&mut app.db, "Port", 1, "Revised", &[]);
    save(&mut app.db, "Weather", 0, "Sunny", &[]);
    save(&mut app.db, "Extra", 0, "Unrelated", &[]);
    let mut answer = chat_exchange();
    let source = |key: &str, revision| notes::Source {
        key: key.into(),
        revision,
    };
    answer.opened = vec![source("Weather", 1), source("Port", 2), source("Extra", 1)];
    answer.comparison = Some(notes::Quote {
        text: "Old → Revised".into(),
        versions: vec![source("Port", 1), source("Port", 2)],
    });
    answer.answer = "It was Old [[Port@1]] on a sunny day [[Weather@1]].".into();
    assert!(answer.changed_sources(&app.db).unwrap().is_empty());
    save(&mut app.db, "Port", 2, "Corrected", &[]);
    save(&mut app.db, "Extra", 1, "Still unrelated", &[]);
    let changes = answer.changed_sources(&app.db).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes["Port"].0, 3);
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
    assert!(draw(&mut app, 80, 24).contains("! Sources"));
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
    assert!(draw(&mut app, 80, 24).contains("Enter sends"));
    let recheck = app.chat.draft.text.clone();
    press(&mut app, &[F(6)]);
    assert!(app.notice.contains("Enter") && app.pending.is_none());
    assert_eq!(app.chat.draft.text, recheck);
    assert!(!draw(&mut app, 100, 26).contains("F9 Save as note"));
    #[cfg(target_os = "macos")]
    {
        let prompt = app
            .chat
            .turn_prompt(&app.chat.draft.text, &app.db.withdrawn().unwrap());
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
    let (_dir, mut app) = fresh();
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
    click_text(&mut app, "Chats");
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
    assert_eq!(app.db.recall(&[], None).unwrap().len(), 4);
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
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Port", 0, "22:40", &[]);
    app.reload(None).unwrap();
    app.open_chat();
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    for (width, height) in [(42, 10), (80, 20)] {
        let screen = draw(&mut app, width, height);
        for action in ["Ask", "Catch up", "My work", "Library", "Chats", "More"] {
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
            .find(|(_, t)| matches!(t, view::Target::Chat('R')))
            .unwrap()
            .0;
        let click = MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        };
        assert!(app.mouse_event(click).unwrap().is_none());
        assert!(app.picker.is_some());
        press(&mut app, &[Esc]);
    }
}

#[test]
fn ask_first_keeps_typing_and_paste_out_of_library_shortcuts() {
    let (_dir, mut app) = fresh();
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
    assert!(app.page == Page::Chat && app.pending.is_none());
    press(&mut app, &[Esc]);
    assert!(app.page == Page::Note);
    press(&mut app, &[Char('Q')]);
    assert_eq!(app.agent.name, "codex");
    assert_eq!(app.chat.draft.text, expected);
    assert!(draw(&mut app, 42, 10).contains("line two"));
    assert!(app.db.recent().unwrap().is_empty());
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
    assert_eq!(app.db.recall(&[], None).unwrap().len(), 1);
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
    save(&mut app.db, "Port", 0, "Ferry", &[]);
    app.reload(Some("Port")).unwrap();
    app.open_chat();
    app.paste("What changed?");
    app.chat.sending = Some(app.chat.replace_draft(Default::default()));
    app.progress
        .live
        .lock()
        .unwrap()
        .partial
        .push_str("Unverified stream");
    app.pending = Some(std::thread::spawn(|| {
        Ok(serde_json::to_value(chat_exchange()).unwrap())
    }));
    assert!(draw(&mut app, 80, 22).contains("Unverified stream"));
    control(&mut app, 'x');
    finish_turn(&mut app);
    assert_eq!(app.chat.draft.text, "What changed?");
    assert!(!draw(&mut app, 80, 22).contains("Unverified stream"));
    assert!(app.db.recall(&[], None).unwrap().is_empty());
    assert!(app.chat.history.turns.is_empty());
    app.chat.append_quote(notes::Quote {
        text: "\n> Last week".into(),
        versions: vec![],
    });
    app.chat.sending = Some(app.chat.replace_draft(Default::default()));
    app.paste("New draft");
    app.pending = Some(std::thread::spawn(|| {
        Err((5, "agent", "Missing client".into()))
    }));
    finish_turn(&mut app);
    assert_eq!(app.chat.draft.text, "New draft");
    assert!(app.chat.error.contains("Missing client"));
    click_at_size(&mut app, "Other draft", 42, 10);
    assert_eq!(app.chat.draft.text, "What changed?\n> Last week");
    assert_eq!(app.chat.own_draft(), "What changed?");
    press(&mut app, &[F(7)]);
    assert_eq!(app.chat.draft.text, "New draft");
    assert!(!app.chat.has_quote());
    control(&mut app, 'u');
    assert!(!app.can_quit());
    for action in ['d', 'o', 'r'] {
        control(&mut app, action);
        assert!(app.notice.contains("Other draft"));
        assert!(app.picker.is_none());
    }
    press(&mut app, &[F(7)]);
    assert!(!draw(&mut app, 42, 10).contains("Other draft"));
    assert_eq!(app.chat.own_draft(), "What changed?");
    assert!(app.pending.is_none());
    assert!(app.db.recall(&[], None).unwrap().is_empty());
}

#[test]
#[cfg(target_os = "macos")]
fn a_library_answer_can_continue_without_widening_or_saving_the_selection() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Port", 0, "22:40", &[]);
    save(&mut app.db, "Other", 0, "Elsewhere", &[]);
    app.reload(Some("Port")).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("When?");
    let answer = port_answer(&app.db, &chat_exchange().answer, None);
    app.start_turn(std::thread::spawn(move || Ok(answer)));
    app.reload(Some("Other")).unwrap();
    finish_turn(&mut app);
    assert!(app.response.as_ref().unwrap().report.contains("citations"));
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
    assert!(app.db.recall(&[], None).unwrap().is_empty());
}

#[test]
fn comparisons_align_in_chat_and_leave_the_original_answer_intact() {
    let (_dir, mut app) = fresh();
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
fn build_edit_and_forget_a_project_from_the_question_without_losing_a_draft() {
    let (dir, mut app) = in_library();
    for key in ["Desk", "Permit", "Personal"] {
        save(&mut app.db, key, 0, "Demo", &[]);
    }
    app.refresh_home().unwrap();
    app.open_chat();
    app.paste("What changed?");
    click_text(&mut app, "All notes ▾");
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
    assert!(app.db.recall(&[], None).unwrap().is_empty());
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
    click_text(&mut app, "F5 Save");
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

#[test]
#[cfg(target_os = "macos")]
fn a_new_reply_behind_a_cited_guide_can_be_checked_without_rewriting_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    let import = |db: &mut Notes, key: &str, headers: &str| {
        let path = dir.path().join(format!("{key}.eml"));
        std::fs::write(&path, format!(
            "From: Depot <depot@test.invalid>\r\nMessage-ID: <{key}@x>\r\n{headers}\r\n\r\nDispatch."
        )).unwrap();
        crate::inbox::import(db, key, &path).unwrap();
    };
    import(&mut db, "Slip", "");
    save(&mut db, "Port", 0, "22:40", &[("Slip", 1)]);
    import(&mut db, "Old", "In-Reply-To: <Slip@x>");
    let mut scope = crate::scope::Scope::default();
    db.library_evidence(&mut scope, "").unwrap();
    // The correction replied to an earlier acknowledgement while the
    // answer was being written. Only a new turn can see it.
    import(&mut db, "Change", "In-Reply-To: <Old@x>");
    let read = serde_json::json!({"keys":["Port"]});
    let before = db.library_tool(&mut scope, "read", &read);
    assert_eq!(
        before["notes"][0]["thread_ends"],
        serde_json::json!([{"key":"Old","revision":1}])
    );
    let mut next = crate::scope::Scope::default();
    db.library_evidence(&mut next, "").unwrap();
    let after = db.library_tool(&mut next, "read", &read);
    assert_eq!(
        after["notes"][0]["thread_ends"],
        serde_json::json!([{"key":"Change","revision":1}])
    );
    let mut turn = chat_exchange();
    turn.through = scope.through;
    db.remember(&mut notes::Conversation::default(), turn)
        .unwrap();
    let mut app = App::open(dir.path()).unwrap();
    app.resume_chat(1, None).unwrap();
    let screen = draw(&mut app, 42, 10);
    assert!(
        screen.contains("New email reply") && screen.contains("Recheck"),
        "{screen}"
    );
    app.paste("My draft");
    click_at_size(&mut app, "Inspect", 42, 10);
    let list = draw(&mut app, 42, 10);
    assert!(
        list.contains("Reply  Change") && !list.contains("Old"),
        "{list}"
    );
    click_at_size(&mut app, "Change", 42, 10);
    assert_eq!(app.reader_revision(), Some(("Change".into(), 1)));
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "My draft");
    assert_eq!(db.conversation(1).unwrap().turns[0].opened.len(), 1);
    assert!(db.attention().unwrap().is_empty());

    let mut restricted = notes::Conversation {
        scope: notes::ChatScope::Notes(vec!["Port".into()]),
        ..Default::default()
    };
    db.remember(&mut restricted, chat_exchange()).unwrap();
    app.resume_chat(2, None).unwrap();
    assert!(!draw(&mut app, 42, 10).contains("Recheck"));
}

#[cfg(target_os = "macos")]
#[test]
fn remembered_sentence_is_visible_inspectable_and_withdrawable_without_losing_a_draft() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Roof", 0, "Open.", &[]);
    app.refresh_home().unwrap();
    assert!(draw(&mut app, 90, 22).contains("may remember"));
    app.chat.history.temporary = true;
    assert!(draw(&mut app, 90, 22).contains("no new memories"));
    app.chat.history.temporary = false;
    let words = "I prefer acoustic sets.";
    app.paste(words);
    let request = app.chat.replace_draft(Default::default());
    let reply = serde_json::json!({"agent":"codex","effort":"low","model":"test","answer":"OK.",
        "pending_memory":{"key":"Memory · Concerts","base":0,"words":words}});
    app.finish_chat(request, Ok(reply));
    app.paste("What about Tuesday?");
    click_text(&mut app, "Remembered");
    assert!(draw(&mut app, 90, 22).contains(words));
    press(&mut app, &[Esc]);
    control(&mut app, 'p');
    app.paste("Memories");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 90, 22).contains("Concerts"));
    click_text(&mut app, "Forget");
    press(&mut app, &[Esc]);
    assert_eq!(app.db.memories().unwrap().len(), 1);
    control(&mut app, 'p');
    app.paste("Memories");
    press(&mut app, &[Enter, F(5), Down, Enter]);
    assert!(app.db.memories().unwrap().is_empty());
    let hidden = app.db.withdrawn().unwrap();
    assert!(!app.chat.turn_prompt("Why?", &hidden).contains(words));
    app.chat.recall = Some((0, "acoustic".into()));
    assert!(!app.chat.turn_prompt("Why?", &hidden).contains(words));
    assert_eq!(app.chat.draft.text, "What about Tuesday?");
    assert_eq!(
        Notes::open(dir.path())
            .unwrap()
            .conversation(1)
            .unwrap()
            .turns[0]
            .own_words(),
        words
    );
}
