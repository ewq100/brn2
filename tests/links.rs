mod common;

use common::Workspace;
use serde_json::json;

#[test]
fn links_follow_the_latest_text_but_citations_keep_their_revision() {
    let w = Workspace::new();
    w.run(&["save", "Report", "0"], "22 November", 0);
    w.run(
        &["save", "Card", "0"],
        "See [[Report@1]], [[Report]] and [[Report@1]].",
        0,
    );
    let first = w.run(&["links", "Card"], "", 0);
    assert_eq!(
        first["links"],
        json!([{"key":"Report","revision":1,"current":1}])
    );
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));

    w.run(&["save", "Report", "1"], "30 November", 0);
    w.run(&["save", "Current", "0"], "[[Report]]", 0);
    let updated = w.run(&["links", "Card"], "", 0);
    assert_eq!(
        updated["links"],
        json!([
            {"key":"Report","revision":1,"current":2},
            {"key":"Report","revision":2,"current":2}
        ])
    );
    let now = w.run(&["links", "Report"], "", 0);
    assert_eq!(
        now["backlinks"],
        json!([{"key":"Card","revision":1},{"key":"Current","revision":1}])
    );
    let old = w.run(&["links", "Report", "1"], "", 0);
    assert_eq!(old["backlinks"], json!([{"key":"Card","revision":1}]));
    w.run(&["save", "Card", "1"], "Removed.", 0);
    assert_eq!(
        w.run(&["links", "Report", "1"], "", 0)["backlinks"],
        json!([])
    );
    assert_eq!(
        w.run(&["links", "Card", "1"], "", 0)["links"],
        updated["links"]
    );
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
}

#[test]
fn a_link_never_substitutes_a_different_revision_or_a_similar_key() {
    let w = Workspace::new();
    let key = "Õnne @ West_%";
    w.run(&["save", key, "0"], "Private text", 0);
    w.run(
        &["save", "Card", "0"],
        "[[Missing]] [[Õnne @ West_%@7]] [[missing bracket",
        0,
    );
    w.run(
        &["save", "Different", "0"],
        "[[Õnne @ West_%x]] [[õnne @ West_%]] [[Õnne @ West_%\n]]",
        0,
    );
    let receipt = w.run(&["links", "Card"], "", 0);
    assert_eq!(
        receipt["links"],
        json!([
            {"key":"Missing","revision":0,"current":0},
            {"key":key,"revision":7,"current":1}
        ])
    );
    assert!(!receipt.to_string().contains("Private text"));
    w.run(&["links", key, "7"], "", 4);
    w.run(&["links", "Missing"], "", 4);
    w.run(&["save", "Missing", "0"], "[[Card]]", 0);
    let receipt = w.run(&["links", "Card"], "", 0);
    assert_eq!(receipt["links"][0]["revision"], 1);
    assert_eq!(
        receipt["backlinks"],
        json!([{"key":"Missing","revision":1}])
    );
    assert_eq!(w.run(&["links", key], "", 0)["backlinks"], json!([]));
}
