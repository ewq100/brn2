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
    let unchanged = run(&w, &scan);
    assert_eq!(unchanged["unchanged"], 1);
    assert!(unchanged.get("documents").is_none());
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
fn generic_binary_attachment_uses_its_pdf_signature_and_keeps_its_number() {
    let w = Workspace::new();
    tools(&w);
    let order = ORDER
        .replace("application/pdf", "application/octet-stream")
        .replace("Order.pdf", "download");
    fs::write(w.dir.path().join("opaque.eml"), &order).unwrap();
    let receipt = run(&w, &["import", "order", "opaque.eml"]);
    assert_eq!(receipt["documents"][0]["key"], "order-pdf-1", "{receipt}");
    let other = order.replace("JVBERi0", "R0lGODl");
    fs::write(w.dir.path().join("attachment.eml"), other).unwrap();
    let receipt = run(&w, &["import", "other", "attachment.eml"]);
    assert!(receipt.get("documents").is_none() && receipt.get("warnings").is_none());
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
    w.run(&["original", doc, "old-report.bin", "1"], "", 0);
    w.run(
        &["attachment", "email-order", "1", "old-attachment.bin", "1"],
        "",
        0,
    );
    assert_eq!(
        fs::read(w.dir.path().join("old-attachment.bin")).unwrap(),
        fs::read(w.dir.path().join("old-report.bin")).unwrap()
    );
    assert_eq!(run(&w, &scan)["unchanged"], 1);
    assert_eq!(w.run(&["read", doc], "", 0)["revision"], 3);
    fs::write(&file, ORDER).unwrap();
    assert_eq!(run(&w, &scan)["documents"][0]["revision"], 4);
    w.run(&["restore", doc, "1", "4"], "", 0);
    run(&w, &scan);
    assert_eq!(w.run(&["read", doc], "", 0)["revision"], 5);
    run(&w, &["render", doc, "1", "restored.png"]);
    w.run(&["save", doc, "5"], "Owner annotation", 0);
    // Unchanged captures stay quiet. A genuinely different source must
    // surface the conflict, leave the annotation intact and stop retrying it.
    let unchanged = run(&w, &scan);
    assert_eq!(unchanged["unchanged"], 1);
    assert!(unchanged.get("warnings").is_none());
    fs::write(&file, ORDER.replace("15 November", "17 November")).unwrap();
    let scan_result = run(&w, &scan);
    assert!(
        scan_result["warnings"][0]
            .as_str()
            .unwrap()
            .contains("owner edits")
    );
    assert_eq!(w.run(&["read", doc], "", 0)["text"], "Owner annotation");
    assert!(run(&w, &["process"]).get("warnings").is_none());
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

#[cfg(target_os = "macos")]
#[test]
fn codex_gets_only_a_read_pdf_and_the_revision_selected_before_a_late_import() {
    use std::io::Write;
    use std::process::Stdio;
    use std::time::{Duration, Instant};
    let w = Workspace::new();
    let dir = w.dir.path();
    tools(&w);
    fs::write(dir.join("order.eml"), ORDER).unwrap();
    run(&w, &["import", "order", "order.eml"]);
    run(&w, &["extract", "order", "1", "unselected"]);
    w.run(
        &["save", "unread", "0", "--if-current", "order", "1"],
        "Another summary",
        0,
    );
    w.run(
        &["save", "forged", "0", "--if-current", "order", "1"],
        "PDF text from [[order@1]], attachment 1.",
        0,
    );
    // The test double can see its own temporary directory only. BRN handles
    // PDF bytes in the separate owner process.
    let client = Workspace::new();
    let home = client.dir.path();
    program(
        &client,
        "codex",
        r#"
read -r init
echo '{"id":1,"result":{}}'
read -r initialized
read -r account
echo '{"id":2,"result":{"account":{"type":"chatgpt"}}}'
read -r models
echo '{"id":6,"result":{"data":[{"model":"gpt-6.3-astra","supportedReasoningEfforts":[{"reasoningEffort":"persistent"}]}]}}'
read -r thread
printf '%s\n' "$thread" > "$HOME/thread"
echo '{"id":3,"result":{"model":"gpt-6.3-astra","modelProvider":"openai","reasoningEffort":"persistent","isolatedDynamicTools":true,"thread":{"id":"tmp"}}}'
read -r turn
echo ready > "$HOME/ready"
while [ ! -f "$HOME/resume" ]; do /bin/sleep 0.01; done
i=0
while IFS= read -r line <&3; do
    printf '%s\n' "$line"
    read -r reply
    printf '%s\n' "$reply" > "$HOME/reply$i"
    i=$((i+1))
done 3< "$HOME/calls"
echo '{"method":"item/completed","params":{"item":{"phase":"final_answer","text":"Confirmed [[order-pdf-1@1]] page 2."}}}'
echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}'
"#,
    );
    let doc = "order-pdf-1";
    let page = |key: &str, n: usize| json!({"tool":"page","arguments":{"key":key,"page":n}});
    let calls = [
        page(doc, 1),
        json!({"tool":"read","arguments":{"keys":[doc,"forged","order"]}}),
        page("unselected", 1),
        page("forged", 1),
        page("order", 1),
        page(doc, 0),
        page(doc, 3),
        json!({"tool":"page","arguments":{"key":doc,"page":1,"attachment":2}}),
        page(doc, 2),
        json!({"tool":"read","arguments":{"keys":["unread","unselected"]}}),
    ];
    let mut requests = fs::File::create(home.join("calls")).unwrap();
    for (i, p) in calls.iter().enumerate() {
        writeln!(
            requests,
            "{}",
            json!({"id":i+10,"method":"item/tool/call","params":p})
        )
        .unwrap();
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .env("HOME", home)
        .env("PATH", std::env::join_paths([home, dir]).unwrap())
        .current_dir(dir)
        .args(["--data-dir", ".", "ask", "codex"])
        .args([doc, "forged", "order", "unread"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "Check the gate.").unwrap();
    let start = Instant::now();
    while !home.join("ready").exists() {
        assert!(start.elapsed() < Duration::from_secs(8), "No agent turn");
        std::thread::sleep(Duration::from_millis(10));
    }
    fs::write(
        dir.join("order.eml"),
        "From: S <s@example.invalid>\r\nMessage-ID: <b@x>\r\n\r\nNo PDF now",
    )
    .unwrap();
    run(&w, &["import", "order", "order.eml"]);
    assert_eq!(w.run(&["read", doc], "", 0)["revision"], 2);
    fs::write(home.join("resume"), "").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    let read = |file: &str| -> Value {
        serde_json::from_slice(&fs::read(home.join(file)).unwrap()).unwrap()
    };
    assert!(
        read("thread")["params"]["dynamicTools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["name"] == "page")
    );
    for i in [0, 2, 3, 4, 5, 6, 7, 9] {
        let reply = read(&format!("reply{i}"));
        assert_eq!(reply["result"]["success"], false, "{reply}");
        assert!(!reply.to_string().contains("imageUrl"));
    }
    let response = read("reply8");
    let image = &response["result"]["contentItems"][0];
    assert_eq!(image["type"], "inputImage", "{response}");
    assert!(
        image["imageUrl"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,iVBOR")
    );
    assert_eq!(
        result["pages"],
        json!([{"key":doc,"revision":1,"page":2,"attachment":1,"email":{"key":"order","revision":1}}])
    );
    assert_eq!(result["answer"], "Confirmed [[order-pdf-1@1]] page 2.");
    assert_eq!(
        result["opened"],
        json!([{"key":"forged","revision":1},{"key":"order","revision":1},{"key":doc,"revision":1}])
    );
    let warnings = result["warnings"].to_string();
    for key in ["order", doc] {
        assert!(
            warnings.contains(&format!("{key}@1")) && warnings.contains(&format!("{key}@2")),
            "{result}"
        );
    }
    assert!(warnings.contains("forged@1") && warnings.contains("stale"));
    assert!(!warnings.contains("unread") && !warnings.contains("unselected"));
    assert!(!result.to_string().contains("base64"));
}

#[test]
fn nested_mail_appends_its_pdf_after_all_outer_attachments() {
    let w = Workspace::new();
    tools(&w);
    let wrapped = format!(
        "From: Dispatch <d@example.invalid>\r\nMessage-ID: <forward@example.invalid>\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=outer\r\n\r\n--outer\r\nContent-Type: message/rfc822\r\nContent-Disposition: attachment; filename=forward.eml\r\n\r\n{ORDER}\r\n--outer\r\nContent-Type: text/plain\r\nContent-Disposition: attachment; filename=local.txt\r\n\r\nlocal\r\n--outer--\r\n"
    );
    fs::write(w.dir.path().join("package.eml"), wrapped).unwrap();
    let receipt = run(&w, &["import", "packet", "package.eml"]);
    assert_eq!(receipt["documents"][0]["key"], "packet-pdf-3", "{receipt}");
    let email = w.run(&["read", "packet"], "", 0);
    let body = email["text"].as_str().unwrap();
    assert!(body.contains("Attachment 2: local.txt"));
    assert!(body.contains("Attachment 3: Order.pdf"));
    assert!(!body.contains("15 November"));
    w.run(&["attachment", "packet", "3", "inner.pdf"], "", 0);
    assert!(
        fs::read(w.dir.path().join("inner.pdf"))
            .unwrap()
            .starts_with(b"%PDF-")
    );
    run(&w, &["render", "packet-pdf-3", "2", "page.png"]);
}

#[test]
fn retry_all_uses_stored_originals_and_skips_successes_and_owner_edits() {
    let w = Workspace::new();
    let dir = w.dir.path();
    fs::write(dir.join("order.eml"), ORDER).unwrap();
    fs::write(dir.join("notes.pdf"), "%PDF-sample").unwrap();
    for key in ["a", "edited"] {
        run(&w, &["import", key, "order.eml"]);
    }
    run(&w, &["import", "b", "notes.pdf"]);
    w.run(&["save", "edited", "1"], "Private annotation", 0);
    fs::remove_file(dir.join("order.eml")).unwrap();
    fs::remove_file(dir.join("notes.pdf")).unwrap();
    assert_eq!(
        run(&w, &["process"])["warnings"].as_array().unwrap().len(),
        2
    );
    tools(&w);
    let result = run(&w, &["process"]);
    let docs = result["documents"].as_array().unwrap();
    assert_eq!(docs.len(), 2, "{result}");
    assert_eq!(docs[0]["key"], "a-pdf-1");
    assert_eq!(docs[1]["key"], "b");
    assert_eq!(w.run(&["read", "a-pdf-1"], "", 0)["pdf"]["pages"], 2);
    assert_eq!(w.run(&["read", "b"], "", 0)["revision"], 2);
    w.run(&["read", "edited-pdf-1"], "", 4);
    assert_eq!(
        w.run(&["read", "edited"], "", 0)["text"],
        "Private annotation"
    );
    assert!(run(&w, &["process"]).get("documents").is_none());
    assert_eq!(
        fs::read_to_string(dir.join("runs")).unwrap(),
        "extracted\nextracted\n"
    );
}

#[test]
#[cfg(target_os = "macos")]
fn a_missing_renderer_is_visible_and_the_agent_only_gets_text() {
    use std::io::Write;
    use std::process::Stdio;
    let w = Workspace::new();
    let dir = w.dir.path();
    tools(&w);
    fs::write(dir.join("order.eml"), ORDER).unwrap();
    run(&w, &["import", "order", "order.eml"]);
    w.run(&["save", "hidden", "0"], "Old", 0);
    w.run(
        &["save", "summary", "0", "--if-current", "hidden", "1"],
        "Gate pending",
        0,
    );
    w.run(&["save", "hidden", "1"], "New", 0);
    let client = Workspace::new();
    let home = client.dir.path();
    program(
        &client,
        "codex",
        r#"
read -r init
echo '{"id":1,"result":{}}'
read -r initialized
read -r account
echo '{"id":2,"result":{"account":{"type":"chatgpt"}}}'
read -r models
echo '{"id":6,"result":{"data":[{"model":"gpt-6.3-astra","supportedReasoningEfforts":[{"reasoningEffort":"persistent"}]}]}}'
read -r thread
printf '%s\n' "$thread" > "$HOME/thread"
echo '{"id":3,"result":{"model":"gpt-6.3-astra","modelProvider":"openai","reasoningEffort":"persistent","isolatedDynamicTools":true,"thread":{"id":"tmp"}}}'
read -r turn
echo '{"id":10,"method":"item/tool/call","params":{"tool":"read","arguments":{"keys":["order-pdf-1","summary"]}}}'
read -r reply
echo '{"method":"item/completed","params":{"item":{"phase":"final_answer","text":"Gate unknown"}}}'
echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}'
"#,
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .env("HOME", home)
        .env("PATH", home)
        .current_dir(dir)
        .args(["--data-dir", ".", "ask", "codex", "order-pdf-1", "summary"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "Which gate?").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{output:?}");
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["opened"][0]["key"], "order-pdf-1");
    assert!(!result.to_string().contains("hidden"));
    assert_eq!(result["warnings"].as_array().unwrap().len(), 2);
    assert!(
        result["warnings"][1]
            .as_str()
            .unwrap()
            .contains("summary@1")
    );
    assert!(
        result["warnings"][0]
            .as_str()
            .is_some_and(|s| s.contains("pdftoppm"))
    );
    let thread: Value = serde_json::from_slice(&fs::read(home.join("thread")).unwrap()).unwrap();
    assert!(
        !thread["params"]["dynamicTools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["name"] == "page")
    );
}
