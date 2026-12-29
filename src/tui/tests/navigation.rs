use super::*;
use crate::tui::{chat::Focus, navigation::Destination::*};

#[test]
fn routes_keep_their_order_and_the_same_multiline_draft_at_every_size() {
    for (width, height) in [(42, 10), (60, 18), (80, 24), (120, 30)] {
        let (_dir, mut app) = fresh();
        save(&mut app.db, "Port", 0, "Friday", &[]);
        app.refresh_home().unwrap();
        app.paste("Sailing\nWhen?");
        press(&mut app, &[Left]);
        for (name, route) in [
            ("Catch up", CatchUp),
            ("My work", Work),
            ("Library", Library),
            ("Ask", Ask),
        ] {
            let frame = draw(&mut app, width, height);
            if app.destination() == Ask {
                assert!(frame.contains(" Send "), "{frame}");
            }
            let header: String = frame.chars().take(width.into()).collect();
            let labels = ["Ask", "Catch up", "My work", "Library", "More"];
            let positions = labels.map(|label| header.find(label).unwrap());
            assert!(positions.windows(2).all(|p| p[0] < p[1]), "{header}");
            click_at_size(&mut app, name, width, height);
            assert!(app.destination() == route, "{name} at {width}");
            click_at_size(&mut app, "More", width, height);
            assert!(app.picker.is_some());
            press(&mut app, &[Esc]);
        }
        press(&mut app, &[Char('!')]);
        assert_eq!(app.chat.draft.text, "Sailing\nWhen!?");
        assert!(app.pending.is_none());
    }
}

#[test]
fn work_actions_and_draft_preview_return_to_the_same_change() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    press(&mut app, &[F(3), Enter]);
    app.paste("What changed?");
    click_text(&mut app, "My work");
    control(&mut app, 'p');
    app.paste("Add a task");
    press(&mut app, &[Enter]);
    assert!(app.work.form.is_some());
    press(&mut app, &[Esc]);
    click_text(&mut app, "Library");
    assert!(draw(&mut app, 60, 18).contains("What changed?"));
    click_at_size(&mut app, "Resume chat", 60, 18);
    assert!(app.chat.catchup.as_ref().unwrap().detail.is_some());
    assert_eq!(app.chat.draft.text, "What changed?");
    press(&mut app, &[Esc, F(4)]);
    assert!(matches!(app.picker.as_ref().unwrap().kind, Kind::Changes));
    assert!(
        app.db
            .catch_up(notes::catchup::Period::New)
            .unwrap()
            .last_check
            .is_none()
    );
}

#[test]
fn tab_moves_focus_and_only_a_confirmed_picker_choice_changes_the_agent() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    app.refresh_home().unwrap();
    app.paste("When?");
    press(&mut app, &[Tab, Tab]);
    assert!(app.chat.focus == Focus::Agent);
    press(&mut app, &[Enter, Down, Esc]);
    assert_eq!(app.agent.name, "codex");
    click_at_size(&mut app, "codex ▾", 60, 18);
    app.paste("kiro");
    press(&mut app, &[Enter]);
    assert_eq!(app.agent.name, "kiro");
    press(&mut app, &[Tab, Tab, Tab]);
    assert!(app.chat.focus == Focus::History);
    press(&mut app, &[Enter]);
    assert!(app.chat.history.temporary);
    click_text(&mut app, "New chat");
    assert!(app.notice.contains("Clear draft"));
    app.set_scope(notes::ChatScope::Notes(vec!["Port".into()]));
    click_text(&mut app, "Catch up");
    assert!(app.chat.catchup.is_none() && app.chat.history.scope.keys().is_some());
    assert_eq!(app.chat.draft.text, "When?");
    assert!(app.pending.is_none());
}

