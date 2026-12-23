//! Exercise the real binary. Only the external PDF programs are stand-ins.
#![cfg(unix)]
mod common;

use common::Workspace;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

const ORDER: &str = include_str!("../examples/order.eml");

fn program(w: &Workspace, name: &str, body: &str) {
    let path = w.dir.path().join(name);
    fs::write(&path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn tools(w: &Workspace) {
    program(
        w,
        "pdftotext",
        r#"
[ "$(/usr/bin/head -c5)" = "%PDF-" ]
echo extracted >> runs
printf 'Confirmed 22 November\n\f\f'
"#,
    );
    program(
        w,
        "pdftoppm",
        r#"
[ "$(/usr/bin/head -c5)" = "%PDF-" ]
printf '\211PNG\r\n\032\nexample'
"#,
    );
}

fn run(w: &Workspace, args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .env("PATH", w.dir.path())
        .current_dir(w.dir.path())
        .args(["--data-dir", "."])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?} {out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn automatic_pdf_is_searchable_and_a_repeat_does_no_work() {
    let w = Workspace::new();
    let dir = w.dir.path();
    tools(&w);
    fs::write(dir.join("Outlook - Order - abc.eml"), ORDER).unwrap();
    let scan = ["inbox", "."];
    let first = run(&w, &scan);
    let doc = "outlook-abc-pdf-1";
    assert_eq!(first["documents"][0]["key"], doc, "{first}");
    assert_eq!(first["documents"][0]["without_text"], json!([2]));
    assert_eq!(
        w.run(&["search", "22 November"], "", 0)["matches"],
        json!([{"key":doc,"revision":1}])
    );
    assert_eq!(run(&w, &scan)["unchanged"], 1);
    assert_eq!(fs::read_to_string(dir.join("runs")).unwrap(), "extracted\n");
    assert_eq!(w.run(&["read", doc], "", 0)["pdf"]["pages"], 2);
    assert_eq!(w.run(&["read", doc], "", 0)["pdf"]["attachment"], 1);
    fs::remove_file(dir.join("Outlook - Order - abc.eml")).unwrap();
    run(&w, &["render", doc, "2", "scan.png"]);
    assert!(
        fs::read(dir.join("scan.png"))
            .unwrap()
            .starts_with(b"\x89PNG")
    );
    w.run(&["render", doc, "3", "absent.png"], "", 2);
    assert!(!dir.join("absent.png").exists());
}

#[test]
fn processing_can_retry_from_the_saved_message_after_a_missing_tool() {
    let w = Workspace::new();
    let file = w.dir.path().join("order.eml");
    fs::write(&file, ORDER).unwrap();
    let receipt = run(&w, &["import", "order", "order.eml"]);
    assert!(
        receipt["warnings"][0]
            .as_str()
            .unwrap()
            .contains("pdftotext")
    );
    fs::remove_file(file).unwrap();
    tools(&w);
    let retry = run(&w, &["process", "order"]);
    assert_eq!(retry["documents"][0]["key"], "order-pdf-1");
    assert_eq!(
        run(&w, &["process", "order"])["documents"][0]["changed"],
        false
    );
    assert_eq!(w.run(&["read", "order"], "", 0)["revision"], 1);
    assert_eq!(
        fs::read_to_string(w.dir.path().join("runs")).unwrap(),
        "extracted\n"
    );
}

#[test]
fn a_standalone_pdf_survives_backup_and_a_missing_input() {
    let w = Workspace::new();
    let dir = w.dir.path();
    tools(&w);
    fs::write(dir.join("Order.PDF"), "%PDF-example").unwrap();
    let result = run(&w, &["inbox", "."]);
    assert_eq!(result["imported"][0]["key"], "pdf-Order");
    fs::remove_file(dir.join("Order.PDF")).unwrap();
    w.run(&["backup", "copy"], "", 0);
    let new = Workspace::new();
    new.run(&["recover", dir.join("copy").to_str().unwrap()], "", 0);
    tools(&new);
    let note = new.run(&["read", "pdf-Order"], "", 0);
    assert_eq!(note["pdf"]["pages"], 2);
    assert!(note["text"].as_str().unwrap().contains("22 November"));
    run(&new, &["render", "pdf-Order", "1", "page.png"]);
    new.run(&["original", "pdf-Order", "original.pdf"], "", 0);
    assert_eq!(
        fs::read(new.dir.path().join("original.pdf")).unwrap(),
        b"%PDF-example"
    );
}

#[test]
fn refresh_then_withdrawal_updates_dependents_and_preserves_old_pages() {
    let w = Workspace::new();
    tools(&w);
    let file = w.dir.path().join("order.eml");
    let scan = ["inbox", "."];
    let doc = "email-order-pdf-1";
    fs::write(&file, ORDER).unwrap();
    run(&w, &scan);
    w.run(
        &["save", "brief", "0", "--if-current", doc, "1"],
        "Due in November",
        0,
    );
    fs::write(&file, ORDER.replace("15 November", "12 November")).unwrap();
    assert_eq!(run(&w, &scan)["documents"][0]["revision"], 2);
    assert_eq!(
        w.run(&["read", "brief"], "", 0)["stale_inputs"][0]["current"],
        2
    );
    assert_eq!(w.run(&["sources", doc], "", 0)["inputs"][0]["used"], 2);
    fs::write(&file,"From: Supplier <s@example.invalid>\r\nMessage-ID: <order@example.invalid>\r\n\r\nNo PDF now").unwrap();
    let result = run(&w, &scan);
    assert_eq!(result["documents"][0]["pages"], 0);
    assert_eq!(
        w.run(&["search", "22 November"], "", 0)["matches"],
        json!([])
    );
    w.run(&["render", doc, "1", "missing.png"], "", 2);
    run(&w, &["render", doc, "1", "before.png", "1"]);
    assert_eq!(run(&w, &scan)["unchanged"], 1);
    assert_eq!(w.run(&["read", doc], "", 0)["revision"], 3);
    fs::write(&file, ORDER).unwrap();
    assert_eq!(run(&w, &scan)["documents"][0]["revision"], 4);
    w.run(&["restore", doc, "1", "4"], "", 0);
    run(&w, &scan);
    assert_eq!(w.run(&["read", doc], "", 0)["revision"], 5);
    run(&w, &["render", doc, "1", "restored.png"]);
    w.run(&["save", doc, "5"], "Owner annotation", 0);
    let scan_result = run(&w, &scan);
    assert!(
        scan_result["warnings"][0]
            .as_str()
            .unwrap()
            .contains("owner edits")
    );
    assert_eq!(w.run(&["read", doc], "", 0)["text"], "Owner annotation");
    w.run(&["render", doc, "1", "annotated.png"], "", 2);
}

#[test]
fn an_unreadable_pdf_does_not_block_a_sibling_or_replace_a_personal_note() {
    let w = Workspace::new();
    tools(&w);
    let text = ORDER.replace("\r\n", "\n");
    let marker = "\n--===============9086912336633969344==\nContent-Type: application/pdf";
    let parts = format!(
        "\n--===============9086912336633969344==\nContent-Type: text/plain\nContent-Disposition: attachment; filename=notes.txt\n\nSee report.\n{marker}\nContent-Disposition: attachment; filename=broken.pdf\n\nNot a PDF\n{marker}"
    );
    let email = text.replacen(marker, &parts, 1);
    assert_ne!(email, text);
    fs::write(w.dir.path().join("order.eml"), email).unwrap();
    w.run(&["save", "order-pdf-2", "0"], "My writing", 0);
    let result = run(&w, &["import", "order", "order.eml"]);
    assert_eq!(result["documents"][0]["key"], "order-pdf-3", "{result}");
    assert!(
        result["warnings"][0]
            .as_str()
            .unwrap()
            .contains("order-pdf-2")
    );
    assert_eq!(w.run(&["read", "order-pdf-2"], "", 0)["text"], "My writing");
    w.run(&["read", "order-pdf-1"], "", 4);
    let other = run(&w, &["import", "other", "order.eml"]);
    assert_eq!(other["documents"][0]["key"], "other-pdf-3");
    assert!(
        other["warnings"][0]
            .as_str()
            .unwrap()
            .contains("PDF header")
    );
}

#[test]
fn standalone_failure_is_recoverable_without_duplicating_the_original() {
    let w = Workspace::new();
    let file = w.dir.path().join("scan.pdf");
    fs::write(&file, "%PDF-retry").unwrap();
    let initial = run(&w, &["import", "scan", "scan.pdf"]);
    assert_eq!(initial["documents"][0]["pages"], 0);
    assert_eq!(initial["warnings"].as_array().unwrap().len(), 1);
    fs::remove_file(file).unwrap();
    tools(&w);
    let retry = run(&w, &["process", "scan"]);
    assert_eq!(retry["documents"][0]["revision"], 2);
    assert_eq!(w.run(&["read", "scan"], "", 0)["pdf"]["pages"], 2);
    assert_eq!(
        run(&w, &["process", "scan"])["documents"][0]["changed"],
        false
    );
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM originals", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
