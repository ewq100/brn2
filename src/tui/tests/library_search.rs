use super::*;

#[test]
fn quote_the_selected_passage_into_a_question_without_changing_scope_or_sending() {
    let (_dir, mut app) = fresh();
    let text = format!(
        "Sunday only\nDepot B3 {}Depot T8 for Friday.  \nAnother passenger",
        "x ".repeat(350)
    );
    save(&mut app.db, "Ticket", 0, &text, &[]);
    save(&mut app.db, "Other", 0, "Depot private", &[]);
    app.refresh_home().unwrap();
    app.set_scope(notes::ChatScope::Notes(vec!["Ticket".into()]));
    app.paste("Where should I go?");
    press(&mut app, &[F(4)]);
    app.paste("depot");
    press(&mut app, &[Enter, Enter]);
    click_at_size(&mut app, "Next", 42, 10);
    click_at_size(&mut app, "Quote passage", 42, 10);
    assert!(app.page == Page::Chat && app.pending.is_none());
    assert_eq!(app.chat.scope(), "Ticket");
    assert_eq!(app.chat.own_draft(), "Where should I go?");
    let draft = &app.chat.draft.text;
    assert!(
        draft.contains("[[Ticket@1]]") && draft.ends_with("Depot T8 for Friday."),
        "{draft}"
    );
    assert!(!draft.contains("B3") && !draft.contains("Sunday") && !draft.contains("passenger"));
    assert!(app.chat.has_quote());
    click_at_size(&mut app, "Remove quote", 42, 10);
    assert_eq!(app.chat.draft.text, "Where should I go?");
    assert!(app.marked.is_empty());
}

#[test]
fn a_quote_cannot_cross_the_current_scope_or_silently_switch_to_a_newer_version() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Ticket", 0, "Depot T8", &[]);
    save(&mut app.db, "Other", 0, "Schedule", &[]);
    app.reload(Some("Ticket")).unwrap();
    app.set_scope(notes::ChatScope::Notes(vec!["Other".into()]));
    press(&mut app, &[Char('f')]);
    app.paste("Depot");
    press(&mut app, &[Enter]);
    assert!(!draw(&mut app, 90, 22).contains("Quote passage"));
    press(&mut app, &[Char('J')]);
    assert!(app.page == Page::Note && app.chat.draft.text.is_empty());
    app.set_scope(notes::ChatScope::Notes(vec!["Ticket".into()]));
    assert!(draw(&mut app, 90, 22).contains("Quote passage"));
    save(&mut app.db, "Ticket", 1, "Gate Q29", &[]);
    press(&mut app, &[Char('J')]);
    assert!(app.notice.contains("Compare"), "{}", app.notice);
    assert!(app.page == Page::Note && app.chat.draft.text.is_empty());
}

#[test]
fn mouse_can_find_inside_the_open_note_without_replacing_library_results() {
    let (_dir, mut app) = in_library();
    save(
        &mut app.db,
        "Schedule",
        0,
        &format!("Friday\n{}West gate", "·\n".repeat(90)),
        &[],
    );
    save(&mut app.db, "Team", 0, "Friday", &[]);
    press(&mut app, &[Char('/')]);
    app.paste("Friday");
    press(&mut app, &[Enter]);
    assert_eq!(app.keys.len(), 2);
    click_at_size(&mut app, "More", 42, 10);
    app.paste("Find here");
    click_at_size(&mut app, "Find here ·", 42, 10);
    app.paste("West gate");
    click_at_size(&mut app, "Enter Find", 42, 10);
    let shown = draw(&mut app, 42, 10);
    assert!(
        shown.contains("West gate") && shown.contains("Match 1/1"),
        "{shown}"
    );
    assert_eq!(app.terms(), ["Friday"]);
    assert_eq!(app.keys.len(), 2);
}