#[test]
fn chats_never_detaches_a_quote_and_review_is_a_separate_action() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    app.refresh_home().unwrap();
    app.paste("When?");
    app.chat.append_quote(notes::Quote {
        text: "\n> Gate 7".into(),
        versions: vec![],
    });
    click_at_size(&mut app, "Chats", 60, 18);
    assert!(matches!(
        app.picker.as_ref().unwrap().kind,
        Kind::Chats { .. }
    ));
    press(&mut app, &[Esc]);
    assert!(app.chat.has_quote());
    click_text(&mut app, "Remove quote");
    assert_eq!(app.chat.draft.text, "When?");
    press(&mut app, &[F(3)]);
    assert!(draw(&mut app, 60, 18).contains("F11 Mark reviewed (1)"));
    control(&mut app, 'p');
    app.paste("Mark reviewed");
    assert!(draw(&mut app, 60, 18).contains("F11"));
    press(&mut app, &[Enter]);
    assert!(app.chat.catchup.as_ref().unwrap().report.items.is_empty());
    assert_eq!(app.chat.draft.text, "When?");
}

#[test]
fn a_chat_search_stays_in_scope_until_the_owner_finishes_or_cancels() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Ticket", 0, "Friday gate 7", &[]);
    save(&mut app.db, "Other", 0, "Friday gate 8", &[]);
    app.refresh_home().unwrap();
    app.set_scope(notes::ChatScope::Notes(vec!["Ticket".into()]));
    app.paste("When?");
    press(&mut app, &[F(4)]);
    app.paste("Friday");
    for width in [42, 90] {
        let screen = draw(&mut app, width, 10);
        assert!(
            screen.contains("Find in Ticket") && !screen.contains("all notes"),
            "{screen}"
        );
        assert!(!screen.contains("My work"));
    }
    press(&mut app, &[Enter]);
    let results = draw(&mut app, 90, 22);
    assert!(
        results.contains("gate 7") && !results.contains("gate 8"),
        "{results}"
    );
    assert!(app.page == Page::Chat && app.picker.is_some());
    press(&mut app, &[Esc, Esc]);
    assert!(app.prompt.is_none());
    assert_eq!(app.chat.draft.text, "When?");
    assert_eq!(app.chat.scope(), "Ticket");
}

#[test]
fn resume_a_busy_chat_and_inspect_both_versions_without_losing_the_draft() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Ferry at 22:40", &[]);
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    drop(app);
    let mut db = Notes::open(dir.path()).unwrap();
    save(&mut db, "Port", 1, "Ferry at 22:25", &[]);
    for i in 0..50 {
        save(&mut db, &format!("Arrival {i}"), 0, "Other ferry", &[]);
    }
    let mut app = App::open(dir.path()).unwrap();
    click_text(&mut app, "Chats");
    app.paste("Last ferry");
    press(&mut app, &[Enter]);
    app.paste("Can we still go?");
    press(&mut app, &[Left]);
    click_text(&mut app, "↗ Port v1");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    click_text(&mut app, "Resume chat");
    click_text(&mut app, "Inspect");
    click_text(&mut app, "Cited  Port");
    click_text(&mut app, "Newest");
    assert_eq!(app.reader_revision(), Some(("Port".into(), 2)));
    click_text(&mut app, "My work");
    click_text(&mut app, "Resume chat");
    press(&mut app, &[Char('!')]);
    assert_eq!(app.chat.draft.text, "Can we still go!?");
    assert_eq!(app.chat.active_index(), Some(0));
    assert!(app.pending.is_none());
    assert_eq!(db.conversation(1).unwrap().turns.len(), 1);
}

#[test]
fn inspecting_a_citation_during_a_draft_survives_resize_comparison_and_back() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Original sailing at 22:40", &[]);
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    save(&mut app.db, "Port", 1, "New departure at 22:15", &[]);
    app.refresh_home().unwrap();
    app.paste("Can we still go?");
    press(&mut app, &[Left]);
    let original = draw(&mut app, 120, 25);
    click_at_size(&mut app, "↗ Port v1", 120, 25);
    let split = draw(&mut app, 120, 25);
    for phrase in [
        "Answer 1",
        "Last ferry",
        "Original sailing",
        "Newer version v2",
        "Can we still go?",
    ] {
        assert!(split.contains(phrase), "missing {phrase} in {split}");
    }
    assert!(!split.contains("New departure"));
    assert!(!split.contains("e Edit"));
    press(&mut app, &[Char('e')]);
    assert!(app.picker.is_none() && app.notice.contains("Newest"));
    for width in [60, 80, 119] {
        let single = draw(&mut app, width, 25);
        assert!(single.contains("Original sailing") && single.contains("Back to chat"));
        assert!(!single.contains("Last ferry"));
    }
    click_at_size(&mut app, "Compare", 120, 25);
    let diff = draw(&mut app, 120, 25);
    let at = app.db.saved_local("Port", 2).unwrap().unwrap();
    assert!(diff.contains(&format!("+ Later    {at} local")), "{diff}");
    assert!(diff.contains("Last ferry") && diff.contains("22:15") && diff.contains("Earlier"));
    click_at_size(&mut app, "Back", 120, 25);
    click_at_size(&mut app, "Newest", 120, 25);
    assert!(draw(&mut app, 120, 25).contains("New departure"));
    for width in [80, 120, 132] {
        assert!(draw(&mut app, width, 24).contains("e Edit passage"));
    }
    press(&mut app, &[Esc, Esc]);
    assert_eq!(draw(&mut app, 120, 25), original);
    press(&mut app, &[Char('!')]);
    assert_eq!(app.chat.draft.text, "Can we still go!?");
    assert!(app.pending.is_none());
}

