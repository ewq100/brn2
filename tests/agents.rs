mod common;

use common::Workspace;
use serde_json::json;

#[test]
fn agent_choices_belong_to_one_library_and_can_be_reset_offline() {
    let w = Workspace::new();
    w.run(&["init"], "", 0);
    let defaults = w.run(&["agent"], "", 0);
    assert_eq!(
        defaults["codex"],
        json!({"model":"gpt-6.3-astra","effort":"low"})
    );
    assert_eq!(
        defaults["kiro"],
        json!({"model":"claude-opus-5.5","effort":"medium"})
    );
    w.run(
        &[
            "agent",
            "kiro",
            "--model",
            "claude-sonnet-5.5",
            "--effort",
            "high",
        ],
        "",
        0,
    );
    w.run(&["agent", "codex", "--effort", "persistent"], "", 0);
    let selected = w.run(&["agent"], "", 0);
    assert_eq!(
        selected["kiro"],
        json!({"model":"claude-sonnet-5.5","effort":"high"})
    );
    assert_eq!(selected["codex"]["effort"], "persistent");
    for (flag, value) in [
        ("--model", "auto"),
        ("--model", "--agent"),
        ("--model", "bad\nname"),
        ("--effort", "med"),
        ("--effort", "persistent"),
        ("--effort", ""),
    ] {
        w.run(&["agent", "kiro", flag, value], "", 2);
    }
    w.run(&["agent", "other"], "", 2);
    w.run(&["agent", "codex", "--effort"], "", 2);
    assert_eq!(w.run(&["agent"], "", 0), selected);
    w.run(&["backup", "copy"], "", 0);
    let recovered = Workspace::new();
    recovered.run(
        &["recover", w.dir.path().join("copy").to_str().unwrap()],
        "",
        0,
    );
    assert_eq!(recovered.run(&["agent"], "", 0), selected);
    w.run(&["agent", "kiro", "--reset"], "", 0);
    assert_eq!(w.run(&["agent", "kiro"], "", 0), defaults["kiro"]);
    assert_eq!(w.run(&["agent", "codex"], "", 0), selected["codex"]);
    w.run(&["agent", "codex", "--reset"], "", 0);
    assert_eq!(w.run(&["agent"], "", 0), defaults);
    let other = Workspace::new();
    other.run(&["init"], "", 0);
    assert_eq!(other.run(&["agent"], "", 0), defaults);
}
