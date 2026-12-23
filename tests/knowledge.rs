#![cfg(target_os = "macos")]
mod common;

use common::Workspace;
use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

const FIRST: &str = "# Delivery\n\nConfirmed for 22 November [[report@1]].";
const NEXT: &str = "# Delivery\n\nMoved to 30 November [[report@2]].";

fn write_article(w: &Workspace, answer: &str, status: i32) -> Value {
    run(w, answer, status, None)
}

// Drive the real CLI and simulate only the external App Server process.
fn run(w: &Workspace, answer: &str, status: i32, late_edit: Option<(&str, &str)>) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let shim = dir.path().join("codex");
    std::fs::write(
        &shim,
        r#"#!/bin/sh
set -e
read -r init
echo '{"id":1,"result":{}}'
read -r initialized
read -r account
echo '{"id":2,"result":{"account":{"type":"chatgpt"}}}'
read -r thread
echo '{"id":3,"result":{"model":"gpt-6.3-astra","modelProvider":"openai","isolatedDynamicTools":true,"thread":{"id":"tmp"}}}'
read -r turn
echo '{"id":10,"method":"item/tool/call","params":{"tool":"read","arguments":{"keys":["report"]}}}'
read -r result
printf '%s\n' "$turn" > "$HOME/turn"
while [ -f "$HOME/pause" ]; do /bin/sleep 0.01; done
/bin/cat "$HOME/answer"
echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}'
"#,
    )
    .unwrap();
    std::fs::set_permissions(shim, std::fs::Permissions::from_mode(0o700)).unwrap();
    let msg =
        json!({"method":"item/completed","params":{"item":{"phase":"final_answer","text":answer}}});
    std::fs::write(dir.path().join("answer"), format!("{msg}\n")).unwrap();
    let pause = dir.path().join("pause");
    if late_edit.is_some() {
        std::fs::write(&pause, "").unwrap();
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .env("HOME", dir.path())
        .env("PATH", dir.path())
        .current_dir(w.dir.path())
        .args(["--data-dir", ".", "article", "codex", "delivery", "report"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "Summarize the confirmed date.").unwrap();
    if let Some((key, base)) = late_edit {
        let start = std::time::Instant::now();
        while !dir.path().join("turn").exists() {
            assert!(
                start.elapsed().as_secs() < 5,
                "Agent never opened the source"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        w.run(&["save", key, base], "Newer owner writing", 0);
        std::fs::remove_file(pause).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    if answer == NEXT {
        let turn = std::fs::read_to_string(dir.path().join("turn")).unwrap();
        assert!(turn.contains("Confirmed for 22 November"));
        assert!(!turn.contains("unselected text"));
    }
    serde_json::from_slice(if status == 0 {
        &output.stdout
    } else {
        &output.stderr
    })
    .unwrap()
}

#[test]
fn a_late_source_or_target_edit_wins() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    run(&w, FIRST, 3, Some(("report", "1")));
    w.run(&["read", "delivery"], "", 4);
    run(
        &w,
        "# Delivery\n\nSee [[report@2]].",
        3,
        Some(("delivery", "0")),
    );
    assert_eq!(
        w.run(&["read", "delivery"], "", 0)["text"],
        "Newer owner writing"
    );
}

#[test]
fn create_refresh_and_protect_owner_edits() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(&["save", "private", "0"], "unselected text", 0);
    assert_eq!(write_article(&w, FIRST, 0)["revision"], 1);
    assert_eq!(w.run(&["read", "delivery"], "", 0)["text"], FIRST);
    assert_eq!(write_article(&w, FIRST, 0)["changed"], false);
    assert_eq!(write_article(&w, "UNCHANGED", 0)["changed"], false);
    w.run(
        &["article", "codex", "delivery", "private"],
        "Drop source.",
        2,
    );
    w.run(&["save", "report", "1"], "30 November", 0);
    assert_eq!(
        w.run(&["attention"], "", 0)["attention"][0]["key"],
        "delivery"
    );
    assert_eq!(write_article(&w, NEXT, 0)["revision"], 2);
    assert_eq!(
        w.run(&["sources", "delivery"], "", 0)["inputs"],
        json!([{"key":"report","used":2,"current":2}])
    );
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
    w.run(&["restore", "delivery", "1", "2"], "", 0);
    assert_eq!(write_article(&w, NEXT, 0)["revision"], 4);
    w.run(
        &["save", "delivery", "4", "--if-current", "report", "2"],
        "Owner text",
        0,
    );
    w.run(&["article", "codex", "delivery", "report"], "Update.", 3);
    assert_eq!(w.run(&["read", "delivery"], "", 0)["text"], "Owner text");
}

#[test]
fn reject_invalid_articles_without_writing() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(&["article", "codex", "delivery", "report"], "  ", 2);
    w.run(&["article", "codex", "report", "report"], "Summarize.", 2);
    w.run(
        &["article", "codex", "delivery", "missing"],
        "Summarize.",
        4,
    );
    for answer in [
        "# No citation\n\nNo sources here.",
        "# Only a title [[report@1]]",
        "# Outdated\n\nSee [[report@2]]",
        "# Invented\n\nSee [[report@1]] [[private@1]]",
        "Sorry, I cannot help.",
    ] {
        write_article(&w, answer, 5);
    }
    w.run(&["read", "delivery"], "", 4);
}

#[test]
fn no_article_from_an_outdated_source_even_if_only_its_parent_changed() {
    let w = Workspace::new();
    w.run(&["save", "excluded", "0"], "22 November", 0);
    w.run(
        &["save", "report", "0", "--if-current", "excluded", "1"],
        "22 November",
        0,
    );
    let failure = run(&w, FIRST, 3, Some(("excluded", "1")));
    assert!(!failure.to_string().contains("excluded"));
    w.run(&["read", "delivery"], "", 4);
    // The second attempt must stop before launching a provider.
    let result = w.run(
        &["article", "codex", "delivery", "report"],
        "Confirm the date",
        3,
    );
    assert!(!result.to_string().contains("excluded"));
    assert!(result["message"].as_str().unwrap().contains("report"));
}