#[test]
fn per_answer_sources_do_not_borrow_reads_from_a_later_turn() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Other", 0, "A second record", &[]);
    save(&mut app.db, "Port", 0, "Pier seven", &[]);
    let mut first = chat_exchange();
    first.opened.insert(
        0,
        notes::Source {
            key: "Other".into(),
            revision: 1,
        },
    );
    app.db.remember(&mut app.chat.history, first).unwrap();
    let mut next = chat_exchange();
    next.answer = "Later answer [[Port@1]]".into();
    app.db.remember(&mut app.chat.history, next).unwrap();
    app.paste("Still here?");
    click_at_size(&mut app, " Sources  ", 120, 28);
    let menu = draw(&mut app, 120, 28);
    assert!(menu.contains("Sources for this answer"), "{menu}");
    assert!(menu.find("Cited  Port").unwrap() < menu.find("Opened  Other").unwrap());
    press(&mut app, &[Enter]);
    let split = draw(&mut app, 120, 28);
    assert!(split.contains("Last ferry") && !split.contains("Later answer"));
    click_at_size(&mut app, "Resume chat", 120, 28);
    assert!(app.page == Page::Chat && app.trail.is_empty());
    assert_eq!(app.chat.draft.text, "Still here?");
}

#[test]
fn wide_review_keeps_the_answer_visible_and_places_apply_in_the_right_pane() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Programme", 0, "Friday 21:00.", &[]);
    save(&mut app.db, "Port", 0, "22:40", &[]);
    app.db
        .remember(&mut app.chat.history, programme_edit())
        .unwrap();
    app.paste("Keep me");
    click_at_size(&mut app, "Review edit", 120, 25);
    let preview = draw(&mut app, 120, 25);
    assert!(preview.contains("Ready for review.") && preview.contains("Friday 20:30."));
    assert!(
        app.targets
            .iter()
            .any(|(rect, t)| rect.x >= 60 && matches!(t, view::Target::Key(Char('a'))))
    );
    assert_eq!(app.db.read("Programme", None).unwrap().revision, 1);
    click_at_size(&mut app, "a Apply", 120, 25);
    assert_eq!(
        Notes::open(dir.path())
            .unwrap()
            .read("Programme", None)
            .unwrap()
            .text,
        "Friday 20:30."
    );
    assert_eq!(app.chat.draft.text, "Keep me");
}

