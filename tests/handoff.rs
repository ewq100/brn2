mod common;
#[cfg(target_os = "macos")]
#[path = "common/sandbox.rs"]
mod sandbox;

use common::Workspace;
use serde_json::json;

#[cfg(target_os = "macos")]
#[path = "handoff/live.rs"]
mod live;

fn save_draft(w: &Workspace, base: &str, decision: &str, draft: &str) {
    w.run(
        &["save", "draft", base, "--if-current", "decision", decision],
        draft,
        0,
    );
}

fn handoff(
    w: &Workspace,
    decide: impl Fn(&str, &str) -> String,
    write_reply: impl Fn(&str) -> String,
) {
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
    assert!(!text.contains("15 November"));
    let observed = saved["revision"].to_string();
    let reply = write_reply(text);
    w.run(&["save", "unrelated", "0"], "Shopping list", 0);
    save_draft(w, "0", &observed, &reply);
    let original = w.run(&["read", "draft"], "", 0);
    assert!(original.get("stale_inputs").is_none());
    let draft = original["text"].as_str().unwrap();
    assert_eq!(draft, reply);
    assert!(draft.contains("22 November") && draft.contains("the dock is booked"));
    assert!(!draft.contains("15 November"));

    // An unrelated edit is harmless. Changing the decision flags the saved draft.
    w.run(&["save", "unrelated", "1"], "Buy apples", 0);
    assert_eq!(w.run(&["read", "draft"], "", 0), original);
    let update = "30 November because the dock reopens that day.";
    w.run(&["save", "decision", "1"], update, 0);
    let stale = w.run(&["read", "draft"], "", 0);
    assert_eq!(
        stale,
        json!({
            "key":"draft", "revision":1, "text":reply,
            "stale_inputs":[{"key":"decision", "used":1, "current":2}]
        })
    );

    // A late follow-up still using the first decision cannot overwrite the draft.
    let rejected = w.run(
        &["save", "draft", "1", "--if-current", "decision", &observed],
        &format!("Reminder: {reply}"),
        3,
    );
    assert_eq!(rejected["error"], "stale");
    assert_eq!(w.run(&["read", "draft"], "", 0), stale);

    let latest = w.run(&["read", "decision"], "", 0);
    let revised = write_reply(latest["text"].as_str().unwrap());
    assert!(revised.contains("the dock reopens that day"));
    assert!(revised.contains("30 November") && !revised.contains("22 November"));
    save_draft(w, "1", &latest["revision"].to_string(), &revised);
    assert!(
        w.run(&["read", "draft"], "", 0)
            .get("stale_inputs")
            .is_none()
    );
    w.run(&["restore", "draft", "1", "2"], "", 0);
    let restored = w.run(&["read", "draft"], "", 0);
    assert_eq!(restored["revision"], 3);
    assert_eq!(restored["text"], original["text"]);
    assert_eq!(restored["stale_inputs"], stale["stale_inputs"]);
    w.run(&["restore", "draft", "2", "3"], "", 0);
    let current = w.run(&["read", "draft"], "", 0);
    assert_eq!(current["text"], revised);
    assert!(current.get("stale_inputs").is_none());
    assert_eq!(w.run(&["read", "decision"], "", 0)["text"], update);
    assert_eq!(
        w.run(&["read", "todo"], "", 0)["text"],
        "Open: reply to supplier"
    );
}

#[test]
fn scripted_supplier_handoff() {
    handoff(
        &Workspace::new(),
        |report, request| {
            assert_eq!(request, "Requested: 15 November");
            let confirmed = report.strip_prefix("Confirmed: ").unwrap();
            format!("{confirmed} because the dock is booked.\nSources: report@1, request@1")
        },
        |decision| format!("Draft (unsent)\nWe confirm {decision}"),
    );
}
