mod common;

use common::Workspace;
use rusqlite::Connection;
use serde_json::{Value, json};

fn connection(w: &Workspace) -> Connection {
    Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap()
}

fn changes(w: &Workspace) -> Value {
    w.run(&["changes"], "", 0)
}

fn mark(w: &Workspace, report: &Value, status: i32) -> Value {
    w.run(
        &["changes", "mark", report["mark"].as_str().unwrap()],
        "",
        status,
    )
}

#[test]
fn routine_captures_cannot_bury_changed_evidence_or_a_quiet_edit() {
    let w = Workspace::new();
    w.run(&["save", "Port", "0"], "Last sailing 23:10", 0);
    w.run(&["save", "Receipt", "0"], "Received", 0);
    w.run(&["work", "add", "Printer", "Send programme"], "", 0);
    w.run(
        &["work", "done", "Printer", "1", "--evidence", "Receipt", "1"],
        "",
        0,
    );
    mark(&w, &changes(&w), 0);
    w.run(&["save", "Port", "1"], "Last sailing 22:40", 0);
    w.run(&["save", "Receipt", "1"], "Correction. Upload failed", 0);
    connection(&w)
        .execute_batch(
            "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<50)
        INSERT INTO revisions SELECT 'Routine-'||i,1,'Daily capture' FROM n",
        )
        .unwrap();
    let report = changes(&w);
    let rows = report["items"].as_array().unwrap();
    assert_eq!(rows.len(), 53);
    assert_eq!(
        rows.iter()
            .take(4)
            .map(|r| r["key"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["Printer", "Receipt", "Port", "Routine-50"]
    );
    assert_eq!(rows[2]["preview"], "Last sailing 22:40");
    let today = w.run(&["changes", "today"], "", 0);
    assert_eq!(today["items"][0]["key"], "Routine-50");
    mark(&w, &report, 0);
    assert_eq!(changes(&w)["items"], json!([]));
}

#[test]
fn the_review_boundary_survives_restarts_tied_clocks_and_an_edit_while_reading() {
    let w = Workspace::new();
    w.run(&["save", "Programme", "0"], "Friday at 21:00.", 0);
    let first = changes(&w);
    assert!(first["last_check"].is_null());
    assert_eq!(first["items"][0]["revision"], 1);
    assert!(first["items"][0]["previous"].is_null());
    let saved = first["items"][0]["recorded_at"].as_str().unwrap();
    assert!(saved.ends_with('Z'));
    w.run(&["read", "Programme"], "", 0);
    assert_eq!(changes(&w)["items"], first["items"]);
    w.run(&["save", "Programme", "1"], "Friday at 20:30.", 0);
    w.run(&["restore", "Programme", "1", "2"], "", 0);
    w.run(&["save", "Programme", "2"], "Not committed", 3);
    connection(&w)
        .execute("UPDATE revision_log SET recorded_at=?1", [saved])
        .unwrap();
    let done = mark(&w, &first, 0);
    assert_eq!(mark(&w, &first, 3)["error"], "stale");
    let next = changes(&w);
    assert_eq!(next["last_check"]["id"], done["id"]);
    assert_eq!(next["items"].as_array().unwrap().len(), 1);
    let row = &next["items"][0];
    assert_eq!(row["key"], "Programme");
    assert_eq!(row["previous"], 1);
    assert_eq!(row["revision"], 3);
    assert_eq!(row["recorded_at"], saved);
    let last = mark(&w, &next, 0);
    assert_eq!(changes(&w)["items"], json!([]));
    w.run(&["changes", "undo", &done["id"].to_string()], "", 3);
    w.run(&["changes", "undo", &last["id"].to_string()], "", 0);
    assert_eq!(changes(&w)["items"], next["items"]);
    w.run(&["changes", "mark", "anything"], "", 2);
}

#[test]
fn a_correction_reopens_attention_and_an_overnight_follow_up_needs_no_write() {
    let w = Workspace::new();
    w.run(&["save", "Programme", "0"], "21:00", 0);
    w.run(
        &["save", "Receipt", "0"],
        "Received [[Programme@1]] on 2019-04-04.",
        0,
    );
    w.run(
        &[
            "work",
            "add",
            "Print",
            "Send to print",
            "--document",
            "Programme",
        ],
        "",
        0,
    );
    w.run(
        &[
            "work",
            "done",
            "Print",
            "1",
            "--version",
            "1",
            "--evidence",
            "Receipt",
            "1",
        ],
        "",
        0,
    );
    let today = changes(&w)["day"].as_str().unwrap().to_string();
    w.run(
        &[
            "work",
            "add",
            "Check",
            "Request transcripts",
            "--waiting",
            "Lina",
            "--by",
            &today,
        ],
        "",
        0,
    );
    w.run(&["work", "add", "Mine", "Call Mira", "--by", &today], "", 0);
    w.run(&["work", "cancel", "Mine", "1"], "", 0);
    mark(&w, &changes(&w), 0);
    assert_eq!(changes(&w)["items"], json!([]));
    connection(&w)
        .execute("UPDATE reviews SET day=date(day,'-1 day')", [])
        .unwrap();
    assert_eq!(changes(&w)["items"].as_array().unwrap().len(), 1);
    w.run(&["save", "Programme", "1"], "20:30", 0);
    w.run(
        &["save", "Receipt", "1"],
        "Correction. Upload failed on 2019-04-04.",
        0,
    );
    let report = changes(&w);
    let items = report["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    assert_eq!(items[0]["key"], "Print");
    assert_eq!(items[0]["revision"], 2);
    assert!(items[0]["recorded_at"].is_null());
    assert_eq!(
        items[0]["attention"]["changed_sources"],
        json!(["Programme", "Receipt"])
    );
    assert_eq!(items[1]["key"], "Check");
    assert_eq!(items[1]["attention"]["waiting_for"], "Lina");
    assert_eq!(items[1]["attention"]["by"], today);
    assert_eq!(items[2]["key"], "Receipt");
    assert_eq!(items[2]["previous"], 1);
    assert_eq!(items[2]["revision"], 2);
    assert!(items[2]["local_time"].as_str().unwrap().starts_with(&today));
    mark(&w, &report, 0);
    assert_eq!(changes(&w)["items"], json!([]));
    assert_eq!(w.run(&["work"], "", 0)["outstanding"], 2);
    w.run(&["save", "Receipt", "2"], "New confirmation.", 0);
    assert_eq!(
        changes(&w)["items"][0]["attention"]["changed_sources"],
        json!(["Receipt"])
    );
}

#[test]
fn failed_index_upgrade_rolls_back_the_schema_and_can_retry_with_the_old_history() {
    let w = Workspace::new();
    let db = connection(&w);
    db.execute_batch(
        "CREATE TABLE revisions(key TEXT NOT NULL,revision INTEGER NOT NULL,body TEXT NOT NULL,PRIMARY KEY(key,revision)) STRICT;
         INSERT INTO revisions VALUES('Archive',1,'Opening at 21:00'),('Archive',2,'Now at 20:30');
         CREATE TABLE terms_data(block BLOB);"
    ).unwrap();
    drop(db);
    // The preexisting table prevents FTS5 creating its own storage.
    w.run(&["search", "20:30"], "", 1);
    let db = connection(&w);
    assert!(!db.table_exists(None, "revision_log").unwrap());
    assert!(!db.table_exists(None, "terms").unwrap());
    assert!(!db.table_exists(None, "mail_ids").unwrap());
    db.execute_batch("DROP TABLE terms_data").unwrap();
    let matches = |s| w.run(&["search", s], "", 0)["matches"].clone();
    assert_eq!(matches("20:30")[0]["key"], "Archive");
    assert_eq!(matches("21:00"), json!([]));
    assert_eq!(
        w.run(&["read", "Archive", "1"], "", 0)["text"],
        "Opening at 21:00"
    );
    w.run(&["restore", "Archive", "1", "2"], "", 0);
    assert_eq!(matches("21:00")[0]["revision"], 3);
    assert_eq!(matches("20:30"), json!([]));
}

#[test]
fn upgrades_never_backdate_old_notes_and_day_views_are_read_only() {
    let w = Workspace::new();
    connection(&w).execute_batch("CREATE TABLE revisions(key TEXT NOT NULL,revision INTEGER NOT NULL,body TEXT NOT NULL,PRIMARY KEY(key,revision)) STRICT;
        INSERT INTO revisions VALUES('Archive',1,'From years ago')").unwrap();
    let first = changes(&w);
    assert_eq!(first["earlier_undated"], true);
    assert!(w.run(&["sources", "Archive"], "", 0)["recorded_at"].is_null());
    assert_eq!(first["items"], json!([]));
    mark(&w, &first, 0);
    w.run(&["save", "Archive", "1"], "Later", 0);
    connection(&w).execute("UPDATE revision_log SET recorded_at=strftime('%Y-%m-%dT%H:%M:%fZ','now','localtime','start of day','-12 hours','utc')",[]).unwrap();
    w.run(&["save", "Archive", "2"], "Now", 0);
    let yesterday = w.run(&["changes", "yesterday"], "", 0);
    assert!(yesterday["mark"].is_null());
    assert_eq!(yesterday["items"][0]["previous"], 1);
    assert_eq!(yesterday["items"][0]["revision"], 2);
    let today = w.run(&["changes", "today"], "", 0);
    assert_eq!(today["items"][0]["previous"], 2);
    assert_eq!(today["items"][0]["revision"], 3);
    assert_eq!(
        w.run(&["sources", "Archive", "2"], "", 0)["recorded_at"],
        yesterday["items"][0]["recorded_at"]
    );
    assert_eq!(changes(&w)["items"][0]["previous"], 1);
}

#[test]
fn changes_follow_the_actual_source_behind_a_summary_and_stop_after_review() {
    let w = Workspace::new();
    w.run(
        &["save", "Port", "0"],
        "# Ferry\n\nLast departure at 23:10.",
        0,
    );
    w.run(
        &["save", "Guide", "0", "--if-current", "Port", "1"],
        "Use the night service",
        0,
    );
    w.run(
        &["save", "Reply", "0", "--if-current", "Guide", "1"],
        "You have time.",
        0,
    );
    w.run(&["work", "add", "Proof", "Confirm travel"], "", 0);
    w.run(
        &["work", "done", "Proof", "1", "--evidence", "Reply", "1"],
        "",
        0,
    );
    mark(&w, &changes(&w), 0);
    w.run(
        &["save", "Port", "1"],
        "# Ferry\n\nLast departure at 22:40.",
        0,
    );
    let report = changes(&w);
    let items = report["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    for (item, key) in items.iter().zip(["Proof", "Guide", "Reply"]) {
        assert_eq!(item["key"], key);
        assert!(item["recorded_at"].is_null());
        assert_eq!(item["attention"]["changed_sources"], json!(["Port"]));
    }
    assert_eq!(items[3]["preview"], "Last departure at 22:40.");
    assert_eq!(items[0]["work_status"], "review");
    assert!(items[1]["work_status"].is_null());
    mark(&w, &report, 0);
    w.run(&["save", "Unrelated", "0"], "New subject", 0);
    let next = changes(&w);
    assert_eq!(next["items"].as_array().unwrap().len(), 1);
    assert_eq!(next["items"][0]["key"], "Unrelated");
    assert_eq!(
        w.run(&["attention"], "", 0)["attention"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}
