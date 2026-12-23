#![cfg(unix)]
mod common;

use common::Workspace;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

fn session(w: &Workspace, commands: &str, script: &str) -> String {
    let editor = w.dir.path().join("test-editor");
    std::fs::write(&editor, format!("#!/bin/sh\nset -e\n{script}\n")).unwrap();
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .current_dir(w.dir.path())
        .env_clear()
        .env("EDITOR", editor)
        .env("BRN", env!("CARGO_BIN_EXE_brn2"))
        .args(["--data-dir", ".", "shell"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(commands.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn shell_distinguishes_backlinks_old_citations_and_missing_notes() {
    let w = Workspace::new();
    w.run(&["save", "Report", "0"], "November", 0);
    w.run(&["save", "Report", "1"], "December", 0);
    w.run(&["save", "Work note", "0"], "[[Report@1]] [[Unsent]]", 0);
    w.run(&["save", "Brief", "0"], "Open [[Work note]]", 0);
    let output = session(&w, "links Work note\nquit\n", "");
    assert!(output.contains("To   Report · v1 (current v2)"), "{output}");
    assert!(output.contains("To   Unsent · missing"), "{output}");
    assert!(output.contains("From Brief · v1"), "{output}");
}

#[test]
fn start_with_the_brief_then_edit_review_and_undo() {
    let w = Workspace::new();
    w.run(&["save", "brief", "0"], "Call supplier", 0);
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(
        &["save", "draft", "0", "--if-current", "report", "1"],
        "Confirm 22 November",
        0,
    );
    w.run(&["save", "report", "1"], "30 November", 0);
    let output = session(
        &w,
        "read draft\nsources draft\nsearch November\nreview draft\nhome\nundo\nquit\n",
        r#"printf 'Confirm 30 November' > "$1""#,
    );
    for expected in [
        "Call supplier",
        "draft",
        "report",
        "Confirm 22 November",
        "30 November",
        "Nothing needs attention",
    ] {
        assert!(
            output.contains(expected),
            "{expected} missing from {output}"
        );
    }
    assert_eq!(w.run(&["read", "draft"], "", 0)["revision"], 3);
    assert_eq!(
        w.run(&["read", "draft", "2"], "", 0)["text"],
        "Confirm 30 November"
    );
    assert_eq!(w.run(&["attention"], "", 0)["attention"][0]["key"], "draft");
}

#[test]
fn conflicting_or_interrupted_edits_leave_a_recovery_file() {
    let w = Workspace::new();
    w.run(&["save", "note", "0"], "First", 0);
    let output = session(
        &w,
        "edit note\nquit\n",
        r#"
printf 'Mine' > "$1"
printf 'Other' | "$BRN" --data-dir . save note 1"#,
    );
    assert_eq!(w.run(&["read", "note"], "", 0)["text"], "Other");
    assert!(
        output.contains("recovered") || output.contains("kept"),
        "{output}"
    );
    let output = session(
        &w,
        "edit note\nquit\n",
        r#"printf 'Interrupted' > "$1"; exit 1"#,
    );
    assert!(output.contains("kept"), "{output}");
    let mut copies: Vec<_> = w
        .dir
        .path()
        .read_dir()
        .unwrap()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|ext| ext == "md"))
        .map(|f| std::fs::read_to_string(f.path()).unwrap())
        .collect();
    copies.sort();
    assert_eq!(copies, ["Interrupted", "Mine"]);
    assert_eq!(w.run(&["read", "note"], "", 0)["text"], "Other");
}

#[test]
fn inbox_accepts_older_email_names_and_skips_hidden_files() {
    let w = Workspace::new();
    let folder = w.dir.path().join("BRN Inbox");
    std::fs::create_dir(&folder).unwrap();
    let raw = "From: Test <test@example.invalid>\r\nMessage-ID: <test@example.invalid>\r\n\r\nSupplier reply.";
    std::fs::write(folder.join("Earlier report.EML"), raw).unwrap();
    std::fs::write(folder.join(".partial.eml"), raw).unwrap();
    let output = session(
        &w,
        "inbox BRN Inbox\nread email-Earlier report\ninbox BRN Inbox\nquit\n",
        "exit 1",
    );
    assert!(
        output.contains("Supplier reply.") && output.contains("Unchanged: 1"),
        "{output}"
    );
    assert_eq!(
        w.run(&["resume"], "", 0)["recent"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn shell_explains_when_a_source_further_back_has_changed() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "Old", 0);
    w.run(
        &["save", "brief", "0", "--if-current", "report", "1"],
        "Overview",
        0,
    );
    w.run(
        &["save", "reply", "0", "--if-current", "brief", "1"],
        "Reply",
        0,
    );
    w.run(&["save", "report", "1"], "Changed", 0);
    let output = session(&w, "review reply\nquit\n", "exit 0");
    assert!(!output.contains("1 → 1"), "{output}");
    assert!(output.contains("sources of brief changed"), "{output}");
    assert!(
        output.contains("Review report before relying on brief"),
        "{output}"
    );
    assert_eq!(w.run(&["read", "reply"], "", 0)["revision"], 1);
}
