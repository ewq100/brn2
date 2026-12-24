mod common;
use common::Workspace;
use serde_json::json;

#[test]
fn attention_lists_only_current_notes_with_changed_inputs() {
    let w = Workspace::new();
    w.run(&["init"], "", 0);
    let list = || w.run(&["attention"], "", 0)["attention"].clone();
    assert_eq!(list(), json!([]));
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(&["save", "decision", "0"], "Keep", 0);
    w.run(
        &[
            "save",
            "draft",
            "0",
            "--if-current",
            "decision",
            "1",
            "--if-current",
            "report",
            "1",
        ],
        "Confirm 22 November",
        0,
    );
    w.run(
        &["save", "brief", "0", "--if-current", "decision", "1"],
        "Reply needed",
        0,
    );
    w.run(&["save", "other", "0"], "Lunch", 0);
    assert_eq!(list(), json!([]));
    w.run(&["save", "decision", "1"], "Move to 30 November", 0);
    w.run(&["save", "report", "1"], "Changed", 0);
    let summary = |key| {
        let note = w.run(&["read", key], "", 0);
        json!({"key":key,"revision":note["revision"],"stale_inputs":note["stale_inputs"]})
    };
    assert_eq!(list(), json!([summary("brief"), summary("draft")]));
    w.run(
        &["save", "draft", "1", "--if-current", "decision", "2"],
        "New draft",
        0,
    );
    assert_eq!(list(), json!([summary("brief")]));
    w.run(&["restore", "draft", "1", "2"], "", 0);
    assert_eq!(list(), json!([summary("brief"), summary("draft")]));
    assert_eq!(
        w.run(&["read", "draft"], "", 0)["text"],
        "Confirm 22 November"
    );
    w.run(&["attention", "extra"], "", 2);
}

#[test]
fn live_inputs_cannot_loop_back_to_the_note_being_saved() {
    let w = Workspace::new();
    w.run(&["save", "Plan", "0"], "Wording", 0);
    w.run(
        &["save", "Poster", "0", "--if-current", "Plan", "1"],
        "Based on Plan",
        0,
    );
    let error = w.run(
        &["save", "Plan", "1", "--if-current", "Poster", "1"],
        "Wording",
        2,
    );
    assert!(error["message"].as_str().unwrap().contains("Poster"));
    assert_eq!(w.run(&["read", "Plan"], "", 0)["revision"], 1);
    // The dependency can be dropped. A reference in prose is not a recorded input.
    w.run(&["save", "Poster", "1"], "See [[Plan@1]]", 0);
    w.run(
        &["save", "Plan", "1", "--if-current", "Poster", "2"],
        "New wording",
        0,
    );
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
}

#[test]
fn review_summaries_before_the_notes_that_rely_on_them() {
    let w = Workspace::new();
    w.run(&["save", "Port", "0"], "Gate A", 0);
    for (topic, source) in [("Guide", "Port"), ("Flyer", "Guide"), ("Brief", "Flyer")] {
        w.run(
            &["save", topic, "0", "--if-current", source, "1"],
            "Gate A",
            0,
        );
    }
    w.run(&["save", "Port", "1"], "Gate B", 0);
    let list = || w.run(&["attention"], "", 0)["attention"].clone();
    let first = list();
    assert_eq!(first[0]["key"], "Guide");
    assert!(first[0].get("review_first").is_none());
    assert_eq!(first[1]["key"], "Brief");
    assert_eq!(first[1]["review_first"], "Flyer");
    assert_eq!(first[2]["review_first"], "Guide");
    w.run(
        &["save", "Guide", "1", "--if-current", "Port", "2"],
        "Gate B",
        0,
    );
    assert_eq!(list()[0]["key"], "Flyer");
    w.run(&["save", "Port", "2"], "Gate C", 0);
    assert_eq!(list()[0]["key"], "Guide");
    w.run(
        &["save", "Guide", "2", "--if-current", "Port", "3"],
        "Gate C",
        0,
    );
    w.run(
        &["save", "Flyer", "1", "--if-current", "Guide", "3"],
        "Gate C",
        0,
    );
    let last = list();
    assert_eq!(last[0]["key"], "Brief");
    assert!(last[0].get("review_first").is_none());
}

