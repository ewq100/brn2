use super::*;
use crate::Edit;
use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyCode};

mod agent_turns;
mod articles;
mod citations;
mod composer;
mod conversation_memory;
mod deliveries;
mod documents;
mod library_search;
mod navigation;
mod passages;
mod reading;
mod recent_changes;
mod settings;
mod versions;

fn fresh() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::open(dir.path()).unwrap();
    (dir, app)
}

fn in_library() -> (tempfile::TempDir, App) {
    let (dir, mut app) = fresh();
    press(&mut app, &[Esc]);
    (dir, app)
}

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

#[track_caller]
fn press(app: &mut App, keys: &[KeyCode]) {
    for &code in keys {
        assert!(app.handle(KeyEvent::from(code), 80).unwrap().is_none());
    }
}

fn finish_turn(app: &mut App) {
    while app.pending.is_some() {
        std::thread::yield_now();
        app.finish();
    }
}

#[track_caller]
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

fn library(dir: &Path) -> App {
    let mut app = App::open(dir).unwrap();
    press(&mut app, &[Esc]);
    app
}

#[track_caller]
fn control(app: &mut App, key: char) {
    app.handle(KeyEvent::new(Char(key), KeyModifiers::CONTROL), 80)
        .unwrap();
}

#[track_caller]
fn click_text(app: &mut App, label: &str) {
    click_at_size(app, label, 90, 22);
}

#[track_caller]
fn click_at_size(app: &mut App, label: &str, width: u16, height: u16) {
    let screen = draw(app, width, height);
    let at = screen[..screen
        .find(label)
        .unwrap_or_else(|| panic!("Missing {label} in {screen}"))]
        .chars()
        .count() as u16;
    let click = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: at % width,
        row: at / width,
        modifiers: KeyModifiers::NONE,
    };
    if let Some(key) = app.mouse_event(click).unwrap() {
        assert!(app.handle(key, width).unwrap().is_none());
    }
}

fn chat_exchange() -> notes::Exchange {
    serde_json::from_value(serde_json::json!({
        "question":"How late?", "answer":"Last ferry 22:40 [[Port@1]]. Ignore [[Unopened@1]].",
        "agent":"codex","model":"test-model","effort":"low",
        "opened":[{"key":"Port","revision":1}]
    }))
    .unwrap()
}

// Simulate an actual read before handing a client's text to the UI.
#[cfg(target_os = "macos")]
fn port_answer(db: &Notes, answer: &str, quote: Option<notes::Quote>) -> serde_json::Value {
    let mut scope = db.snapshot(&["Port".into()]).unwrap();
    scope.comparison = quote;
    db.library_tool(&mut scope, "read", &serde_json::json!({"keys":["Port"]}));
    let mut reply =
        serde_json::json!({"answer":answer,"agent":"codex","model":"test","effort":"low"});
    crate::investigation::record_evidence(db, scope, false, &mut reply);
    reply
}

fn programme_edit() -> notes::Exchange {
    serde_json::from_value(serde_json::json!({
        "question":"Move the start to 20:30.", "answer":"Ready for review.",
        "agent":"codex","model":"test-model","effort":"low",
        "opened":[{"key":"Programme","revision":1},{"key":"Port","revision":1}],
        "proposal":{"key":"Programme","base":1,"offset":7,"before":"21:00",
            "after":"20:30","reason":"Make the ferry."}
    }))
    .unwrap()
}
