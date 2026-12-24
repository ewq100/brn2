mod common;

use common::Workspace;
use serde_json::json;

#[test]
fn projects_are_reusable_selections_separate_from_notes() {
    let w = Workspace::new();
    w.run(&["save", "Pier", "0"], "Schedule", 0);
    w.run(&["save", "Map", "0"], "See [[Pier]]", 0);
    let before = w.run(&["resume"], "", 0);
    let name = "Põhja festival";
    let project = w.run(&["project", "save", name, "Pier", "Map", "Map"], "", 0);
    assert_eq!(project, json!({"name":name, "keys":["Map", "Pier"]}));
    w.run(&["project", "save", name, "Unknown"], "", 4);
    w.run(&["project", "save", name], "", 2);
    w.run(&["project", "save", " ", "Pier"], "", 2);
    assert_eq!(
        w.run(&["project", "list"], "", 0)["projects"],
        json!([project])
    );
    assert_eq!(w.run(&["resume"], "", 0), before);
    w.run(&["read", name], "", 4);
    w.run(&["backup", "copy"], "", 0);
    w.run(&["project", "save", name, "Map"], "", 0);
    assert_eq!(
        w.run(&["project", "list"], "", 0)["projects"][0]["keys"],
        json!(["Map"])
    );
    w.run(&["project", "forget", name], "", 0);
    assert_eq!(w.run(&["project", "list"], "", 0)["projects"], json!([]));
    assert_eq!(w.run(&["resume"], "", 0), before);
    let restored = Workspace::new();
    let copy = w.dir.path().join("copy");
    restored.run(&["recover", copy.to_str().unwrap()], "", 0);
    assert_eq!(
        restored.run(&["project", "list"], "", 0)["projects"],
        json!([project])
    );
}
