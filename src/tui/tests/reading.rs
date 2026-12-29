use super::*;

#[test]
fn browse_review_search_and_choose_agent_without_sending() {
    let (_dir, mut app) = in_library();
    assert!(draw(&mut app, 90, 24).contains("Welcome"));
    save(&mut app.db, "Delivery", 0, "22 November", &[]);
    save(&mut app.db, "Reply", 0, "Thanks", &[("Delivery", 1)]);
    save(&mut app.db, "Private", 0, "unrelated", &[]);
    save(&mut app.db, "Delivery", 1, "30 November", &[]);
    press(&mut app, &[Char('R')]);
    let screen = draw(&mut app, 90, 24);
    assert!(screen.contains("ATTENTION  1") && screen.contains("Delivery changed"));
    press(&mut app, &[Char('s')]);
    let sources = draw(&mut app, 90, 24);
    assert!(sources.contains("22 November") && sources.contains("30 November"));
    press(
        &mut app,
        &[
            Esc,
            Char(' '),
            Down,
            Char(' '),
            Char('a'),
            F(1),
            Down,
            Enter,
        ],
    );
    let scope = draw(&mut app, 62, 18);
    assert!(scope.contains("Ask kiro") && scope.contains("Delivery") && scope.contains("Reply"));
    assert!(!scope.contains("Private"));
    press(
        &mut app,
        &[Esc, Esc, Char('/'), Char('3'), Char('0'), Enter],
    );
    assert_eq!(app.keys, ["Delivery"]);
    assert_eq!(app.scope(), ["Delivery"]);
    assert!(app.pending.is_none());
}

#[test]
fn scroll_wrapped_text_resize_and_signal_stop() {
    let (_dir, mut app) = in_library();
    save(
        &mut app.db,
        "Long",
        0,
        &format!("{}\nLast line", "Content ".repeat(600)),
        &[],
    );
    press(&mut app, &[Char('R'), Enter, End]);
    assert!(draw(&mut app, 50, 12).contains("Last line"));
    assert!(draw(&mut app, 30, 6).contains("Enlarge"));
    press(&mut app, &[Home]);
    assert!(draw(&mut app, 80, 24).contains("Content"));
    app.pending = Some(std::thread::spawn(|| {
        Ok(serde_json::json!({"answer":"Late answer"}))
    }));
    press(&mut app, &[Char('x')]);
    assert!(app.progress.cancel.load(Ordering::Relaxed));
    finish_turn(&mut app);
    assert_eq!(app.answer, "Stopped.");
}

