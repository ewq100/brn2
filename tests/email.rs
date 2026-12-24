mod common;
use common::Workspace;
use serde_json::json;
use std::fs;

fn message(attachment: &str) -> String {
    format!(
        "From: Supplier <supplier@example.invalid>
Subject: Delivery AX-729
Message-ID: <729@example.invalid>
MIME-Version: 1.0
Content-Type: multipart/mixed; boundary=example

--example
Content-Type: text/html; charset=utf-8
Content-Transfer-Encoding: quoted-printable

<p>Requested=20date: 15 November</p>
--example
Content-Type: application/pdf
Content-Disposition: attachment; filename=delivery.pdf
Content-Transfer-Encoding: base64

{attachment}
--example--
"
    )
    .replace('\n', "\r\n")
}

#[test]
fn recover_original_and_attachment_after_an_attachment_only_change() {
    let w = Workspace::new();
    let file = w.dir.path().join("Outlook - order.EML");
    let import = ["import", "request", "Outlook - order.EML"];
    let first = message("AP8B");
    fs::write(&file, &first).unwrap();
    assert_eq!(w.run(&import, "", 0)["revision"], 1);
    assert_eq!(w.run(&import, "", 0)["changed"], false);
    assert_eq!(fs::read(&file).unwrap(), first.as_bytes());
    let note = w.run(&["read", "request"], "", 0);
    let text = note["text"].as_str().unwrap();
    for piece in [
        "supplier@example.invalid",
        "Delivery AX-729",
        "Requested date: 15 November",
        "delivery.pdf",
    ] {
        assert!(text.contains(piece), "{piece}");
    }
    assert!(!text.contains("AP8B") && !text.contains("<p>"));
    assert_eq!(
        w.run(&["search", "requested date"], "", 0)["matches"][0]["key"],
        "request"
    );
    w.run(
        &["save", "brief", "0", "--if-current", "request", "1"],
        "Use report",
        0,
    );
    fs::write(&file, message("AP8C")).unwrap();
    assert_eq!(w.run(&import, "", 0)["revision"], 2);
    assert_eq!(w.run(&["attention"], "", 0)["attention"][0]["key"], "brief");
    w.run(&["backup", "snapshot"], "", 0);
    fs::remove_file(file).unwrap();
    let new = Workspace::new();
    new.run(
        &["recover", w.dir.path().join("snapshot").to_str().unwrap()],
        "",
        0,
    );
    new.run(&["attachment", "request", "1", "new.pdf"], "", 0);
    new.run(&["attachment", "request", "1", "new.pdf", "1"], "", 1);
    assert_eq!(
        fs::read(new.dir.path().join("new.pdf")).unwrap(),
        [0, 255, 2]
    );
    new.run(&["attachment", "request", "2", "absent.pdf"], "", 4);
    assert!(!new.dir.path().join("absent.pdf").exists());
    new.run(&["original", "request", "old.eml", "1"], "", 0);
    assert_eq!(
        fs::read(new.dir.path().join("old.eml")).unwrap(),
        first.as_bytes()
    );
    new.run(&["restore", "request", "1", "2"], "", 0);
    new.run(&["attachment", "request", "1", "old.pdf"], "", 0);
    assert_eq!(
        fs::read(new.dir.path().join("old.pdf")).unwrap(),
        [0, 255, 1]
    );
}

#[test]
fn reject_non_mail_and_keep_the_original_when_decoding_fails() {
    let w = Workspace::new();
    let file = w.dir.path().join("bad.eml");
    let import = ["import", "bad", "bad.eml"];
    fs::write(&file, "This is a note").unwrap();
    w.run(&import, "", 2);
    assert_eq!(w.run(&["resume"], "", 0)["recent"], json!([]));
    let broken = message("%%%");
    fs::write(&file, &broken).unwrap();
    w.run(&import, "", 0);
    assert!(
        w.run(&["read", "bad"], "", 0)["text"]
            .as_str()
            .unwrap()
            .contains("incomplete")
    );
    w.run(&["attachment", "bad", "1", "broken.pdf"], "", 2);
    assert!(!w.dir.path().join("broken.pdf").exists());
    w.run(&["original", "bad", "retry.eml"], "", 0);
    assert_eq!(
        fs::read(w.dir.path().join("retry.eml")).unwrap(),
        broken.as_bytes()
    );
}