#[test]
fn the_cursor_hover_and_keyboard_choice_are_visible_and_distinct() {
    use ratatui::style::Modifier;
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    app.refresh_home().unwrap();
    let mut term = Terminal::new(TestBackend::new(269, 66)).unwrap();
    let initial = term.draw(|frame| view::draw(frame, &mut app)).unwrap();
    let button = app
        .targets
        .iter()
        .find(|(_, t)| matches!(t, view::Target::Starter(0)))
        .unwrap()
        .0;
    let pos = (button.x + 2, button.y);
    let normal = initial.buffer[pos].style();
    let caret = term.get_cursor_position().unwrap();
    assert!(
        term.backend().buffer()[caret]
            .modifier
            .contains(Modifier::UNDERLINED)
    );

    let event = MouseEvent {
        kind: MouseEventKind::Moved,
        column: pos.0,
        row: pos.1,
        modifiers: KeyModifiers::NONE,
    };
    assert_eq!(app.hover_target(event), Some(button));
    let hovered = term
        .draw(|frame| {
            view::draw(frame, &mut app);
            view::hover(frame, &app, button);
        })
        .unwrap()
        .buffer[pos]
        .style();
    assert_ne!(hovered, normal);
    assert!(app.chat.focus == Focus::Draft);
    assert!(app.chat.draft.text.is_empty());
    press(&mut app, &[Down]);
    let selected = term.draw(|frame| view::draw(frame, &mut app)).unwrap();
    assert_ne!(selected.buffer[pos].style(), normal);
    assert_eq!(selected.buffer[(button.x, button.y)].symbol(), "▸");
    press(&mut app, &[Down, Esc]);
    assert!(app.chat.focus == Focus::Draft && app.chat.catchup.is_none());
    press(&mut app, &[Up, Down, Enter]);
    assert_eq!(app.chat.draft.text, "What’s happening?");
    assert!(app.chat.focus == Focus::Draft && app.pending.is_none());
}

#[test]
fn dragging_across_the_composer_stays_inside_the_draft() {
    let (_dir, mut app) = fresh();
    app.paste("Sailing\nFriday");
    let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
    let frame = term.draw(|frame| view::draw(frame, &mut app)).unwrap();
    let area = app
        .targets
        .iter()
        .find(|(_, t)| matches!(t, view::Target::Reader))
        .unwrap()
        .0;
    let mut selection = clipboard::Drag::new(area, area.x + 2, area.y);
    selection.extend(79, 23);
    assert_eq!(selection.text(frame.buffer), "iling\nFriday");
    let before = frame.buffer[(area.x + 2, area.y)].style();
    let highlighted = term
        .draw(|frame| {
            view::draw(frame, &mut app);
            view::highlight(frame, &app, &selection);
        })
        .unwrap();
    assert_ne!(highlighted.buffer[(area.x + 2, area.y)].style(), before);
    assert_eq!(highlighted.buffer[(area.x, area.y)].style(), before);
    assert_eq!(app.chat.draft.text, "Sailing\nFriday");
}

#[test]
fn library_controls_keep_their_scope_and_fit_at_terminal_widths() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Pier", 0, "Gate A", &[]);
    app.reload(None).unwrap();
    let screen = draw(&mut app, 80, 24);
    for label in ["Ask this note", "Resume chat", "Write article"] {
        assert!(screen.contains(label), "{label}");
    }
    assert!(draw(&mut app, 99, 28).contains("Sidebar"));
}

#[test]
fn switching_tabs_pauses_a_library_question_without_changing_the_chat_draft() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Ferry", &[]);
    app.refresh_home().unwrap();
    app.paste("Chat draft");
    press(&mut app, &[Esc, Char('a')]);
    app.paste("Only this note");
    for width in [42, 80, 120] {
        let header: String = draw(&mut app, width, 18)
            .chars()
            .take(width.into())
            .collect();
        assert!(
            header.contains("Catch up") && header.contains("Library"),
            "{header}"
        );
    }
    click_text(&mut app, "Ask");
    assert!(app.page == Page::Chat && app.prompt.is_none());
    assert_eq!(app.chat.draft.text, "Chat draft");
    click_text(&mut app, "Library");
    let screen = draw(&mut app, 80, 24);
    assert!(
        screen.contains("a Resume question") && screen.contains("Resume chat ›  Chat draft"),
        "{screen}"
    );
    press(&mut app, &[Char('a')]);
    assert_eq!(app.input.text, "Only this note");
    click_text(&mut app, "My work");
    assert!(app.in_work());
    press(&mut app, &[Esc, Char('a')]);
    assert_eq!(app.input.text, "Only this note");
    assert!(app.pending.is_none());
}

