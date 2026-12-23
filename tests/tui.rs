mod common;
use common::Workspace;

#[test]
fn tui_requires_a_terminal_before_creating_a_library() {
    let w = Workspace::new();
    let error = w.run(&["tui"], "", 2);
    assert_eq!(error["error"], "input");
    assert!(!w.dir.path().join("brn2.sqlite3").exists());
}
