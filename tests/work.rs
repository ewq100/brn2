mod common;

use common::Workspace;
use serde_json::json;

#[test]
fn a_summary_of_the_task_cannot_be_its_own_receipt() {
    let w = Workspace::new();
    w.run(&["work", "add", "Printer", "Send programme"], "", 0);
    for (name, source) in [("Draft", "Printer"), ("Summary", "Draft")] {
        w.run(
            &["save", name, "0", "--if-current", source, "1"],
            "Scheduled",
            0,
        );
    }
    let done = |name: &str, status| {
        w.run(
            &["work", "done", "Printer", "1", "--evidence", name, "1"],
            "",
            status,
        )
    };
    let denied = done("Summary", 2);
    let reason = denied["message"].as_str().unwrap();
    assert!(reason.contains("Summary") && reason.contains("Printer"));
    assert_eq!(w.run(&["work", "show", "Printer"], "", 0)["revision"], 1);
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));

    w.run(
        &["save", "Receipt", "0"],
        "Shop received job 8623 for [[Printer@1]].",
        0,
    );
    assert_eq!(done("Receipt", 0)["status"], "done");
    assert_eq!(w.run(&["work", "show", "Printer"], "", 0)["status"], "done");
}

#[test]
fn the_print_job_follows_receipts_and_corrections_without_changing_the_programme() {
    let w = Workspace::new();
    w.run(&["save", "Programme", "0"], "Friday at 21:00.", 0);
    let add = [
        "work",
        "add",
        "Printer",
        "Send the final programme to print",
        "--document",
        "Programme",
        "--by",
        "2026-12-25",
    ];
    let job = w.run(&add, "", 0);
    assert_eq!(job["status"], "mine");
    assert_eq!(job["revision"], 1);
    assert_eq!(job["document_revision"], 1);
    assert!(job["recorded_at"].as_str().unwrap().ends_with('Z'));
    assert_eq!(w.run(&add, "", 3)["error"], "stale");
    w.run(&["save", "Programme", "1"], "Friday at 20:30.", 0);
    let list = w.run(&["work"], "", 0);
    assert_eq!(list["outstanding"], 1);
    assert_eq!(list["items"][0]["status"], "mine");
    assert_eq!(list["items"][0]["document_revision"], 2);
    assert_eq!(
        w.run(&["work", "done", "Printer", "1", "--version", "2"], "", 2)["error"],
        "input"
    );
    w.run(
        &["save", "Receipt", "0"],
        "Print shop received [[Programme@1]] on 2026-12-15.",
        0,
    );
    let done = |base: &str, v: &str, receipt: &str, code| {
        w.run(
            &[
                "work",
                "done",
                "Printer",
                base,
                "--version",
                v,
                "--on",
                "2026-12-15",
                "--evidence",
                "Receipt",
                receipt,
            ],
            "",
            code,
        )
    };
    assert_eq!(done("1", "2", "1", 2)["error"], "input");
    let old = done("1", "1", "1", 0);
    assert_eq!(old["status"], "review");
    assert_eq!(old["completion"]["version"], 1);
    assert_eq!(old["document_revision"], 2);
    assert_eq!(w.run(&["work"], "", 0)["outstanding"], 1);
    assert_eq!(
        w.run(&["attention"], "", 0)["attention"][0]["key"],
        "Printer"
    );
    w.run(
        &["save", "Receipt", "1"],
        "Print shop received [[Programme@2]] on 2026-12-15.",
        0,
    );
    assert_eq!(done("2", "2", "1", 3)["error"], "stale");
    let latest = done("2", "2", "2", 0);
    assert_eq!(latest["status"], "done");
    assert_eq!(
        latest["completion"]["evidence"],
        json!({"key":"Receipt","revision":2})
    );
    assert_eq!(w.run(&["work"], "", 0)["outstanding"], 0);
    assert_eq!(
        w.run(&["work", "reopen", "Printer", "1"], "", 3)["error"],
        "stale"
    );
    w.run(
        &["save", "Receipt", "2"],
        "Correction. The upload failed.",
        0,
    );
    let changed = w.run(&["work", "show", "Printer"], "", 0);
    assert_eq!(changed["status"], "review");
    assert_eq!(changed["changed_sources"], json!(["Receipt"]));
    assert_eq!(w.run(&["work"], "", 0)["outstanding"], 1);
    assert_eq!(w.run(&["read", "Printer", "3"], "", 0)["revision"], 3);
    w.run(&["work", "reopen", "Printer", "3", "Upload failed"], "", 0);
    assert_eq!(w.run(&["work", "show", "Printer"], "", 0)["status"], "mine");
    assert_eq!(w.run(&["read", "Programme"], "", 0)["revision"], 2);
    w.run(&["backup", "backup"], "", 0);
    let recovered = Workspace::new();
    recovered.run(
        &["recover", w.dir.path().join("backup").to_str().unwrap()],
        "",
        0,
    );
    let history = recovered.run(&["work", "history", "Printer"], "", 0);
    assert_eq!(history["items"].as_array().unwrap().len(), 4);
    assert_eq!(history["items"][0]["reason"], "Upload failed");
    assert_eq!(history["items"][1]["completion"]["version"], 2);
    assert_eq!(history["items"][2]["completion"]["version"], 1);
    assert_eq!(recovered.run(&["work"], "", 0)["outstanding"], 1);
}