#[test]
fn narrow_results_keep_the_passage_visible_even_for_long_email_names() {
    let (_dir, mut app) = fresh();
    let receipt = "email-2026-07-14-communications-department-printer-booking-85";
    save(&mut app.db, receipt, 0, "Pickup from Bay 17", &[]);
    save(&mut app.db, "Ticket", 0, "Pickup from Bay 3", &[]);
    app.refresh_home().unwrap();
    press(&mut app, &[F(4)]);
    app.paste("pickup");
    press(&mut app, &[Enter]);
    let hits = draw(&mut app, 42, 10);
    assert!(
        hits.contains("Bay 17") && hits.contains("Bay 3") && hits.contains("85"),
        "{hits}"
    );
    app.paste("printer");
    click_at_size(&mut app, "Bay 17", 42, 10);
    assert_eq!(app.reader_revision(), Some((receipt.to_owned(), 1)));
    press(&mut app, &[Esc]);
    assert!(app.page == Page::Chat && app.pending.is_none());
}

#[test]
fn find_a_passage_in_the_current_project_without_leaving_a_draft() {
    let (_dir, mut app) = fresh();
    let text = format!(
        "{}Take the Ámber pass to Lantern Hall.",
        "list\n".repeat(75)
    );
    save(&mut app.db, "Ticket", 0, &text, &[]);
    save(&mut app.db, "Address", 0, "Lantern Road", &[]);
    save(&mut app.db, "Personal", 0, "Ámber Lantern private", &[]);
    app.refresh_home().unwrap();
    let project = app
        .db
        .save_project("Visit", vec!["Ticket".into(), "Address".into()])
        .unwrap();
    app.set_scope(notes::ChatScope::Project(project));
    app.paste("What should I bring?");
    click_at_size(&mut app, "Find in notes", 42, 10);
    app.paste("lantern A\u{301}mber");
    click_at_size(&mut app, "All words", 42, 10);
    click_at_size(&mut app, "Search", 42, 10);
    let results = draw(&mut app, 42, 10);
    assert!(
        results.contains("Ticket") && !results.contains("Personal") && !results.contains("Address"),
        "{results}"
    );
    save(&mut app.db, "Ticket", 1, "New pass", &[]);
    click_at_size(&mut app, "Ticket", 42, 10);
    assert_eq!(app.reader_revision(), Some(("Ticket".into(), 1)));
    assert!(draw(&mut app, 42, 10).contains("Ámber pass"));
    press(&mut app, &[Esc]);
    assert_eq!(app.chat.draft.text, "What should I bring?");
    assert_eq!(app.chat.scope(), "Visit");
    assert!(app.page == Page::Chat && app.pending.is_none() && app.marked.is_empty());
}

