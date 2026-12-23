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
        assert!(app.handle(KeyEvent::from(code), 24).unwrap().is_none());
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