#[test]
fn refresh_an_import_and_resume_from_a_backup() {
    let w = Workspace::new();
    let file = w.dir.path().join("report.md");
    std::fs::write(&file, "22 November\n").unwrap();
    let import = ["import", "report", "report.md"];
    assert_eq!(w.run(&import, "", 0)["revision"], 1);
    w.run(
        &["save", "brief", "0", "--if-current", "report", "1"],
        "Call supplier",
        0,
    );
    assert_eq!(w.run(&import, "", 0)["revision"], 1);
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
    std::fs::write(&file, "30 November\n").unwrap();
    assert_eq!(w.run(&import, "", 0)["revision"], 2);
    let status = w.run(&["resume"], "", 0);
    assert_eq!(status["brief"]["text"], "Call supplier");
    assert_eq!(status["recent"][0], json!({"key":"report","revision":2}));
    assert_eq!(status["recent"].as_array().unwrap().len(), 2);
    assert_eq!(status["attention"][0]["key"], "brief");
    assert_eq!(
        status["attention"],
        w.run(&["attention"], "", 0)["attention"]
    );
    let sources = w.run(&["sources", "brief"], "", 0);
    assert_eq!(
        sources["inputs"],
        json!([{"key":"report","used":1,"current":2}])
    );
    assert_eq!(
        w.run(&["sources", "report", "1"], "", 0)["file"],
        file.canonicalize().unwrap().to_str().unwrap()
    );
    assert_eq!(
        w.run(&["read", "report", "1"], "", 0)["text"],
        "22 November\n"
    );
    w.run(&["read", "report", "9"], "", 4);
    w.run(&["backup", "snapshot"], "", 0);
    w.run(&["save", "report", "2"], "Owner edit", 0);
    w.run(&import, "", 3);
    assert_eq!(w.run(&["read", "report"], "", 0)["text"], "Owner edit");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "30 November\n");
    std::fs::remove_file(file).unwrap();
    w.run(&["backup", "snapshot"], "", 1);

    let new = Workspace::new();
    let source = w.dir.path().join("snapshot");
    let recover = ["recover", source.to_str().unwrap()];
    new.run(&recover, "", 0);
    assert_eq!(new.run(&["resume"], "", 0), status);
    assert_eq!(
        new.run(&["read", "report", "1"], "", 0)["text"],
        "22 November\n"
    );
    assert_eq!(new.run(&["sources", "brief"], "", 0), sources);
    new.run(
        &["save", "brief", "1", "--if-current", "report", "2"],
        "Confirm 30 November",
        0,
    );
    new.run(&recover, "", 1);
    assert_eq!(new.run(&["resume"], "", 0)["attention"], json!([]));
    new.run(&["restore", "brief", "1", "2"], "", 0);
    assert_eq!(
        new.run(&["attention"], "", 0)["attention"][0]["key"],
        "brief"
    );
}

#[test]
fn bad_sources_leave_the_workspace_usable() {
    let w = Workspace::new();
    w.run(&["recover", "missing"], "", 1);
    std::fs::create_dir(w.dir.path().join("invalid")).unwrap();
    std::fs::write(w.dir.path().join("invalid/brn2.sqlite3"), b"not sqlite").unwrap();
    w.run(&["recover", "invalid"], "", 1);
    assert!(!w.dir.path().join("brn2.sqlite3").exists());
    std::fs::write(w.dir.path().join("binary"), [255, 0]).unwrap();
    w.run(&["import", "report", "binary"], "", 2);
    w.run(&["read", "report"], "", 4);
    let empty = w.run(&["resume"], "", 0);
    assert_eq!(empty["brief"], json!(null));
    assert_eq!(empty["recent"], json!([]));
    assert_eq!(empty["attention"], json!([]));
}

#[test]
fn export_is_explicit_and_never_overwrites_a_file() {
    let w = Workspace::new();
    w.run(&["save", "entry", "0"], "Õun 🍎\n", 0);
    w.run(&["save", "entry", "1"], "Later", 0);
    w.run(&["export", "entry", "copy.md", "1"], "", 0);
    w.run(&["export", "entry", "copy.md"], "", 1);
    assert_eq!(
        std::fs::read_to_string(w.dir.path().join("copy.md")).unwrap(),
        "Õun 🍎\n"
    );
    w.run(&["export", "entry", "latest.txt"], "", 0);
    assert_eq!(
        std::fs::read_to_string(w.dir.path().join("latest.txt")).unwrap(),
        "Later"
    );
}

#[test]
fn an_indirect_change_follows_the_chain_without_leaking_hidden_names() {
    let w = Workspace::new();
    w.run(&["save", "hidden-supplier", "0"], "22 November", 0);
    for (key, source) in [
        ("report", "hidden-supplier"),
        ("brief", "report"),
        ("reply", "brief"),
    ] {
        w.run(
            &["save", key, "0", "--if-current", source, "1"],
            "22 November",
            0,
        );
    }
    w.run(&["save", "hidden-supplier", "1"], "30 November", 0);
    let reply = w.run(&["read", "reply"], "", 0);
    assert_eq!(
        reply["stale_inputs"],
        json!([{"key":"brief","used":1,"current":1,"stale_source":true}])
    );
    assert!(!reply.to_string().contains("hidden-supplier"));
    let attention = w.run(&["attention"], "", 0);
    assert_eq!(attention["attention"].as_array().unwrap().len(), 3);
    w.run(&["backup", "copy"], "", 0);
    let new = Workspace::new();
    new.run(
        &["recover", w.dir.path().join("copy").to_str().unwrap()],
        "",
        0,
    );
    assert_eq!(new.run(&["read", "reply"], "", 0), reply);
    for (key, source) in [
        ("report", "hidden-supplier"),
        ("brief", "report"),
        ("reply", "brief"),
    ] {
        new.run(
            &["save", key, "1", "--if-current", source, "2"],
            "30 November",
            0,
        );
    }
    assert_eq!(new.run(&["attention"], "", 0)["attention"], json!([]));
    new.run(&["restore", "brief", "1", "2"], "", 0);
    assert_eq!(
        new.run(&["read", "brief"], "", 0)["stale_inputs"][0]["stale_source"],
        serde_json::Value::Null
    );
    assert_eq!(
        new.run(&["read", "reply"], "", 0)["stale_inputs"][0]["current"],
        3
    );
}
