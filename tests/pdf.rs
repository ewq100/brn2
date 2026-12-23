mod common;
use common::Workspace;
use serde_json::{Value, json};
use std::process::Command;

fn sample() -> Workspace {
    let w = Workspace::new();
    std::fs::write(
        w.dir.path().join("order.eml"),
        include_bytes!("../examples/order.eml"),
    )
    .unwrap();
    w
}

#[test]
fn invalid_attachment_and_page_numbers_create_nothing() {
    let w = sample();
    w.run(&["import", "order", "order.eml"], "", 0);
    w.run(&["extract", "order", "0", "report"], "", 2);
    w.run(&["extract", "order", "2", "report"], "", 4);
    w.run(&["read", "report"], "", 4);
    w.run(&["page", "order", "1", "0", "preview.png"], "", 2);
    assert!(!w.dir.path().join("preview.png").exists());
}

#[test]
#[ignore = "requires Poppler pdftotext and pdftoppm on PATH"]
fn extract_and_render_the_original_after_the_inbox_file_is_gone() {
    let w = sample();
    let run = |args: &[&str], code: i32| -> Value {
        let out = Command::new(env!("CARGO_BIN_EXE_brn2"))
            .current_dir(w.dir.path())
            .args(["--data-dir", "."])
            .args(args)
            .output()
            .unwrap();
        assert_eq!(
            out.status.code(),
            Some(code),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(if code == 0 { &out.stdout } else { &out.stderr }).unwrap()
    };
    let imported = run(&["import", "order", "order.eml"], 0);
    assert_eq!(imported["documents"][0]["key"], "order-pdf-1");
    assert_eq!(imported["documents"][0]["without_text"], json!([2]));
    std::fs::remove_file(w.dir.path().join("order.eml")).unwrap();
    let request = w.run(&["read", "order"], "", 0);
    assert!(request["text"].as_str().unwrap().contains("15 November"));
    let command = ["extract", "order", "1", "report"];
    let result = run(&command, 0);
    assert_eq!(result["pages"], 2);
    assert_eq!(result["without_text"], json!([2]));
    assert_eq!(run(&command, 0)["changed"], false);
    let note = w.run(&["read", "report"], "", 0);
    let text = note["text"].as_str().unwrap();
    for phrase in ["Page 1", "22 November", "Page 2", "No text"] {
        assert!(text.contains(phrase), "{text}");
    }
    // Keep quantities and prices attached to the right line item.
    let rows: Vec<_> = text
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .collect();
    for row in [["Hinge", "28", "20.00"], ["Plate", "20", "10.00"]] {
        assert!(rows.iter().any(|r| r == &row), "{text}");
    }
    assert_eq!(
        w.run(&["search", "22 November"], "", 0)["matches"],
        json!([{"key":"order-pdf-1","revision":1}, {"key":"report","revision":1}])
    );
    assert_eq!(w.run(&["sources", "report"], "", 0)["inputs"][0]["used"], 1);
    w.run(&["save", "report", "1"], "Owner edit", 0);
    run(&command, 3);
    w.run(&["save", "order", "1"], "Newer note", 0);
    let render = ["page", "order", "1", "2", "preview.png", "1"];
    run(&render, 0);
    assert!(
        std::fs::read(w.dir.path().join("preview.png"))
            .unwrap()
            .starts_with(b"\x89PNG")
    );
    run(&render, 1);
    run(&["page", "order", "1", "3", "missing.png", "1"], 2);
    assert!(!w.dir.path().join("missing.png").exists());
}