#[test]
fn first_run_setup_and_quick_actions_work_with_a_local_draft() {
    let (_dir, mut app) = fresh();
    let screen = draw(&mut app, 80, 24);
    assert!(
        screen
            .chars()
            .take(80)
            .collect::<String>()
            .contains("F1 Setup")
    );
    click_at_size(&mut app, "F1 Setup", 80, 24);
    assert!(draw(&mut app, 80, 24).contains("Effort"));
    press(&mut app, &[Esc, Tab, Tab]);
    assert!(app.chat.focus == Focus::Starter(0));
    press(&mut app, &[Esc]);
    app.paste("Friday\n22:40");
    click_at_size(&mut app, "Review note", 80, 24);
    assert_eq!(app.input.text, "\nFriday\n22:40");
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "Friday\n22:40");
    assert!(app.pending.is_none());
}

#[test]
fn latest_source_changes_while_reading_and_earlier_answers_stay_marked() {
    let (dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "22:40", &[]);
    app.refresh_home().unwrap();
    app.chat.history.turns.push(chat_exchange());
    click_at_size(&mut app, "↗ Port v1", 120, 28);
    let mut writer = Notes::open(dir.path()).unwrap();
    save(&mut writer, "Port", 1, "22:15", &[]);
    assert!(app.check_work());
    assert!(draw(&mut app, 120, 28).contains("Newer version v2"));
    press(&mut app, &[Char('C')]);
    assert!(draw(&mut app, 120, 28).contains("↗ Port v1"));
    press(&mut app, &[Esc, Esc]);
    #[cfg(target_os = "macos")]
    {
        press(&mut app, &[F(5)]);
        assert!(app.prompt.is_none() && app.notice.contains("Recheck"));
    }
    let mut reply = chat_exchange();
    reply.answer = "22:15 [[Port@2]]".into();
    reply.opened[0].revision = 2;
    app.chat.history.turns.push(reply);
    let screen = draw(&mut app, 100, 30);
    assert!(
        screen.contains("↗ Port v1↑") && screen.contains("↗ Port v2 "),
        "{screen}"
    );
    assert_eq!(screen.matches("! Sources").count(), 1);
}

#[test]
fn chats_opens_from_other_tabs_and_quit_counts_both_drafts() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Cinema", 0, "21:00", &[]);
    app.refresh_home().unwrap();
    app.paste("Global");
    for tab in ["My work", "Library"] {
        click_at_size(&mut app, tab, 80, 24);
        click_at_size(&mut app, "Chats", 80, 24);
        assert!(matches!(
            app.picker.as_ref().unwrap().kind,
            Kind::Chats { .. }
        ));
        press(&mut app, &[Esc]);
    }
    press(&mut app, &[Char('a')]);
    app.paste("Local");
    press(&mut app, &[Esc]);
    assert!(!app.can_quit());
    assert!(app.notice.contains("2 unsaved drafts"), "{}", app.notice);
}

#[test]
fn first_note_review_guards_changes_and_can_use_the_visible_title_suggestion() {
    let (_dir, mut app) = fresh();
    app.paste("Ferry at 22:40\nBring a ticket");
    control(&mut app, 's');
    assert!(app.input.text.contains("Bring a ticket"));
    press(&mut app, &[Tab, Char('!'), Esc]);
    assert!(app.notice.contains("discard") && app.input.text.ends_with("ticket!"));
    control(&mut app, 's');
    assert_eq!(
        app.db.read("Ferry at 22:40", None).unwrap().text,
        "Ferry at 22:40\nBring a ticket!"
    );
}

#[test]
fn wrapped_changes_retain_signs_and_status_actions_are_clickable() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, &"departure ".repeat(18), &[]);
    app.refresh_home().unwrap();
    app.chat.history.turns.push(chat_exchange());
    click_text(&mut app, "↗ Port v1");
    save(&mut app.db, "Port", 1, "new time", &[]);
    app.check_work();
    click_at_size(&mut app, "N Newest", 80, 24);
    assert_eq!(app.reader_revision(), Some(("Port".into(), 2)));
    press(&mut app, &[Char('C')]);
    let screen = draw(&mut app, 80, 24);
    for line in screen.chars().collect::<Vec<_>>().chunks(80) {
        let line: String = line.iter().collect();
        if line.contains("departure") {
            assert!(line.contains("− "), "{line}");
        }
    }
    press(&mut app, &[Esc, Esc, Esc, Esc, Char('c')]);
    app.paste("Untitled");
    press(&mut app, &[Esc]);
    click_at_size(&mut app, "c Resume draft", 80, 24);
    assert_eq!(app.input.text, "Untitled");
}

