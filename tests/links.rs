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

#[test]
fn used_by_follows_recorded_revisions_through_a_diamond_and_a_completed_task() {
    let w = Workspace::new();
    w.run(&["save", "Port", "0"], "Last ferry 23:10", 0);
    for note in ["Schedule", "Notice", "Removed"] {
        w.run(
            &["save", note, "0", "--if-current", "Port", "1"],
            "Friday sailing",
            0,
        );
    }
    w.run(
        &[
            "save",
            "Guide",
            "0",
            "--if-current",
            "Schedule",
            "1",
            "--if-current",
            "Notice",
            "1",
        ],
        "Two paths",
        0,
    );
    w.run(&["save", "Mention", "0"], "Compare [[Port@1]]", 0);
    w.run(
        &[
            "work",
            "add",
            "Delivery",
            "Send guide",
            "--document",
            "Guide",
        ],
        "",
        0,
    );
    w.run(
        &[
            "work",
            "done",
            "Delivery",
            "1",
            "--version",
            "1",
            "--note",
            "Delivered in person",
        ],
        "",
        0,
    );
    w.run(&["save", "Removed", "1"], "Now independent", 0);
    w.run(&["save", "Port", "1"], "Last ferry 22:40", 0);
    w.run(
        &["save", "Notice", "1", "--if-current", "Port", "2"],
        "New sailing",
        0,
    );
    w.run(
        &[
            "save",
            "Both",
            "0",
            "--if-current",
            "Notice",
            "2",
            "--if-current",
            "Guide",
            "1",
        ],
        "Two source versions",
        0,
    );
    let watch = w.run(&["changes"], "", 0);
    w.run(&["changes", "mark", watch["mark"].as_str().unwrap()], "", 0);
    let result = w.run(&["used-by", "Port"], "", 0);
    assert_eq!(
        result,
        json!({"key":"Port","revision":2,"used_by":[
            {"key":"Schedule","revision":1,"used":[1],"direct":true},
            {"key":"Both","revision":1,"used":[1,2],"direct":false},
            {"key":"Delivery","revision":2,"used":[1],"direct":false},
            {"key":"Guide","revision":1,"used":[1],"direct":false},
            {"key":"Notice","revision":2,"used":[2],"direct":true}
        ]})
    );
    assert_eq!(w.run(&["used-by", "Mention"], "", 0)["used_by"], json!([]));
    w.run(&["used-by", "Unknown"], "", 4);
    assert_eq!(w.run(&["changes"], "", 0)["items"], json!([]));
}
