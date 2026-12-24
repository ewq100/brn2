mod common;

use common::Workspace;
use serde_json::{Value, json};
use std::process::Command;

#[test]
fn closing_a_long_result_early_is_an_ordinary_end_of_output() {
    use std::process::Stdio;
    let w = Workspace::new();
    w.run(&["save", "Log", "0"], &"large record\n".repeat(12_000), 0);
    let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .arg("--data-dir")
        .arg(w.dir.path())
        .args(["read", "Log"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{result:?}"
    );
}

#[test]
fn current_search_can_follow_save_order_and_local_dates_across_restarts() {
    let w = Workspace::new();
    w.run(&["save", "Ferry", "0"], "Boarding at gate 3", 0);
    w.run(&["save", "Log", "0"], "Latest Ferry schedule --newest", 0);
    w.run(&["save", "Zulu", "0"], "Earlier Ferry schedule", 0);
    let find = |args: &[&str]| {
        w.run(args, "", 0)["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["key"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    db.execute_batch("UPDATE revision_log SET recorded_at=datetime('2025-03-19 10:00','utc')")
        .unwrap();
    assert_eq!(find(&["search", "Ferry"]), ["Ferry", "Log", "Zulu"]);
    assert_eq!(
        find(&["search", "--newest", "Ferry"]),
        ["Zulu", "Log", "Ferry"]
    );
    assert_eq!(
        find(&["search", "--oldest", "Ferry"]),
        ["Ferry", "Log", "Zulu"]
    );
    w.run(
        &["save", "Log", "1"],
        "Ferry schedule, updated at dock 3",
        0,
    );
    db.execute_batch("UPDATE revision_log SET recorded_at=datetime('2025-03-20 00:01','utc') WHERE key='Log' AND revision=2").unwrap();
    assert_eq!(
        find(&["search", "--newest", "Ferry", "schedule"]),
        ["Log", "Zulu"]
    );
    assert_eq!(
        find(&["search", "--on", "2025-03-19", "Ferry"]),
        ["Ferry", "Zulu"]
    );
    assert_eq!(find(&["search", "--on", "2025-03-20", "Ferry"]), ["Log"]);
    assert!(find(&["search", "--", "--newest"]).is_empty());
    w.run(&["search", "--on", "2025-02-29", "Ferry"], "", 2);
    w.run(&["search", "--newest"], "", 2);
}

#[test]
fn past_search_keeps_versions_separate_and_finds_retired_wording() {
    let w = Workspace::new();
    w.run(&["save", "Route", "0"], "Friday · Põhja dock 14", 0);
    let log = format!("{}Friday · Põhja dock 75", "Older log.\n".repeat(900));
    w.run(&["save", "Route", "1"], &log, 0);
    w.run(&["save", "Route", "2"], "Friday · East dock 80", 0);
    w.run(&["save", "Draft", "0"], "Põhja", 0);
    w.run(&["save", "Draft", "1"], "Friday --past", 0);
    assert_eq!(w.run(&["search", "Põhja"], "", 0)["matches"], json!([]));
    let hits = w.run(&["search", "--past", "PÕHJA", "Friday"], "", 0);
    let rows = hits["matches"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["key"], "Route");
    assert_eq!(rows[0]["revision"], 2);
    assert!(
        rows[0]["preview"]
            .as_str()
            .unwrap()
            .ends_with("Põhja dock 75")
    );
    assert_eq!(rows[1]["revision"], 1);
    assert_eq!(
        w.run(&["search", "--past", "Route"], "", 0)["matches"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        w.run(&["search", "--", "--past"], "", 0)["matches"][0]["key"],
        "Draft"
    );
    w.run(&["search", "--past"], "", 2);
    assert_eq!(w.run(&["read", "Route"], "", 0)["revision"], 3);
}

#[test]
fn local_history_finds_middle_answers_without_putting_them_in_note_search() {
    let w = Workspace::new();
    w.run(&["init"], "", 0);
    let chat = json!([
        {"question":"Start","answer":"No decision"},
        {"question":"Which card?", "answer":format!("{}Põhja façade at 23:10", "x".repeat(900)), "model":"UNRELATED"},
        {"question":"Last", "answer":"No references"}
    ]);
    rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3"))
        .unwrap()
        .execute(
            "INSERT INTO conversations(scope,turns) VALUES('null',?1)",
            [chat.to_string()],
        )
        .unwrap();
    let found = w.run(&["chats", "search", "PÕHJA"], "", 0);
    assert_eq!(found["matches"][0]["id"], 1);
    assert_eq!(found["matches"][0]["turn"], 2);
    assert!(
        found["matches"][0]["preview"]
            .as_str()
            .unwrap()
            .contains("Põhja façade")
    );
    assert!(found.to_string().len() < 350);
    assert_eq!(
        w.run(&["chats", "search", "which card"], "", 0)["matches"][0]["turn"],
        2
    );
    assert_eq!(
        w.run(&["chats", "search", "unrelated"], "", 0)["matches"],
        json!([])
    );
    let combined = w.run(&["chats", "search", "Card", "Põhja façade"], "", 0);
    assert_eq!(combined["matches"].as_array().unwrap().len(), 1);
    assert_eq!(combined["matches"][0]["turn"], 2);
    assert!(
        combined["matches"][0]["preview"]
            .as_str()
            .unwrap()
            .contains("Põhja façade")
    );
    for (first, second) in [
        ("Start", "Põhja"),
        ("card", "unrelated"),
        ("card", "Põhja 23"),
    ] {
        assert_eq!(
            w.run(&["chats", "search", first, second], "", 0)["matches"],
            json!([])
        );
    }
    w.run(&["chats", "search", "card", " "], "", 2);
    assert_eq!(w.run(&["search", "põhja"], "", 0)["matches"], json!([]));
    w.run(&["chats", "search", " "], "", 2);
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
fn failed_insert_leaves_the_previous_revision_ready_for_retry() {
    let w = Workspace::new();
    w.run(&["save", "draft", "0"], "Original", 0);
    // FAIL preserves the insert until the surrounding transaction rolls back.
    rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_save AFTER INSERT ON revisions
             WHEN NEW.body = 'Interrupted'
             BEGIN SELECT RAISE(FAIL, 'injected failure'); END;",
        )
        .unwrap();

    let failed = w.run(&["save", "draft", "1"], "Interrupted", 1);
    assert!(
        failed["message"]
            .as_str()
            .unwrap()
            .contains("injected failure")
    );
    assert_eq!(
        w.run(&["read", "draft"], "", 0),
        json!({"key":"draft","revision":1,"text":"Original"})
    );
    assert_eq!(w.run(&["save", "draft", "1"], "Retry", 0)["revision"], 2);
    assert_eq!(w.run(&["read", "draft"], "", 0)["text"], "Retry");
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

#[test]
fn every_input_must_exist_at_the_expected_revision() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "Old", 0);
    w.run(&["save", "report", "1"], "Corrected", 0);
    w.run(&["save", "request", "0"], "Please confirm", 0);
    for (input, rev, status) in [("report", "1", 3), ("missing", "1", 3), ("report", "0", 2)] {
        let reply = w.run(
            &[
                "save",
                "answer",
                "0",
                "--if-current",
                "request",
                "1",
                "--if-current",
                input,
                rev,
            ],
            "Unverified",
            status,
        );
        if status == 3 {
            assert!(reply["message"].as_str().unwrap().contains(input));
        }
    }
    w.run(&["read", "answer"], "", 4);
}

#[test]
fn each_revision_tracks_only_its_named_inputs() {
    let w = Workspace::new();
    let read = || w.run(&["read", "draft"], "", 0);
    w.run(&["save", "draft", "0"], "Placeholder", 0);
    w.run(&["save", "report", "0"], "Confirmed", 0);
    w.run(&["save", "decision", "0"], "Keep", 0);
    w.run(
        &[
            "save",
            "draft",
            "1",
            "--if-current",
            "report",
            "1",
            "--if-current",
            "decision",
            "1",
            "--if-current",
            "report",
            "1",
            "--if-current",
            "draft",
            "1",
        ],
        "Reply",
        0,
    );
    assert!(read().get("stale_inputs").is_none());
    w.run(&["save", "report", "1"], "Delayed", 0);
    w.run(&["save", "report", "2"], "Delayed again", 0);
    w.run(&["save", "decision", "1"], "Change", 0);
    assert_eq!(
        read()["stale_inputs"],
        json!([
            {"key":"decision","used":1,"current":2},
            {"key":"report","used":1,"current":3}
        ])
    );
    w.run(
        &["save", "draft", "2", "--if-current", "report", "3"],
        "Rewritten",
        0,
    );
    w.run(&["save", "decision", "2"], "Unrelated now", 0);
    assert!(read().get("stale_inputs").is_none());
    w.run(&["save", "draft", "3"], "Independent", 0);
    w.run(&["save", "report", "3"], "Corrected", 0);
    assert!(read().get("stale_inputs").is_none());
    w.run(&["restore", "draft", "3", "4"], "", 0);
    assert_eq!(
        read()["stale_inputs"],
        json!([{"key":"report","used":3,"current":4}])
    );
}

#[test]
fn failing_to_store_an_input_rolls_back_the_draft() {
    let w = Workspace::new();
    w.run(&["save", "decision", "0"], "Keep", 0);
    rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3"))
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fail_input AFTER INSERT ON revision_inputs
             BEGIN SELECT RAISE(FAIL, 'interrupted input'); END;",
        )
        .unwrap();
    let error = w.run(
        &["save", "draft", "0", "--if-current", "decision", "1"],
        "Reply",
        1,
    );
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("interrupted input")
    );
    w.run(&["read", "draft"], "", 4);
    w.run(&["save", "draft", "0"], "Independent", 0);
    w.run(&["save", "decision", "1"], "Changed", 0);
    assert!(
        w.run(&["read", "draft"], "", 0)
            .get("stale_inputs")
            .is_none()
    );
}

#[test]
fn search_matches_composed_and_decomposed_names_without_changing_originals() {
    let w = Workspace::new();
    let dock = "Po\u{303}hja Pier";
    let text = "Café received the Ålesund order.";
    w.run(&["save", dock, "0"], text, 0);
    for query in ["PÕHJA Pier", "Cafe\u{301}", "A\u{30a}lesund"] {
        assert_eq!(
            w.run(&["search", query], "", 0)["matches"],
            json!([{"key":dock,"revision":1}]),
            "{query}"
        );
    }
    assert_eq!(w.run(&["read", dock], "", 0)["text"], text);
    assert_eq!(w.run(&["search", "Pohja"], "", 0)["matches"], json!([]));
    w.run(&["save", dock, "1"], "Café closed.", 0);
    let hits = w.run(&["search", "--past", "A\u{30a}lesund"], "", 0);
    assert_eq!(hits["matches"][0]["preview"], text);
}

#[test]
fn search_preserves_literal_unicode_and_survives_old_libraries_and_restore() {
    let w = Workspace::new();
    let path = w.dir.path().join("brn2.sqlite3");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE revisions (
        key TEXT, revision INTEGER, body TEXT, PRIMARY KEY(key,revision));
        INSERT INTO revisions VALUES ('İ',1,'İstanbul xxİ Õun x_y 50%');
        INSERT INTO revisions VALUES ('Old',1,'Two parts ced and dar but never together');
        INSERT INTO revisions VALUES ('New',1,'literal * OR \"cedar\" %%');",
    )
    .unwrap();
    let search = |q| w.run(&["search", q], "", 0)["matches"].clone();
    for q in ["İSTANBUL", "xxi", "ÕUN", "x_y", "5", "50%"] {
        assert_eq!(search(q), json!([{"key":"İ","revision":1}]), "{q}");
    }
    let literal = "* OR \"cedar\" %%";
    assert_eq!(search(literal), search("CEDAR"));
    w.run(&["save", "New", "1"], "Replaced", 0);
    assert_eq!(search(literal), json!([]));
    w.run(&["restore", "New", "1", "2"], "", 0);
    db.execute_batch("VACUUM").unwrap();
    assert_eq!(search(literal), json!([{"key":"New","revision":3}]));
}