#[test]
fn one_menu_switches_destinations_without_moving_the_caret() {
    for (width, height) in [(42, 10), (80, 24), (120, 32)] {
        let (_dir, mut app) = fresh();
        save(&mut app.db, "Gate", 0, "B", &[]);
        app.refresh_home().unwrap();
        app.paste("What\ntime?");
        press(&mut app, &[Left]);
        for (key, destination) in [('2', CatchUp), ('3', Work), ('4', Library), ('1', Ask)] {
            control(&mut app, 'p');
            let menu = draw(&mut app, width, height);
            for item in ["1 Ask", "2 Catch up", "3 My work", "4 Library"] {
                assert!(menu.contains(item), "{menu}");
            }
            press(&mut app, &[Char(key)]);
            assert!(app.destination() == destination && app.picker.is_none());
        }
        press(&mut app, &[Char('!')]);
        assert_eq!(app.chat.draft.text, "What\ntime!?");
        assert!(app.pending.is_none());
    }
}

#[test]
fn ask_keeps_recent_notes_in_place_during_typing() {
    for (width, height) in [(80, 24), (120, 32)] {
        let (_dir, mut app) = fresh();
        save(&mut app.db, "Gate", 0, "B", &[]);
        app.refresh_home().unwrap();
        let before = draw(&mut app, width, height);
        let at = before[..before.find("Gate").unwrap()].chars().count();
        app.paste("Which pier?");
        let after = draw(&mut app, width, height);
        assert_eq!(after[..after.find("Gate").unwrap()].chars().count(), at);
        click_at_size(&mut app, "Gate", width, height);
        press(&mut app, &[Esc, Char('!')]);
        assert_eq!(app.chat.draft.text, "Which pier?!");
    }
}

#[test]
fn empty_catch_up_editor_never_opens_a_change() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Gate", 0, "B", &[]);
    press(&mut app, &[F(3), Tab, Enter]);
    assert!(app.chat.catchup.as_ref().unwrap().detail.is_none());
    assert!(app.chat.focus == Focus::Draft && app.pending.is_none());
    press(&mut app, &[BackTab, Enter]);
    assert!(app.chat.catchup.as_ref().unwrap().detail.is_some());
}

#[test]
fn current_citation_is_read_only_and_editing_starts_a_separate_revision() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Original sailing at 22:40", &[]);
    app.db
        .remember(&mut app.chat.history, chat_exchange())
        .unwrap();
    app.refresh_home().unwrap();
    click_at_size(&mut app, "↗ Port v1", 80, 24);
    for (width, height) in [(80, 24), (120, 32)] {
        let view = draw(&mut app, width, height);
        assert!(view.contains("v1 of 1 · Read only"), "{view}");
    }
    press(&mut app, &[Char('e')]);
    assert!(draw(&mut app, 80, 24).contains("new version"));
    press(&mut app, &[Esc]);
    assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
    assert_eq!(app.db.read("Port", None).unwrap().revision, 1);
}

#[test]
fn compact_layout_keeps_the_active_tab_and_focused_action_visible() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Dock", 0, "Friday", &[]);
    app.refresh_home().unwrap();
    app.paste("Line one\nLine two\nLine three\nLine four");
    for title in [
        "Ctrl+E Edit a document",
        "F9 Save as note",
        "F4 Find in notes",
    ] {
        press(&mut app, &[BackTab]);
        let frame = draw(&mut app, 42, 10);
        assert!(frame.contains(&format!("▸ {title}")), "{frame}");
        let header: String = frame.chars().take(42).collect();
        assert!(
            header.contains("▸Ask") && header.contains("^P More"),
            "{header}"
        );
    }
}

#[test]
fn first_save_hint_stays_with_the_question_editor() {
    let (_dir, mut app) = fresh();
    app.paste("Pear season");
    press(&mut app, &[Enter]);
    control(&mut app, 's');
    assert!(draw(&mut app, 80, 24).contains("Ask a question below"));
    click_at_size(&mut app, "Pear season", 80, 24);
    let frame = draw(&mut app, 80, 24);
    assert!(frame.contains("Read only"));
    assert!(!frame.contains("Ask a question below"));
}