#[test]
fn command_picker_filters_and_note_jump_includes_older_notes() {
    let (_dir, mut app) = in_library();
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
fn sibling_attachment_keys_stay_distinct_at_80_columns() {
    let (_dir, mut app) = in_library();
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
    let home = draw(&mut app, 60, 24);
    assert!(home.contains("· outlook-7…99d-pdf-1"));
    assert!(home.contains("· outlook-7…99d-pdf-3"));
    assert!(home.contains("· shipment…e\u{301}-1234567"));
    let wide = draw(&mut app, 80, 24);
    assert!(wide.contains(first) && wide.contains(third));
    press(&mut app, &[Down, Enter]);
    assert_eq!(app.key(), Some(third));
    assert!(draw(&mut app, 80, 24).contains("Shipping report"));
}

#[test]
fn narrow_pickers_keep_suffixes_and_choose_the_full_key() {
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    click(&mut app, "1 Back to start", left);
    assert!(app.trail.is_empty() && app.page == Page::Note);
    click(&mut app, "2 Sources", left);
    assert!(app.page == Page::Sources);
    click(&mut app, "Current   Order", MouseEventKind::ScrollDown);
    assert_eq!(app.scroll, 3);
    click(&mut app, "· Order", left);
    assert_eq!(app.key(), Some("Order"));
    click(&mut app, "More", left);
    click(&mut app, "Capture a note", left);
    assert!(app.prompt == Some(Prompt::Write(Writing::Capture)));
}

#[test]
fn narrow_library_can_sort_and_filter_by_last_save_without_losing_the_question() {
    let (_dir, mut app) = fresh();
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
    let (_dir, mut app) = fresh();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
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
    let (_dir, mut app) = in_library();
    save(
        &mut app.db,
        "brief",
        0,
        "# Order AX-729\nTrack the ferry",
        &[],
    );
    let raw = "- [x] **Arrived**\n[1] 3 * 4 = `12` [[Põhja@1]] **OK**\nAn unmatched ** stays";
    save(&mut app.db, "Status", 0, raw, &[]);
    press(&mut app, &[Char('R')]);
    let screen = draw(&mut app, 80, 24);
    assert!(screen.contains("✓  Arrived") && screen.contains("Order AX-729"));
    assert!(screen.contains("[1] 3 * 4 = 12 [[Põhja@1]] OK"));
    assert!(screen.contains("An unmatched ** stays"));
    press(&mut app, &[Char('m'), Char('b')]);
    let screen = draw(&mut app, 80, 24);
    assert!(raw.lines().all(|l| screen.contains(l)) && !screen.contains("╭ Library"));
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

#[test]
fn narrow_library_actions_reach_the_writer_and_return_to_the_unsent_question() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Dock", 0, "Gate A", &[]);
    let click = |app: &mut App, label| click_at_size(app, label, 42, 10);
    app.paste("When should I leave?");
    click(&mut app, "Library");
    click(&mut app, "More");
    app.paste("write");
    click(&mut app, "Write a cited article");
    assert!(app.prompt == Some(Prompt::Article));
    click(&mut app, "Cancel");
    click(&mut app, "More");
    click(&mut app, "Ask BRN");
    assert!(app.page == Page::Chat);
    assert_eq!(app.chat.draft.text, "When should I leave?");
    assert!(app.pending.is_none());
}

#[test]
fn results_return_to_the_match_and_editing_starts_on_its_paragraph() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Dock", 0, "Friday", &[]);
    save(
        &mut app.db,
        "Dock",
        1,
        "# Schedule\n\nLast ferry at 22:40",
        &[],
    );
    app.refresh_home().unwrap();
    press(&mut app, &[F(4)]);
    app.paste("ferry");
    press(&mut app, &[Enter, Enter]);
    click_at_size(&mut app, "Edit passage", 80, 24);
    assert_eq!(app.picker.as_ref().unwrap().selected, 1);
    press(&mut app, &[Esc]);
    click_at_size(&mut app, "F4 Results", 80, 24);
    assert!(draw(&mut app, 80, 24).contains("Matching notes"));
    press(&mut app, &[Enter]);
    assert_eq!(app.reader_revision(), Some(("Dock".into(), 2)));
}

#[test]
fn search_previews_keep_the_first_word_intact() {
    let (_dir, mut app) = fresh();
    let text = format!(
        "North Pier harbour\nThe last ferry leaves at 22:40. {}",
        "More text. ".repeat(20)
    );
    save(&mut app.db, "Notice", 0, &text, &[]);
    app.refresh_home().unwrap();
    press(&mut app, &[F(4)]);
    assert!(draw(&mut app, 80, 24).contains("Notice"));
    app.paste("ferry");
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 80, 24).contains("…The last ferry"));
}

#[test]
fn results_own_the_enter_hint_even_when_reopened_over_a_draft() {
    let (_dir, mut app) = fresh();
    save(&mut app.db, "Port", 0, "Last ferry at 22:40", &[]);
    app.refresh_home().unwrap();
    app.paste("Pending");
    press(&mut app, &[F(4)]);
    app.paste("ferry");
    press(&mut app, &[Enter]);
    for _ in 0..2 {
        for (width, height) in [(80, 24), (120, 32)] {
            let frame = draw(&mut app, width, height);
            assert!(
                !frame.contains("Enter Search") && !frame.contains("Enter send"),
                "{frame}"
            );
            assert!(frame.contains("Enter Open") && frame.contains("Matching notes · ferry"));
        }
        press(&mut app, &[Enter]);
        assert_eq!(app.reader_revision(), Some(("Port".into(), 1)));
        assert_eq!(app.chat.draft.text, "Pending");
        assert!(app.pending.is_none());
        press(&mut app, &[F(4)]);
    }
}

#[test]
fn library_shows_titles_and_reader_controls_at_eighty_columns() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Ferry times for Friday", 0, "22:40", &[]);
    app.reload(None).unwrap();
    let screen = draw(&mut app, 80, 24);
    for label in [
        "Ferry times for Friday",
        "T Tasks",
        "f Find here",
        "* Pin",
        "l Links",
    ] {
        assert!(screen.contains(label), "{label} missing in {screen}");
    }
    click_at_size(&mut app, "f Find here", 80, 24);
    assert!(app.prompt == Some(Prompt::Within));
}
