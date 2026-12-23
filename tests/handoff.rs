mod common;

use common::Workspace;
use serde_json::Value;
use std::process::Command;

fn handoff(decide: fn(&str, &str) -> String, write_reply: fn(&str) -> String) {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "Confirmed: 22 November", 0);
    w.run(&["save", "request", "0"], "Requested: 15 November", 0);
    let report = w.run(&["read", "report"], "", 0);
    let request = w.run(&["read", "request"], "", 0);
    let decision = decide(
        report["text"].as_str().unwrap(),
        request["text"].as_str().unwrap(),
    );
    w.run(
        &[
            "save",
            "decision",
            "0",
            "--if-current",
            "report",
            &report["revision"].to_string(),
            "--if-current",
            "request",
            &request["revision"].to_string(),
        ],
        &decision,
        0,
    );
    w.run(&["save", "todo", "0"], "Open: reply to supplier", 0);

    // Only the reopened decision passes between participants.
    let saved = w.run(&["read", "decision"], "", 0);
    let text = saved["text"].as_str().unwrap();
    for fact in ["22 November", "the dock is booked", "report@1", "request@1"] {
        assert!(text.contains(fact), "decision missing {fact}");
    }
    let observed = saved["revision"].to_string();
    let reply = write_reply(text);
    w.run(&["save", "unrelated", "0"], "Shopping list", 0);
    w.run(
        &["save", "draft", "0", "--if-current", "decision", &observed],
        &reply,
        0,
    );
    let original = w.run(&["read", "draft"], "", 0);
    let draft = original["text"].as_str().unwrap();
    assert_eq!(draft, reply);
    assert!(draft.contains("22 November") && draft.contains("the dock is booked"));
    assert!(!draft.contains("15 November"));

    // A follow-up still using the first decision arrives after the owner edits it.
    let update = "30 November because the dock reopens that day.";
    w.run(&["save", "decision", "1"], update, 0);
    let rejected = w.run(
        &["save", "draft", "1", "--if-current", "decision", &observed],
        &format!("Reminder: {reply}"),
        3,
    );
    assert_eq!(rejected["error"], "stale");
    assert_eq!(w.run(&["read", "draft"], "", 0), original);
    w.run(&["save", "unrelated", "1"], "Buy apples", 0);

    let latest = w.run(&["read", "decision"], "", 0);
    let revised = write_reply(latest["text"].as_str().unwrap());
    assert!(revised.contains("the dock reopens that day"));
    assert!(revised.contains("30 November") && !revised.contains("22 November"));
    w.run(
        &[
            "save",
            "draft",
            "1",
            "--if-current",
            "decision",
            &latest["revision"].to_string(),
        ],
        &revised,
        0,
    );
    w.run(&["restore", "draft", "1", "2"], "", 0);
    let restored = w.run(&["read", "draft"], "", 0);
    assert_eq!(restored["revision"], 3);
    assert_eq!(restored["text"], original["text"]);
    w.run(&["restore", "draft", "2", "3"], "", 0);
    assert_eq!(w.run(&["read", "draft"], "", 0)["text"], revised);
    assert_eq!(w.run(&["read", "decision"], "", 0)["text"], update);
    assert_eq!(
        w.run(&["read", "todo"], "", 0)["text"],
        "Open: reply to supplier"
    );
}

#[test]
fn scripted_supplier_handoff() {
    handoff(
        |report, request| {
            assert_eq!(request, "Requested: 15 November");
            let confirmed = report.strip_prefix("Confirmed: ").unwrap();
            format!("{confirmed} because the dock is booked.\nSources: report@1, request@1")
        },
        |decision| format!("Draft (unsent)\nWe confirm {decision}"),
    );
}

// Opt-in smoke test. These clients receive only the fictional prompt in a
// separate empty working directory. BRN handles all reads and writes.
#[test]
#[ignore = "uses local Codex and Kiro sign-ins and consumes subscription quota"]
fn codex_to_kiro() {
    handoff(
        |report, request| {
            let prompt = format!(
                "Use no tools. Write one sentence recording the owner's decision. \
                 Include the date (day month), exact reason, and references report@1 and request@1. \
                 Omit the rejected date.\nreport@1: {report}.\nrequest@1: {request}.\n\
                 Owner: Keep the confirmed date because the dock is booked."
            );
            invoke(
                "codex",
                &[
                    "exec",
                    "--ignore-user-config",
                    "--ephemeral",
                    "--skip-git-repo-check",
                    "--sandbox",
                    "read-only",
                    "--no-subagents",
                    "--model",
                    "gpt-6.3-astra",
                    &prompt,
                ],
            )
        },
        |decision| {
            let prompt = format!(
                "Use no tools. Write one brief unsent supplier reply based only on this fictional decision. \
                 Copy the agreed date (day month) and the phrase after 'because' verbatim. \
                 Omit internal references.\nDecision: {decision}"
            );
            let stream = invoke(
                "kiro-cli",
                &[
                    "chat",
                    "--no-interactive",
                    "--workspace-trust",
                    "untrusted",
                    "--v3",
                    "--trust-tools=",
                    "--output-format",
                    "stream-json",
                    "--model",
                    "claude-opus-5.5",
                    "--effort",
                    "medium",
                    &prompt,
                ],
            );
            let event: Value = serde_json::from_str(stream.lines().last().unwrap()).unwrap();
            assert_eq!(event["type"], "runFinished");
            let data = &event["data"];
            assert_eq!(data["status"], "success");
            assert_eq!(data["stopReason"], "end_turn");
            assert_eq!(data["finalTextTruncated"], false);
            data["finalText"].as_str().unwrap().to_owned()
        },
    );
}

fn invoke(program: &str, args: &[&str]) -> String {
    let empty = tempfile::tempdir().unwrap();
    let mut command = Command::new(program);
    command.current_dir(empty.path()).env_clear().args(args);
    for key in ["HOME", "PATH", "USER", "TMPDIR", "LANG"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{program} failed: {}",
        output.status
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