#[test]
fn find_separate_clues_in_the_same_current_record() {
    let w = Workspace::new();
    w.run(&["save", "Mail 1", "0"], "From Ada Rask\nWest dock", 0);
    w.run(&["save", "Mail 1", "1"], "From Ada Rask\nEast dock", 0);
    w.run(
        &["save", "Mail 2", "0"],
        "West dock\nFrom ADA Rask\nPõhja港",
        0,
    );
    w.run(&["save", "Mail 3", "0"], "Ada\nRask West dock Põhja港", 0);
    let found = w.run(&["search", "PÕHJA港", "west", "Ada Rask", "Mail"], "", 0);
    assert_eq!(found["matches"], json!([{"key":"Mail 2","revision":1}]));
    let found = w.run(&["search", "west", "Ada Rask"], "", 0);
    assert_eq!(found["matches"], json!([{"key":"Mail 2","revision":1}]));
    assert_eq!(
        w.run(&["search", "Ada Rask west"], "", 0)["matches"],
        json!([])
    );
    w.run(&["search", "Ada", " "], "", 2);
}

#[test]
fn search_prefers_the_name_and_heading_over_incidental_mentions() {
    let w = Workspace::new();
    for (key, text) in [
        ("Advertisement", "Põhjamaa"),
        ("Log", "On the way to Põhja."),
        ("Põhja", "Harbour"),
        ("Tide table", "# Põhja\nFriday"),
    ] {
        w.run(&["save", key, "0"], text, 0);
    }
    let hits = w.run(&["search", "PÕHJA"], "", 0);
    let keys: Vec<_> = hits["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["key"].as_str().unwrap())
        .collect();
    assert_eq!(keys, ["Põhja", "Tide table", "Log", "Advertisement"]);
}

#[test]
fn search_lists_only_current_keys_and_revisions() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "Old ETD", 0);
    w.run(&["save", "report", "1"], "Põhja dock 25% full", 0);
    w.run(&["save", "Dock schedule", "0"], "Unrelated body", 0);
    let search = |query| w.run(&["search", query], "", 0);
    assert_eq!(
        search("dock"),
        json!({"matches":[
            {"key":"Dock schedule","revision":1}, {"key":"report","revision":2}
        ]})
    );
    assert_eq!(search("etd"), json!({"matches":[]}));
    assert_eq!(
        search("PÕHJA"),
        json!({"matches":[{"key":"report","revision":2}]})
    );
    assert_eq!(search("%"), search("PÕHJA"));
    assert_eq!(w.run(&["search", " "], "", 2)["error"], "usage");
    w.run(&["restore", "report", "1", "2"], "", 0);
    assert_eq!(
        search("ETD"),
        json!({"matches":[{"key":"report","revision":3}]})
    );
}
