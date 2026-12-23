use super::*;
use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyCode};

fn draw(app: &mut App, width: u16, height: u16) -> String {
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    let frame = term.draw(|frame| view::draw(frame, app)).unwrap();
    frame
        .buffer
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

fn press(app: &mut App, keys: &[KeyCode]) {
    for &code in keys {
        assert!(app.handle(KeyEvent::from(code), 80, 24).unwrap().is_none());
    }
}

fn save(db: &mut Notes, key: &str, base: i64, text: &str, inputs: &[(&str, i64)]) {
    db.edit(
        key,
        base,
        Edit::Save {
            body: text.into(),
            file: None,
        },
        inputs,
    )
    .unwrap();
}

#[test]
fn browse_review_search_and_choose_agent_without_sending() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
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
    press(&mut app, &[Esc, Char(' '), Down, Char(' '), Char('a'), Tab]);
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
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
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
    assert!(app.cancel.load(Ordering::Relaxed));
    while app.pending.is_some() {
        std::thread::yield_now();
        app.finish();
    }
    assert_eq!(app.answer, "Stopped.");
}

#[test]
#[cfg(target_os = "macos")]
fn a_stopped_article_never_saves_a_late_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Delivery", 0, "22 November", &[]);
    press(&mut app, &[Char('R'), Char('w'), Char('A'), Enter]);
    assert!(draw(&mut app, 90, 24).contains("Write with codex  /  A"));
    press(&mut app, &[Esc]);
    for stop in [true, false] {
        app.cancel.store(stop, Ordering::Relaxed);
        app.article = Some(
            crate::knowledge::Article::prepare(&mut app.db, "A", &["Delivery".into()], "Summarize")
                .unwrap(),
        );
        app.pending = Some(std::thread::spawn(|| {
            Ok(
                serde_json::json!({"answer":"# Report\n\n22 November [[Delivery@1]].","opened":[{"key":"Delivery","revision":1}]}),
            )
        }));
        while app.pending.is_some() {
            std::thread::yield_now();
            app.finish();
        }
        assert_eq!(app.db.read("A", None).is_err(), stop);
    }
}

#[test]
fn find_reveals_wrapped_matches_and_explains_escape() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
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
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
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

fn control(app: &mut App, key: char) {
    app.handle(KeyEvent::new(Char(key), KeyModifiers::CONTROL), 80, 24)
        .unwrap();
}

#[test]
fn capture_resumes_rejects_a_collision_and_reopens_with_multiline_text() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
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
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
    save(&mut app.db, "Order", 0, "Gate 7", &[]);
    press(&mut app, &[Char('R'), Char('a')]);
    app.paste("A🙂e\u{301}?");
    press(&mut app, &[Left, Backspace, Backspace, Char('B'), End]);
    control(&mut app, 'n');
    app.paste("Two\r\nThree");
    press(&mut app, &[Tab]);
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
fn unicode_matches_keep_original_byte_boundaries_and_display_style() {
    let text = "İ ÖÖ école e\u{301}";
    let ranges = search::ranges(text, "ö");
    assert_eq!(
        ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
        ["Ö", "Ö"]
    );
    assert_eq!(&text[search::ranges(text, "i")[0].clone()], "İ");
    assert_eq!(&text[search::ranges(text, "e")[1].clone()], "e\u{301}");
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::open(dir.path()).unwrap();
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
