//! Exercise the same frozen SQLite selection as the provider tools, offline.
#[path = "common/selection.rs"]
mod selection;
use selection::Selection;
use serde_json::{Value, json};

fn note(s: &mut Selection, key: &str, body: &str) {
    s.add(json!({"key":key, "revision":1, "text":body}));
}

fn explore(s: &mut Selection, q: &str) -> Value {
    s.tools.explore_enabled = true;
    let result = s.call("explore", &json!({"query":q}));
    assert!(result["notes"].is_array(), "{result}");
    assert!(result.to_string().len() <= 8192);
    for n in result["notes"].as_array().unwrap() {
        assert_eq!(
            s.tools.opened.get(n["key"].as_str().unwrap()).copied(),
            n["revision"].as_i64()
        );
    }
    result
}

fn keys(v: &Value) -> Vec<&str> {
    v["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["key"].as_str().unwrap())
        .collect()
}

#[test]
fn reverse_assignment_cycle_and_withdrawal() {
    let mut s = Selection::new();
    note(&mut s, "A", "Hearth is assigned in the register.");
    note(
        &mut s,
        "B",
        "Assignment [[A]] withdrawn. No replacement. Rules [[C]].",
    );
    note(
        &mut s,
        "C",
        "Rule for batch 5. Check [[B]]. Also see [[D]].",
    );
    note(&mut s, "D", "Beyond two hops.");
    let result = explore(&mut s, "hearth");
    assert_eq!(keys(&result), ["A", "B", "C"]);
    assert_eq!(result["notes"][1]["via"], "backlink");
    assert_eq!(result["notes"][1]["from"], "A");
    assert!(
        result["notes"][1]["text"]
            .as_str()
            .unwrap()
            .contains("withdrawn")
    );
    assert_eq!(result["truncated"], true);
    assert!(!s.tools.opened.contains_key("D"));
    assert_eq!(
        s.call("read", &json!({"keys":["D"]}))["notes"][0]["text"],
        "Beyond two hops."
    );
}

#[test]
fn limits_do_not_count_unshown_content_as_opened() {
    let mut s = Selection::new();
    let mut links = String::new();
    for i in 0..80 {
        note(&mut s, &format!("Extra {i}"), "Background only.");
        links.push_str(&format!("[[Extra {i}]] "));
    }
    note(&mut s, "Brief", &format!("See [[Assignment]]. {links}"));
    note(&mut s, "Assignment", "The ferry rule in [[Rule]] applies.");
    note(&mut s, "Rule", "Timing approved.");
    let result = explore(&mut s, "Brief");
    assert_eq!(keys(&result).len(), 4);
    assert!(keys(&result).contains(&"Rule"));
    assert_eq!(result["truncated"], true);
    assert_eq!(s.tools.opened.len(), 4);
    let mut s = Selection::new();
    assert!(
        s.call("explore", &json!({"query":"x"}))
            .get("error")
            .is_some()
    );
    s.tools.explore_enabled = true;
    for bad in [
        json!({"query":""}),
        json!({"query":1}),
        json!({"query":"x", "keys":["A"]}),
        json!({"query":"x".repeat(300)}),
    ] {
        assert!(s.call("explore", &bad).get("error").is_some());
    }
    assert!(keys(&explore(&mut s, "nowhere")).is_empty());
    assert!(s.tools.opened.is_empty());
}

#[test]
fn excerpts_keep_the_page_or_part_and_never_grant_a_full_read() {
    let mut s = Selection::new();
    let long = "Õ".repeat(9000);
    s.add(json!({"key":"scan","revision":2, "text":format!("Travel\n\n## Page 1\n\n{long}\n\n## Page 2\n\n{long}JÕGI departs at noon."),"pdf":{"pages":2}}));
    note(&mut s, "memo", &format!("{long}Sailing times confirmed."));
    for (q, key, unit) in [("Jõgi", "scan", "page"), ("sailing", "memo", "part")] {
        let v = explore(&mut s, q);
        let hit = &v["notes"][0];
        assert_eq!(hit[unit], 2);
        assert!(
            hit["text"]
                .as_str()
                .unwrap()
                .to_lowercase()
                .contains(&q.to_lowercase())
        );
        assert_eq!(hit["excerpt"], true);
        assert_eq!(v["truncated"], true);
        assert!(s.tools.parts[key].read.is_empty());
        s.call("read", &json!({"keys":[key],(unit):2}));
        assert_eq!(
            s.tools.parts[key].read.iter().copied().collect::<Vec<_>>(),
            [2]
        );
    }
}

#[test]
fn recorded_inputs_and_corrections_obey_the_snapshot_at_every_hop() {
    let mut s = Selection::new();
    s.add(json!({"key":"Guide", "revision":1, "text":"Approved lunch.", "stale_inputs":["old"]}));
    note(&mut s, "Assignment", "The spreadsheet sets the rate.");
    s.db.execute_batch("INSERT INTO revisions VALUES ('Sheet',1,'Do not repeat'),('Outside',1,'Approved lunch. Private [[Guide]]');").unwrap();
    s.add(json!({"key":"Sheet","revision":2,"text":"Signed at noon."}));
    s.db.execute_batch("INSERT INTO revision_inputs VALUES ('Guide',1,'Assignment',1),('Assignment',1,'Sheet',1),('Guide',1,'Outside',1);
        INSERT INTO revisions VALUES ('Sheet',3,'After the snapshot');").unwrap();
    let v = explore(&mut s, "approved lunch");
    assert_eq!(keys(&v), ["Guide", "Assignment", "Sheet"]);
    assert_eq!(v["notes"][0]["stale"], true);
    assert_eq!(v["notes"][1]["via"], "source");
    assert_eq!(v["notes"][2]["via"], "newer_source");
    assert_eq!(v["notes"][2]["revision"], 2);
    assert_eq!(v["notes"][2]["text"], "Signed at noon.");
    assert!(!v.to_string().contains("Outside"));
    assert!(keys(&explore(&mut s, "private")).is_empty());
    assert_eq!(keys(&explore(&mut s, "Signed at noon")), ["Sheet"]);
    s.tools.through = Some(4);
    assert_eq!(
        keys(&explore(&mut s, "Signed at noon")),
        ["Sheet", "Assignment", "Guide"]
    );
}

#[test]
fn no_crossing_a_hidden_correction_or_disclosing_a_hidden_reference() {
    let mut s = Selection::new();
    s.add(json!({"key":"Guide","revision":1,"text":"Call [[Hidden-id@1]] before booking.", "stale_inputs":["changed"]}));
    note(&mut s, "Public", "This other note is unrelated.");
    s.db.execute_batch("INSERT INTO revisions VALUES ('Hidden-id',1,'Secret [[Public]]'),('Hidden-id',2,'Corrected [[Public]]');
        INSERT INTO revision_inputs VALUES ('Guide',1,'Hidden-id',1);").unwrap();
    let v = explore(&mut s, "Guide");
    assert_eq!(keys(&v), ["Guide"]);
    assert_eq!(v["notes"][0]["stale"], true);
    assert!(!v.to_string().contains("Hidden-id"), "{v}");
    assert_eq!(v["notes"][0]["incomplete"], true);
    assert_eq!(s.tools.opened.len(), 1);
}

#[test]
fn a_long_bridge_shows_the_actual_assignment_and_a_later_read_completes_it() {
    let mut s = Selection::new();
    note(
        &mut s,
        "Workshop",
        "The Meadow stage is assigned in [[Register]].",
    );
    note(
        &mut s,
        "Register",
        &format!(
            "{}\nAssigned to Elm. See [[Schedule@1]].",
            "x".repeat(22000)
        ),
    );
    s.add(json!({"key":"Schedule","revision":2,"text":"Elm starts at noon."}));
    let v = explore(&mut s, "Meadow");
    assert_eq!(keys(&v), ["Workshop", "Register", "Schedule"]);
    assert_eq!(v["notes"][1]["part"], 2);
    assert!(
        v["notes"][1]["text"]
            .as_str()
            .unwrap()
            .contains("Assigned to Elm.")
    );
    assert_eq!(v["notes"][2]["via"], "newer_link");
    assert_eq!(v["notes"][2]["revision"], 2);
    for part in 1..=2 {
        s.call("read", &json!({"keys":["Register"],"part":part}));
    }
    explore(&mut s, "Meadow");
    let coverage = &s.tools.parts["Register"];
    assert!(coverage.excerpts.is_empty());
    assert_eq!(coverage.read.len(), 2);
}

#[test]
fn an_empty_or_entirely_withheld_passage_cannot_supply_a_citation() {
    let mut s = Selection::new();
    note(&mut s, "Map", "[[Missing]]");
    note(&mut s, "Map fragment", "  ");
    let v = explore(&mut s, "Map");
    assert!(keys(&v).is_empty() && s.tools.opened.is_empty());
    assert_eq!(v["truncated"], true);
}

#[test]
fn clipping_a_long_text_part_cannot_reveal_the_tail_of_a_private_link() {
    let mut s = Selection::new();
    note(
        &mut s,
        "Log",
        &format!(
            "{}[[Hidden-label-withheld]] Delivery arrives on Tuesday.",
            "x".repeat(16_379)
        ),
    );
    let v = explore(&mut s, "Tuesday");
    // Both overlapping parts contain the clue. A match further on must use part 2.
    assert!(!v.to_string().contains("withheld"));
    note(
        &mut s,
        "Receipt",
        &format!(
            "{}[[Hidden-label-withheld]] {} paid.",
            "x".repeat(16_379),
            ".".repeat(266)
        ),
    );
    let v = explore(&mut s, "paid");
    assert_eq!(v["notes"][0]["part"], 2);
    assert!(!v.to_string().contains("withheld"));
    assert!(v["notes"][0]["text"].as_str().unwrap().contains("paid"));
}

#[test]
fn escaped_bytes_and_an_oversized_key_cannot_give_credit_for_unseen_evidence() {
    let mut s = Selection::new();
    let key = "x".repeat(9000);
    note(&mut s, &key, "Marker");
    let v = explore(&mut s, "marker");
    assert!(keys(&v).is_empty() && s.tools.opened.is_empty());
    assert_eq!(v["truncated"], true);
    let text = "\u{1}".repeat(580);
    for i in 0..5 {
        note(&mut s, &format!("Option {i}"), &text);
    }
    let v = explore(&mut s, "option");
    assert_eq!(v["truncated"], true);
    assert_eq!(keys(&v).len(), 2);
    assert_eq!(s.tools.opened.len(), 2);
}

#[cfg(target_os = "macos")]
mod common;

#[cfg(target_os = "macos")]
#[test]
fn cli_exposes_the_tool_only_on_request_and_follows_a_reply_with_a_new_subject() {
    use std::{
        fs,
        io::Write,
        os::unix::fs::PermissionsExt,
        process::{Command, Stdio},
    };
    let w = common::Workspace::new();
    for (name, headers, body) in [
        (
            "Schedule",
            "Message-ID: <75@example.invalid>",
            "Signed decision. Use 15 minutes.",
        ),
        (
            "Dispatch",
            "Message-ID: <79@example.invalid>\r\nIn-Reply-To: <75@example.invalid>",
            "Approved change. Use 11 minutes.",
        ),
        (
            "Private",
            "Message-ID: <81@example.invalid>\r\nIn-Reply-To: <79@example.invalid>",
            "Secret.",
        ),
    ] {
        let path = format!("{name}.eml");
        fs::write(w.dir.path().join(&path),format!("From: Logistics <logistics@example.invalid>\r\nSubject: {name}\r\n{headers}\r\n\r\n{body}")).unwrap();
        w.run(&["import", name, &path], "", 0);
    }
    w.run(
        &["save", "Handbook", "0", "--if-current", "Schedule", "1"],
        "Q4 cycle is 15 minutes.",
        0,
    );
    let home = tempfile::tempdir().unwrap();
    let dir = home.path();
    let shim = dir.join("codex");
    fs::write(&shim, include_str!("common/codex.sh")).unwrap();
    fs::set_permissions(shim, fs::Permissions::from_mode(0o700)).unwrap();
    let usage = json!({"method":"thread/tokenUsage/updated","params":{"tokenUsage":{"total":{
        "totalTokens":85,"inputTokens":80,"cachedInputTokens":30,"outputTokens":5}}}});
    let answer = json!({"method":"item/completed","params":{"item":{"phase":"final_answer","text":"Follow the schedule."}}});
    fs::write(dir.join("answer"), format!("{usage}\n{answer}\n")).unwrap();
    let call = |arm: Option<&str>, two: bool, query: &str| {
        let request = json!({"id":10,"method":"item/tool/call","params":{"tool":"explore","arguments":{"query":query}}});
        fs::write(dir.join("read"), format!("{request}\n")).unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_brn2"));
        cmd.env_clear()
            .env("PATH", dir)
            .env("HOME", dir)
            .current_dir(w.dir.path())
            .args(["--data-dir", ".", "ask", "codex", "Handbook", "Schedule"]);
        if let Some(flag) = arm {
            cmd.env("BRN_EXPLORE", flag);
        }
        if !two {
            cmd.arg("Dispatch");
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(b"Which cycle?")
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let reply: Value = serde_json::from_slice(&out.stdout).unwrap();
        let file =
            |name| serde_json::from_slice::<Value>(&fs::read(dir.join(name)).unwrap()).unwrap();
        let tools = file("thread")["params"]["dynamicTools"].clone();
        assert_eq!(
            tools
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["name"] == "explore"),
            arm == Some("1")
        );
        let tool = file("evidence");
        let body: Value =
            serde_json::from_str(tool["result"]["contentItems"][0]["text"].as_str().unwrap())
                .unwrap();
        (reply, body, file("turn"))
    };
    for arm in [None, Some("0")] {
        let (reply, denied, _) = call(arm, false, "Q4");
        assert!(denied.get("error").is_some());
        assert_eq!(reply["opened"], json!([]));
    }
    let (_, _, baseline) = call(Some("0"), false, "Q4");
    let (reply, body, prompt) = call(Some("1"), false, "Q4");
    assert_eq!(prompt, baseline);
    assert_eq!(keys(&body), ["Handbook", "Schedule", "Dispatch"]);
    assert_eq!(body["notes"][2]["via"], "reply");
    assert!(
        body["notes"][2]["text"]
            .as_str()
            .unwrap()
            .contains("11 minutes")
    );
    assert!(!body.to_string().contains("Private") && !body.to_string().contains("Secret"));
    assert_eq!(reply["opened"].as_array().unwrap().len(), 3);
    assert_eq!(reply["retrieval"]["explore_calls"], 1);
    assert_eq!(reply["retrieval"]["notes"], 3);
    assert_eq!(reply["tokens"], 85);
    assert_eq!(reply["usage"], json!({"input":80,"cached":30,"output":5}));
    let (_, limited, _) = call(Some("1"), true, "Q4");
    assert_eq!(keys(&limited), ["Handbook", "Schedule"]);
    assert!(
        !limited.to_string().contains("Dispatch") && !limited.to_string().contains("11 minutes")
    );
    let (_, reverse, _) = call(Some("1"), false, "Dispatch");
    assert_eq!(reverse["notes"][1]["via"], "in_reply_to");
    w.run(
        &["save", "Handbook", "1"],
        &format!("{}Q4 at noon.", "x".repeat(900)),
        0,
    );
    let (reply, _, _) = call(Some("1"), false, "Q4");
    assert_eq!(reply["partial_read"], true);
    assert_eq!(reply["parts"][0]["excerpts"], json!([1]));
    assert_eq!(reply["parts"][0]["read"], json!([]));
}
