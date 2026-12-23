//! Every call launches the shipped binary, so no in-memory state survives a command.
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::TempDir;

struct Workspace(TempDir);

impl Workspace {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn run(&self, args: &[&str], input: &str, status: i32) -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
            .env_clear()
            .current_dir(self.0.path())
            .args(["--data-dir", "."])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        eprintln!(
            "brn2 {args:?} -> {} {}{}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(status), "{args:?}");
        let (payload, empty) = if status == 0 {
            (&out.stdout, &out.stderr)
        } else {
            (&out.stderr, &out.stdout)
        };
        assert!(empty.is_empty());
        serde_json::from_slice(payload).expect("one JSON result")
    }
}

#[test]
fn late_edit_cannot_erase_the_new_delivery_date() {
    let w = Workspace::new();
    let note = "Delivery on 22 November.\n";
    assert_eq!(
        w.run(&["save", "delivery", "0"], note, 0),
        json!({"key":"delivery","revision":1})
    );
    assert_eq!(
        w.run(&["read", "delivery"], "", 0),
        json!({"key":"delivery","revision":1,"text":note})
    );
    let new = "Delivery on 29 November.\n";
    assert_eq!(w.run(&["save", "delivery", "1"], new, 0)["revision"], 2);
    assert_eq!(
        w.run(&["save", "delivery", "1"], "Old draft", 3)["error"],
        "stale"
    );
    assert_eq!(
        w.run(&["read", "delivery"], "", 0),
        json!({"key":"delivery","revision":2,"text":new})
    );
}

#[test]
fn restore_creates_a_revision_and_keeps_later_work_recoverable() {
    let w = Workspace::new();
    w.run(&["save", "draft", "0"], "Õun 🍎\n", 0);
    w.run(&["save", "draft", "1"], "Second", 0);
    w.run(&["restore", "draft", "1", "1"], "", 3);
    assert_eq!(w.run(&["read", "draft"], "", 0)["text"], "Second");
    assert_eq!(w.run(&["restore", "draft", "1", "2"], "", 0)["revision"], 3);
    assert_eq!(w.run(&["read", "draft"], "", 0)["text"], "Õun 🍎\n");
    w.run(&["restore", "draft", "2", "3"], "", 0);
    assert_eq!(w.run(&["read", "draft"], "", 0)["text"], "Second");
}

#[test]
fn separate_workspaces_and_missing_revisions_stay_separate() {
    let a = Workspace::new();
    let b = Workspace::new();
    a.run(&["save", "entry", "0"], "Private", 0);
    assert_eq!(b.run(&["read", "entry"], "", 4)["error"], "missing");
    b.run(&["save", "entry", "0"], "Public", 0);
    assert_eq!(
        b.run(&["restore", "entry", "99", "1"], "", 4)["error"],
        "missing"
    );
    assert_eq!(b.run(&["read", "entry"], "", 0)["text"], "Public");
    assert_eq!(a.run(&["read", "entry"], "", 0)["text"], "Private");
}

#[test]
fn no_implicit_workspace() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .current_dir(dir.path())
        .args(["save", "draft", "0"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        serde_json::from_slice::<Value>(&out.stderr).unwrap()["error"],
        "usage"
    );
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}