#[test]
fn waiting_has_a_named_person_and_follow_up_date_and_can_be_reassigned_or_cancelled() {
    let w = Workspace::new();
    let run = |args: &[&str], status| w.run(args, "", status);
    for date in [
        "2026-02-29",
        "2026-1-2",
        "Friday",
        "2000-00-16",
        "2025-11-31",
    ] {
        assert_eq!(
            run(&["work", "add", "Call", "Call Lina", "--by", date], 2)["error"],
            "input"
        );
    }
    run(&["work", "add", "Call", "Call Lina", "--waiting", " "], 2);
    run(
        &["work", "add", "Call", "Call Lina", "--document", "Missing"],
        4,
    );
    let item = run(
        &[
            "work",
            "add",
            "Call",
            "Check transcripts",
            "--waiting",
            "Lina",
            "--by",
            "2028-02-29",
        ],
        0,
    );
    assert_eq!(item["status"], "waiting");
    assert_eq!(item["waiting_for"], "Lina");
    let resume = run(&["resume"], 0);
    assert_eq!(resume["work"]["outstanding"], 1);
    assert!(
        run(&["read", "Call"], 0)["text"]
            .as_str()
            .unwrap()
            .contains("Lina")
    );
    assert_eq!(
        w.run(&["save", "Call", "1"], "Not a task anymore", 2)["error"],
        "input"
    );
    run(&["work", "edit", "Call", "1", "Review transcripts"], 0);
    assert_eq!(run(&["work", "show", "Call"], 0)["status"], "mine");
    run(
        &[
            "work",
            "done",
            "Call",
            "2",
            "--on",
            "2999-01-01",
            "--note",
            "Future",
        ],
        2,
    );
    let closed = run(
        &[
            "work",
            "done",
            "Call",
            "2",
            "--note",
            "Read all eight transcripts",
        ],
        0,
    );
    assert_eq!(closed["status"], "done");
    assert_eq!(closed["completion"]["note"], "Read all eight transcripts");
    run(&["work", "reopen", "Call", "3"], 0);
    let dropped = run(&["work", "cancel", "Call", "4", "Duplicate"], 0);
    assert_eq!(dropped["status"], "cancelled");
    assert_eq!(run(&["work", "list"], 0)["outstanding"], 0);
    assert_eq!(run(&["work", "reopen", "Call", "5"], 0)["status"], "mine");
}

#[test]
fn indirect_changes_and_receipt_corrections_never_erase_a_prior_account() {
    let w = Workspace::new();
    w.run(&["save", "Mail", "0"], "Delivery at 12:00", 0);
    w.run(
        &["save", "Summary", "0", "--if-current", "Mail", "1"],
        "Handed over.",
        0,
    );
    w.run(
        &[
            "work",
            "add",
            "Check",
            "Confirm receipt",
            "--waiting",
            "Mira",
        ],
        "",
        0,
    );
    w.run(
        &["work", "done", "Check", "1", "--evidence", "Summary", "1"],
        "",
        0,
    );
    assert_eq!(w.run(&["work"], "", 0)["outstanding"], 0);
    let note = w.run(&["read", "Check"], "", 0);
    assert_eq!(note["work_status"], "done");
    assert!(!note["text"].as_str().unwrap().contains("Waiting on Mira"));
    w.run(&["save", "Mail", "1"], "Correction. Wrong destination.", 0);
    let task = w.run(&["work", "show", "Check"], "", 0);
    assert_eq!(task["status"], "review");
    assert_eq!(task["changed_sources"], json!(["Summary"]));
    assert_eq!(w.run(&["read", "Check"], "", 0)["work_status"], "review");
    assert_eq!(
        w.run(&["restore", "Check", "1", "2"], "", 2)["error"],
        "input"
    );
    let corrected = w.run(
        &[
            "work",
            "done",
            "Check",
            "2",
            "--note",
            "Called the recipient. Copy collected in person.",
        ],
        "",
        0,
    );
    assert_eq!(corrected["status"], "done");
    assert_eq!(
        w.run(&["work", "history", "Check"], "", 0)["items"][1],
        task
    );
}

#[test]
fn a_failed_work_record_rolls_back_the_searchable_note_and_its_proof() {
    let w = Workspace::new();
    w.run(&["work", "add", "Print", "Send to print"], "", 0);
    w.run(&["save", "Receipt", "0"], "Confirmed", 0);
    let conn = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER reject_work BEFORE INSERT ON work_records
                       BEGIN SELECT RAISE(ABORT,'simulated interruption'); END;",
    )
    .unwrap();
    let done = ["work", "done", "Print", "1", "--evidence", "Receipt", "1"];
    w.run(&done, "", 1);
    assert_eq!(w.run(&["read", "Print"], "", 0)["revision"], 1);
    assert_eq!(w.run(&["work", "show", "Print"], "", 0)["status"], "mine");
    assert_eq!(w.run(&["links", "Receipt"], "", 0)["backlinks"], json!([]));
    conn.execute_batch("DROP TRIGGER reject_work;").unwrap();
    assert_eq!(w.run(&done, "", 0)["revision"], 2);
    assert_eq!(
        w.run(&["work", "history", "Print"], "", 0)["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