#[test]
fn end_and_search_reach_the_last_row_beyond_65535() {
    let (_dir, mut app) = in_library();
    let text = format!("{}ZRX-401 from dock 73Q", "Item 000000\n".repeat(70_000));
    save(&mut app.db, "Big", 0, &text, &[]);
    save(&mut app.db, "Summary", 0, "See [[Big@1]]", &[]);
    app.reload(Some("Big")).unwrap();
    press(&mut app, &[Enter, End]);
    let end = draw(&mut app, 42, 10);
    press(&mut app, &[Char('l'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("See [[Big@1]]"));
    press(&mut app, &[Esc]);
    assert_eq!(draw(&mut app, 42, 10), end);
    press(&mut app, &[Home, Esc, Char('/')]);
    app.paste("ZRX-401");
    press(&mut app, &[Enter]);
    let search = draw(&mut app, 98, 26);
    assert_eq!(app.find.hits, 1);
    assert!(search.contains("ZRX-401 from dock 73Q"), "{search}");
    assert!(
        end.contains("ZRX-401 from dock 73Q") && end.contains("100%"),
        "{end}"
    );
}

#[test]
fn a_phrase_at_the_boundary_of_two_large_reader_chunks_is_one_match() {
    let (_dir, mut app) = in_library();
    let text = format!(
        "{}North Pier {}",
        "x".repeat(32_762),
        "abcdefghijkl ".repeat(66_000)
    );
    save(&mut app.db, "Big", 0, &text, &[]);
    press(&mut app, &[Char('/')]);
    app.paste("north pier");
    press(&mut app, &[Enter]);
    let screen = draw(&mut app, 42, 10);
    assert_eq!(app.find.hits, 1, "{screen}");
    assert!(
        screen.contains("North") && screen.contains("Pier"),
        "{screen}"
    );
}

#[test]
fn large_source_changes_wrap_again_after_resize_and_switch_to_full_evidence() {
    let (_dir, mut app) = in_library();
    let report = |key| {
        (0..1600).map(|i|format!("{key}-{i} · Põhja harbour. New schedules and boarding requirements for passengers.\n")).collect::<String>()
    };
    save(&mut app.db, "Schedule", 0, &report("Old"), &[]);
    save(
        &mut app.db,
        "Guide",
        0,
        "Read the port notice",
        &[("Schedule", 1)],
    );
    save(&mut app.db, "Schedule", 1, &report("New"), &[]);
    app.reload(Some("Guide")).unwrap();
    press(&mut app, &[Char('s')]);
    assert!(draw(&mut app, 109, 23).contains("Old-0"));
    for (width, height) in [(42, 10), (80, 20), (121, 30), (42, 10)] {
        draw(&mut app, width, height);
        press(&mut app, &[End]);
        let last = draw(&mut app, width, height);
        assert!(last.contains("New-1599") && last.contains("100%"), "{last}");
        press(&mut app, &[Home]);
        assert!(draw(&mut app, width, height).contains("Old-0"));
    }
    press(&mut app, &[Char('f')]);
    let full = draw(&mut app, 100, 24);
    assert!(full.contains("Used   Schedule") && full.contains("Old-0"));
    press(&mut app, &[Char('f'), Esc, Char('C')]);
    assert!(app.comparison.is_none());
}

#[test]
fn search_reaches_the_end_of_one_very_long_wrapped_paragraph() {
    let (_dir, mut app) = in_library();
    let text = format!("{}Dock 73Q", "abcdefghijkl ".repeat(66_000));
    save(&mut app.db, "Big", 0, &text, &[]);
    press(&mut app, &[Char('/')]);
    app.paste("Dock");
    press(&mut app, &[Enter]);
    let screen = draw(&mut app, 42, 10);
    assert!(app.scroll > usize::from(u16::MAX));
    assert!(screen.contains("Dock 73Q"), "{screen}");
}

#[test]
fn find_reveals_wrapped_matches_and_explains_escape() {
    let (_dir, mut app) = in_library();
    let text = format!(
        "{}Gate 7 north\n{}GATE 7 west",
        "early\n".repeat(50),
        "other ".repeat(120)
    );
    save(&mut app.db, "Order", 0, &text, &[]);
    press(&mut app, &[Char('/')]);
    for c in "gate 7".chars() {
        press(&mut app, &[Char(c)]);
    }
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 80, 18).contains("Gate 7 north"));
    press(&mut app, &[Char(']'), Enter]);
    let screen = draw(&mut app, 58, 14);
    assert!(screen.contains("GATE 7 west") && screen.contains("Esc Back"));
    press(&mut app, &[Esc]);
    assert!(draw(&mut app, 80, 18).contains("Clear search"));
    press(&mut app, &[Char('[')]);
    assert!(draw(&mut app, 80, 18).contains("Gate 7 north"));
    press(&mut app, &[Esc]);
    assert!(app.query.is_none());
}

#[test]
fn comparison_leads_with_edits_and_keeps_full_evidence_available() {
    let (_dir, mut app) = in_library();
    let before = format!("Introduction\n{}Gate 7\n", "unchanged\n".repeat(100));
    save(&mut app.db, "Report", 0, &before, &[]);
    save(&mut app.db, "Reply", 0, "Draft", &[("Report", 1)]);
    save(&mut app.db, "Report", 1, &before.replace("7", "8"), &[]);
    press(&mut app, &[Char('R'), Char('s')]);
    let diff = draw(&mut app, 80, 20);
    assert!(diff.contains("Line 102"));
    assert!(diff.contains("− Gate 7") && diff.contains("+ Gate 8"));
    press(&mut app, &[Char('f')]);
    assert!(draw(&mut app, 80, 20).contains("Introduction"));
}