#[test]
fn sync_only_complete_helper_files_and_retry_failures() {
    let w = Workspace::new();
    let dir = w.dir.path().join("Inbox");
    fs::create_dir(&dir).unwrap();
    let bad = dir.join("Outlook - A - abc.eml");
    let good = dir.join("Outlook - B - def.eml");
    fs::write(&bad, "interrupted").unwrap();
    fs::write(&good, message("AP8B")).unwrap();
    fs::write(dir.join("Teams - Planning - 123.md"), "Launch planned").unwrap();
    fs::write(dir.join("unrelated.md"), "other project").unwrap();
    fs::create_dir(dir.join(".send-to-brn-staging")).unwrap();
    fs::write(
        dir.join(".send-to-brn-staging/Outlook - Pending - xyz.eml"),
        message("AP8C"),
    )
    .unwrap();
    let sync = ["inbox", "Inbox"];
    let result = w.run(&sync, "", 2);
    assert_eq!(result["failed"][0]["key"], "outlook-abc");
    assert_eq!(result["imported"].as_array().unwrap().len(), 2);
    assert_eq!(
        w.run(&["read", "teams-123"], "", 0)["text"],
        "Launch planned"
    );
    assert_eq!(fs::read_to_string(&bad).unwrap(), "interrupted");
    fs::write(&bad, message("AP8B")).unwrap();
    let retry = w.run(&sync, "", 0);
    assert_eq!(retry["unchanged"], 2);
    assert_eq!(
        retry["imported"],
        json!([{"key":"outlook-abc","revision":1}])
    );
    assert_eq!(w.run(&sync, "", 0)["unchanged"], 3);
    assert_eq!(
        w.run(&["resume"], "", 0)["recent"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM originals", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert!(good.is_file() && bad.is_file());
}

#[test]
fn interrupted_import_leaves_no_orphan_and_can_be_retried() {
    let w = Workspace::new();
    let path = w.dir.path().join("order.eml");
    fs::write(&path, message("AP8B")).unwrap();
    w.run(&["init"], "", 0);
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON mail_sources BEGIN SELECT RAISE(ABORT,'pause'); END",
    )
    .unwrap();
    let import = ["import", "report", "order.eml"];
    w.run(&import, "", 1);
    assert!(path.exists());
    w.run(&["read", "report"], "", 4);
    assert_eq!(
        db.query_row("SELECT count(*) FROM originals", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        0
    );
    db.execute_batch("DROP TRIGGER stop").unwrap();
    assert_eq!(w.run(&import, "", 0)["revision"], 1);
    db.execute_batch("UPDATE originals SET data=x'00'").unwrap();
    w.run(&["original", "report", "broken.eml"], "", 1);
    assert!(!w.dir.path().join("broken.eml").exists());
}

#[test]
fn routine_scans_respect_annotations_and_undo() {
    let w = Workspace::new();
    let dir = w.dir.path().join("Inbox");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("Outlook - Test - ab12.eml");
    let teams = dir.join("Teams - Planning - 9f.md");
    let scan = ["inbox", "Inbox"];
    fs::write(&path, message("AP8B")).unwrap();
    fs::write(&teams, "First").unwrap();
    w.run(&scan, "", 0);
    fs::write(&teams, "Second").unwrap();
    w.run(&scan, "", 0);
    w.run(&["restore", "teams-9f", "1", "2"], "", 0);
    assert_eq!(w.run(&scan, "", 0)["unchanged"], 2);
    assert_eq!(w.run(&["read", "teams-9f"], "", 0)["text"], "First");
    w.run(&["save", "outlook-ab12", "1"], "Owner annotation", 0);
    assert_eq!(w.run(&scan, "", 0)["unchanged"], 2);
    fs::write(&path, message("AP8C")).unwrap();
    fs::write(&teams, "Third").unwrap();
    assert_eq!(w.run(&scan, "", 2)["failed"].as_array().unwrap().len(), 2);
    assert_eq!(
        w.run(&["read", "outlook-ab12"], "", 0)["text"],
        "Owner annotation"
    );
    assert_eq!(w.run(&["read", "teams-9f"], "", 0)["text"], "First");
}

#[test]
fn a_moved_inbox_recognizes_identical_captures_without_adopting_another_source() {
    let w = Workspace::new();
    let old = w.dir.path().join("Old");
    let new = w.dir.path().join("New");
    fs::create_dir(&old).unwrap();
    let mail = "Outlook - Test - ab12.eml";
    let teams = "Teams - Planning - 9f.md";
    fs::write(old.join(mail), message("AP8B")).unwrap();
    fs::write(old.join(teams), "First").unwrap();
    w.run(&["inbox", "Old"], "", 0);
    w.run(&["save", "teams-9f", "1"], "Annotation", 0);
    fs::rename(old, &new).unwrap();

    let scan = ["inbox", "New"];
    assert_eq!(w.run(&scan, "", 0)["unchanged"], 2);
    assert_eq!(w.run(&["read", "teams-9f"], "", 0)["text"], "Annotation");
    assert_eq!(w.run(&["read", "outlook-ab12"], "", 0)["revision"], 1);
    // The attachment changes, while the visible email text stays the same.
    fs::write(new.join(mail), message("AP8C")).unwrap();
    fs::write(new.join(teams), "Second").unwrap();
    assert_eq!(w.run(&scan, "", 2)["failed"].as_array().unwrap().len(), 2);
    assert_eq!(w.run(&["read", "teams-9f"], "", 0)["text"], "Annotation");
    assert_eq!(w.run(&["read", "outlook-ab12"], "", 0)["revision"], 1);
}

#[test]
fn a_generic_capture_cannot_become_the_brief_or_shadow_a_helper_key() {
    let w = Workspace::new();
    for file in ["brief.eml", "Outlook - Order - abc.eml", "outlook-abc.eml"] {
        fs::write(w.dir.path().join(file), message("AP8B")).unwrap();
    }
    assert_eq!(
        w.run(&["inbox", "."], "", 0)["imported"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(w.run(&["resume"], "", 0)["brief"].is_null());
}

#[test]
fn empty_attachment_is_still_exportable() {
    let w = Workspace::new();
    fs::write(
        w.dir.path().join("empty.eml"),
        message("")
            .replace("application/pdf", "text/plain")
            .replace("delivery.pdf", "empty.txt"),
    )
    .unwrap();
    w.run(&["import", "empty", "empty.eml"], "", 0);
    w.run(&["attachment", "empty", "1", "empty.txt"], "", 0);
    assert_eq!(
        fs::metadata(w.dir.path().join("empty.txt")).unwrap().len(),
        0
    );
}

#[test]
fn damaged_originals_cannot_be_published_as_a_good_backup_or_restore() {
    let source = Workspace::new();
    fs::write(source.dir.path().join("order.eml"), message("SGVsbG8=")).unwrap();
    source.run(&["import", "order", "order.eml"], "", 0);
    source.run(&["backup", "copy"], "", 0);
    let damage = |path| {
        let db = rusqlite::Connection::open(path).unwrap();
        db.execute("UPDATE originals SET data=zeroblob(length(data))", [])
            .unwrap();
        assert_eq!(
            db.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "ok"
        );
    };
    damage(source.dir.path().join("brn2.sqlite3"));
    let error = source.run(&["backup", "damaged"], "", 1);
    assert!(error["message"].as_str().unwrap().contains("checksum"));
    assert!(!source.dir.path().join("damaged/brn2.sqlite3").exists());
    let saved = source.dir.path().join("copy");
    damage(saved.join("brn2.sqlite3"));
    let fresh = Workspace::new();
    let error = fresh.run(&["recover", saved.to_str().unwrap()], "", 1);
    assert!(error["message"].as_str().unwrap().contains("checksum"));
    assert!(!fresh.dir.path().join("brn2.sqlite3").exists());
}