#[test]
fn canonically_equivalent_clues_point_at_the_original_characters_in_notes_and_chats() {
    let (_dir, mut app) = fresh();
    let key = "Po\u{303}hja";
    let answer = "A\u{30a}lesund · Café · A\u{30a}lesund.";
    save(&mut app.db, key, 0, answer, &[]);
    let mut first = chat_exchange();
    first.answer = answer.into();
    app.db.remember(&mut app.chat.history, first).unwrap();
    let results = app.db.recall(&["ÅLESUND".into()], None).unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].preview, answer);
    press(&mut app, &[Esc, Char('@')]);
    app.paste("Põhja");
    press(&mut app, &[Enter, Char('/')]);
    app.paste("ÅLESUND Cafe\u{301}");
    press(&mut app, &[Tab, Enter]);
    assert_eq!(app.key(), Some(key));
    assert!(draw(&mut app, 90, 22).contains("Match 1/3"));
    let mut scope = app.db.snapshot(&[key.to_owned()]).unwrap();
    let result = app.db.library_tool(
        &mut scope,
        "search",
        &serde_json::json!({"query":"PÕHJA","also":["Ålesund","Cafe\u{301}"]}),
    );
    assert_eq!(result["matches"][0]["key"], key);
    assert!(scope.opened.is_empty());
}

#[test]
fn unicode_matches_keep_original_byte_boundaries_and_display_style() {
    let text = "İ ÖÖ école e\u{301}";
    let ranges = search::ranges(text, &["ö"]);
    assert_eq!(
        ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
        ["Ö", "Ö"]
    );
    assert_eq!(&text[search::ranges(text, &["i"])[0].clone()], "İ");
    assert_eq!(&text[search::ranges(text, &["e"])[1].clone()], "e\u{301}");
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, text, &[]);
    press(&mut app, &[Char('/'), Char('ö'), Enter]);
    let mut term = Terminal::new(TestBackend::new(80, 20)).unwrap();
    let frame = term.draw(|frame| view::draw(frame, &mut app)).unwrap();
    let matches: Vec<_> = frame
        .buffer
        .content()
        .iter()
        .filter(|c| c.symbol() == "Ö")
        .collect();
    assert_eq!(matches.len(), 2);
    assert_ne!(matches[0].bg, matches[1].bg);
}

#[test]
fn clues_touching_the_same_grapheme_make_one_highlight() {
    let line = "İx";
    let hits = search::ranges(line, &["i", "\u{307}x"]);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0], 0..line.len());
    let line = "e\u{301} and õ";
    let hits = search::ranges(line, &["e", "õ"]);
    assert_eq!(hits.len(), 1);
    assert_eq!(&line[hits[0].clone()], "õ");
}

#[test]
fn markdown_paragraphs_flow_in_library_and_catch_up_but_keep_explicit_breaks() {
    let (_dir, mut app) = in_library();
    let raw = "# Friday\n\nOther times, including\n20:45, need clearance.  \nCheck first.\n\n- One\n- Two\n\n```\nfirst\nsecond\n```";
    save(&mut app.db, "Cinema", 0, raw, &[]);
    app.reload(None).unwrap();
    for screen in [draw(&mut app, 98, 30), {
        press(&mut app, &[Char('Q'), F(3), Enter]);
        draw(&mut app, 98, 30)
    }] {
        assert!(screen.contains("including 20:45"), "{screen}");
        assert!(!screen.contains("clearance. Check") && !screen.contains("first second"));
        assert!(!screen.contains("One - Two"));
    }
    press(&mut app, &[Esc, Esc, Esc, Char('m')]);
    assert!(!draw(&mut app, 98, 30).contains("including 20:45"));
    assert_eq!(app.db.read("Cinema", None).unwrap().text, raw);
}
