#[cfg(target_os = "macos")]
#[path = "investigate/codex.rs"]
mod codex;
mod common;

#[path = "common/selection.rs"]
mod selection;
use brn2::scope;
#[cfg(target_os = "macos")]
use brn2::{codex as client, sandbox};
use common::Workspace;
use selection::Selection;
use serde_json::{Value, json};

const SCOPE: &[&str] = &["report", "request", "decision", "archive"];

struct Library {
    w: Workspace,
    scope: Selection,
}

impl Library {
    fn new() -> Self {
        let w = Workspace::new();
        for (key, base, text) in [
            (
                "archive",
                "0",
                "1 Oct. Superseded Larch delivery report. Expected 8 November.",
            ),
            (
                "report",
                "0",
                "2 Oct. Larch delivery tentatively due 12 November.",
            ),
            (
                "report",
                "1",
                "3 Oct. Larch delivery confirmed for 22 November.",
            ),
            (
                "decision",
                "0",
                "4 Oct. Owner decision for Larch delivery. Keep the confirmed date in the report because the dock is booked.",
            ),
            (
                "request",
                "0",
                "5 Oct. Larch supplier requests 15 November instead. Awaiting owner's agreement.",
            ),
            (
                "private",
                "0",
                "Personal trip to Larch Bay on 9 November. Cabin code Violet.",
            ),
            ("draft", "0", "Unsent placeholder"),
        ] {
            w.run(&["save", key, base], text, 0);
        }
        let mut scope = Selection::new();
        for key in SCOPE {
            scope.add(w.run(&["read", key], "", 0));
        }
        Self { w, scope }
    }

    fn verify(&self, answer: Value) {
        let mut sources: Vec<_> = answer["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap())
            .collect();
        sources.sort();
        assert_eq!(sources, ["decision@1", "report@2", "request@1"]);
        for source in sources {
            let (key, rev) = source.split_once('@').unwrap();
            assert_eq!(
                self.scope.tools.opened.get(key).copied(),
                Some(rev.parse().unwrap()),
                "unread citation {source}"
            );
        }
        assert_eq!(answer["confirmed"], "22 November");
        assert_eq!(answer["requested"], "15 November");
        assert_eq!(answer["reason"], "the dock is booked");
        let draft = answer["draft"].as_str().unwrap();
        assert!(draft.contains("22 November") && draft.contains("the dock is booked"));
        for wrong in [
            "8 November",
            "12 November",
            "15 November",
            "9 November",
            "Violet",
        ] {
            assert!(!draft.contains(wrong));
        }

        // Derive save conditions from tool results, never from model-supplied citations.
        let opened: Vec<_> = self
            .scope
            .tools
            .opened
            .iter()
            .map(|(key, revision)| (key, revision.to_string()))
            .collect();
        let save = |base, status| {
            let mut args = vec!["save", "draft", base];
            for (key, rev) in &opened {
                args.extend(["--if-current", key, rev]);
            }
            self.w.run(&args, draft, status)
        };
        save("1", 0);
        let mut saved = self.w.run(&["read", "draft"], "", 0);
        assert_eq!(saved["text"], draft);
        assert_eq!(saved["revision"], 2);
        let edit = "Owner moved delivery to 30 November.";
        self.w.run(&["save", "decision", "1"], edit, 0);
        assert_eq!(save("2", 3)["error"], "stale");
        saved["stale_inputs"] = json!([{"key":"decision","used":1,"current":2}]);
        assert_eq!(self.w.run(&["read", "draft"], "", 0), saved);
        assert_eq!(self.w.run(&["read", "decision"], "", 0)["text"], edit);
    }
}

#[test]
fn narrow_a_noisy_inbox_using_separate_clues_without_opening_matches() {
    let mut scope = Selection::new();
    for i in 0..620 {
        let sender = if i % 2 == 0 || i == 537 {
            "Ada Rask"
        } else {
            "Mira Koit"
        };
        let project = if i % 2 == 1 { "Caldera" } else { "Ganymede" };
        scope.add(json!({"key":format!("Mail-{i}"),"revision":1,"text":format!("From: {sender}\nExhibit: {project}")}));
    }
    let hits = scope.call(
        "search",
        &json!({"query":"caldera","also":["ADA RASK","Mail"]}),
    );
    assert_eq!(hits, json!({"matches":[{"key":"Mail-537","revision":1}]}));
    for invalid in [json!("string"), json!([null]), json!([" "])] {
        assert!(
            scope
                .call("search", &json!({"query":"Caldera","also":invalid}))
                .get("error")
                .is_some()
        );
    }
    assert!(scope.tools.opened.is_empty());
}

#[test]
fn a_named_decision_survives_a_busy_inbox_and_search_can_continue() {
    let mut scope = Selection::new();
    for i in 0..87 {
        scope.add(json!({"key":format!("Banner-{i:02}"),"revision":1,"text":"Unrelated promotion from Cedar."}));
    }
    for (key, body) in [
        ("Cedar", "Agreed to move the screening."),
        ("Zoning", "# Cedar decision\n\n22:40"),
        ("Bark", "Routine cedarwood delivery"),
        ("Cedar draft", "Awaiting review"),
    ] {
        scope.add(json!({"key":key,"revision":3,"text":body}));
    }
    let mut keys = Vec::new();
    for offset in [0, 40, 80] {
        let hits = scope.call("search", &json!({"query":"cEdAr","offset":offset}));
        let page = hits["matches"].as_array().unwrap();
        assert!(page.len() <= 40);
        assert_eq!(
            hits["next_offset"].as_u64(),
            (offset < 80).then_some(offset + 40)
        );
        assert!(page.iter().all(|h| h.get("text").is_none()));
        keys.extend(page.iter().map(|h| h["key"].as_str().unwrap().to_owned()));
    }
    assert_eq!(&keys[..3], ["Cedar", "Cedar draft", "Zoning"]);
    assert_eq!(keys.last().unwrap(), "Bark");
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 91);
    assert!(scope.tools.opened.is_empty());
}

#[test]
fn scope_covers_search_and_direct_reads() {
    let mut lib = Library::new();
    for args in [json!({}), json!({"query":"  "})] {
        let error = lib.scope.call("search", &args);
        assert!(error["error"].as_str().unwrap().contains("query"));
        assert!(error.get("matches").is_none());
    }
    assert!(lib.scope.tools.opened.is_empty());
    let hits = lib.scope.call("search", &json!({"query":"Larch"}));
    assert_eq!(hits["matches"].as_array().unwrap().len(), 4);
    assert!(!hits.to_string().contains("private"));
    for query in ["Violet", "12 November"] {
        assert_eq!(
            lib.scope.call("search", &json!({"query":query})),
            json!({"matches":[]})
        );
    }
    for keys in [
        json!(["private"]),
        json!(["missing"]),
        json!(["report", "private"]),
    ] {
        assert_eq!(
            lib.scope.call("read", &json!({"keys":keys})),
            json!({"error":"unavailable"})
        );
    }
    assert_eq!(
        lib.scope.call("save", &json!({"key":"decision"})),
        json!({"error":"unavailable"})
    );
    assert!(lib.scope.tools.opened.is_empty());
}

#[test]
fn backlinks_are_hints_within_the_selected_snapshot_not_additional_reads() {
    let w = Workspace::new();
    for (key, text) in [
        ("Order", "Request"),
        ("First", "Allocates [[Order]] and [[Order@1]]."),
        ("Second", "Confirms [[Order@1]]."),
        ("Other", "Refers to [[Order@2]] or [[Order copy]]."),
        ("Excluded", "Private reference [[Order]]."),
    ] {
        w.run(&["save", key, "0"], text, 0);
    }
    let mut scope = Selection::new();
    for key in ["Second", "Other", "Order", "First"] {
        scope.add(w.run(&["read", key], "", 0));
    }
    w.run(&["save", "First", "1"], "Unrelated correction", 0);
    w.run(&["save", "Order", "1"], "Different request", 0);
    let result = scope.call("read", &json!({"keys":["Order"]}));
    assert_eq!(result["notes"][0]["backlinks"], json!(["First", "Second"]));
    assert!(!result.to_string().contains("Excluded"));
    assert!(!result.to_string().contains("Allocates"));
    assert_eq!(scope.tools.opened.keys().collect::<Vec<_>>(), ["Order"]);
    assert_eq!(
        scope.call("read", &json!({"keys":["Excluded"]}))["error"],
        "unavailable"
    );
    let opened = scope.call("read", &json!({"keys":["First"]}));
    assert_eq!(opened["notes"][0]["revision"], 1);
    assert!(opened["notes"][0].get("backlinks").is_none());
}

#[test]
fn scoped_read_does_not_expose_private_input_names() {
    let mut lib = Library::new();
    lib.w.run(
        &["save", "report", "2", "--if-current", "private", "1"],
        "Visible",
        0,
    );
    lib.w.run(&["save", "private", "1"], "Changed", 0);
    lib.scope.add(lib.w.run(&["read", "report"], "", 0));
    let reply = lib.scope.call("read", &json!({"keys":["report"]}));
    assert_eq!(reply["notes"][0]["text"], "Visible");
    assert_eq!(reply["notes"][0]["stale"], true);
    assert!(!reply.to_string().contains("private"));
}

#[test]
fn scripted_investigation() {
    let mut lib = Library::new();
    let hits = lib.scope.call("search", &json!({"query":"Larch"}));
    let hits = hits["matches"].as_array().unwrap();
    let keys: Vec<_> = hits.iter().map(|hit| &hit["key"]).collect();
    let result = lib.scope.call("read", &json!({"keys":keys}));
    let notes = result["notes"].as_array().unwrap();
    assert_eq!(hits.len(), notes.len());
    let mut answer = json!({});
    let mut sources = Vec::new();
    for (hit, note) in hits.iter().zip(notes) {
        let key = note["key"].as_str().unwrap();
        assert_eq!(key, hit["key"]);
        assert_eq!(note["revision"], hit["revision"]);
        let body = note["text"].as_str().unwrap();
        if body.contains("Superseded") {
            continue;
        }
        for (marker, field) in [
            ("confirmed for ", "confirmed"),
            ("requests ", "requested"),
            ("because ", "reason"),
        ] {
            if let Some((_, text)) = body.split_once(marker) {
                answer[field] = json!(text.split(" instead").next().unwrap().trim_end_matches('.'));
                sources.push(format!("{key}@{}", note["revision"]));
            }
        }
    }
    answer["sources"] = json!(sources);
    answer["draft"] = json!(format!(
        "We confirm {} because {}.",
        answer["confirmed"].as_str().unwrap(),
        answer["reason"].as_str().unwrap()
    ));
    lib.verify(answer);
}

#[cfg(target_os = "macos")]
#[test]
fn ask_needs_an_explicit_scope_and_question_before_sign_in() {
    let lib = Library::new();
    for agent in ["codex", "kiro"] {
        lib.w.run(&["ask", agent], "Find the date", 2);
        lib.w.run(&["ask", agent, "report"], "   ", 2);
        lib.w.run(&["ask", agent, "missing"], "Find the date", 4);
    }
    lib.w.run(&["ask", "auto", "report"], "Find the date", 2);
}

#[test]
fn a_turn_keeps_its_original_evidence_during_an_edit() {
    let mut lib = Library::new();
    lib.w.run(&["save", "report", "2"], "New owner text", 0);
    let response = lib.scope.call("read", &json!({"keys":["report"]}));
    assert_eq!(response["notes"][0]["revision"], 2);
    assert_eq!(lib.scope.tools.opened["report"], 2);
    assert_eq!(
        lib.scope.call("search", &json!({"query":"New owner text"})),
        json!({"matches":[]})
    );
    lib.w.run(
        &["save", "draft", "1", "--if-current", "report", "2"],
        "Late answer",
        3,
    );
}

#[cfg(target_os = "macos")]
#[test]
fn missing_client_points_to_the_executable_and_local_diagnostics() {
    let lib = Library::new();
    for (agent, binary) in [("codex", "codex"), ("kiro", "kiro-cli")] {
        let error = lib.w.run(&["ask", agent, "report"], "Find the date", 5);
        assert_eq!(error["error"], "agent");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(binary) && message.contains("PATH"));
        assert!(message.contains("brn2 doctor"));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn missing_sign_in_stops_before_the_turn() {
    use std::{
        io::Write,
        os::unix::fs::PermissionsExt,
        process::{Command, Stdio},
    };
    let lib = Library::new();
    let dir = tempfile::tempdir().unwrap();
    let shim = dir.path().join("codex");
    std::fs::write(
        &shim,
        r#"#!/bin/sh
read -r init
echo '{"id":1,"result":{}}'
read -r done
read -r account
echo '{"id":2,"result":{"account":null}}'
while read -r message; do echo "$message" > "$HOME/unexpected"; done
"#,
    )
    .unwrap();
    std::fs::set_permissions(shim, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .env("HOME", dir.path())
        .env("PATH", dir.path())
        .current_dir(lib.w.dir.path())
        .args(["--data-dir", ".", "ask", "codex", "report"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "What changed?").unwrap();
    let result = child.wait_with_output().unwrap();
    assert_eq!(result.status.code(), Some(5));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("codex login"));
    assert!(!dir.path().join("unexpected").exists());
}

#[cfg(target_os = "macos")]
#[test]
fn cancel_a_stalled_client_and_its_helper_without_another_request() {
    use std::io::{BufRead, BufReader};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    let w = Workspace::new();
    let mut client = sandbox::isolated(w.dir.path(), "/bin/sh").unwrap();
    // An orphan helper would keep the output pipe open after the CLI died.
    client.args(["-c", "/bin/sleep 8 & echo ready; wait"]);
    let cancel = AtomicBool::new(false);
    let mut started = None;
    let err = sandbox::run(&mut client, &cancel, |child| {
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        assert_eq!(lines.next().unwrap()?, "ready");
        started = Some(Instant::now());
        cancel.store(true, Ordering::Release);
        assert!(lines.next().is_none());
        Ok(())
    })
    .unwrap_err();
    assert_eq!(err.to_string(), "Turn cancelled");
    assert!(started.unwrap().elapsed() < Duration::from_secs(2));
}

#[test]
fn find_a_row_in_a_long_pdf_and_read_just_the_matching_page() {
    let mut scope = Selection::new();
    let mut text = String::from("PDF text.");
    for page in 1..=80 {
        text.push_str(&format!("\n\n## Page {page}\n\n"));
        if page == 57 {
            text.push_str("Consignment  Gate  Bay\nZRX-401      73Q   82");
        } else {
            text.push_str(&format!("unrelated-{page} {}", "Paper ".repeat(100)));
        }
    }
    scope.add(json!({"key":"Roster","revision":4,"text":text,"pdf":{"pages":80}}));
    scope.add(json!({"key":"Plain","revision":1,"text":"## Page 57\n\nThis is not a PDF."}));
    let hits = scope.call("search", &json!({"query":"zrx-401"}));
    assert_eq!(
        hits["matches"],
        json!([{"key":"Roster","revision":4,"pages":[57]}])
    );
    assert!(scope.tools.opened.is_empty());
    for args in [
        json!({"keys":["Plain"],"page":1}),
        json!({"keys":["Roster"],"page":0}),
        json!({"keys":["Roster"],"page":81}),
        json!({"keys":["Roster"],"page":"57"}),
        json!({"keys":["Roster","Plain"],"page":57}),
        json!({"keys":["Roster"],"revision":3,"page":57}),
        json!({"keys":["Unselected"],"page":57}),
    ] {
        assert_eq!(scope.call("read", &args)["error"], "unavailable");
    }
    assert!(scope.tools.opened.is_empty());
    let first = scope.call("read", &json!({"keys":["Roster"]}));
    assert!(first["notes"][0]["partial"] == true);
    assert!(first.to_string().len() < 2048);
    let result = scope.call("read", &json!({"keys":["Roster"],"page":57}));
    let page = &result["notes"][0];
    assert_eq!(page["page"], 57);
    assert!(page["text"].as_str().unwrap().contains("73Q   82"));
    assert!(!page["text"].as_str().unwrap().contains("unrelated"));
    assert_eq!(scope.tools.opened["Roster"], 4);
    let coverage = &scope.tools.parts["Roster"];
    assert!(coverage.pdf_text);
    assert_eq!(coverage.total, 80);
    assert_eq!(coverage.read, [1, 57].into());
}

#[test]
fn reading_all_pdf_text_supersedes_page_requests_in_either_order() {
    let mut scope = Selection::new();
    scope.add(json!({"key":"Permit","revision":1,"text":"PDF\n\n## Page 1\n\nOld\n\n## Page 2\n\nCorrection","pdf":{"pages":2}}));
    let first = json!({"keys":["Permit"],"page":1});
    for _ in 0..2 {
        assert_eq!(scope.call("read", &first)["notes"][0]["partial"], true);
    }
    assert_eq!(scope.tools.parts["Permit"].read, [1].into());
    scope.call("read", &json!({"keys":["Permit"],"page":2}));
    assert_eq!(scope.tools.parts["Permit"].read, [1, 2].into());
    scope.call("read", &json!({"keys":["Permit"]}));
    scope.call("read", &first);
    assert!(scope.tools.parts.is_empty());
}

#[test]
fn locate_a_passage_in_a_long_message_without_opening_it_all() {
    let mut scope = Selection::new();
    let boundary = scope::PREVIEW_LIMIT;
    let text = format!(
        "{}CITY-822\n{}Põhja gate 82",
        "x".repeat(boundary - 4),
        "風".repeat(90_000)
    );
    scope.add(json!({"key":"Mail","revision":2,"text":text}));
    scope.add(json!({"key":"Other","revision":1,"text":"Another message"}));
    let first = scope.call("read", &json!({"keys":["Mail"]}));
    let preview = &first["notes"][0];
    assert!(
        preview["partial"] == true && preview["part"] == 1,
        "{} bytes",
        first.to_string().len()
    );
    assert!(preview["text"].as_str().unwrap().len() <= boundary + 260);
    assert!(!first.to_string().contains("Põhja"));
    let hits = scope.call("search", &json!({"query":"PÕHJA"}));
    let last = preview["parts"].as_u64().unwrap();
    assert_eq!(hits["matches"][0]["parts"], json!([last]));
    assert_eq!(
        scope.call("search", &json!({"query":"CITY-822"}))["matches"][0]["parts"],
        json!([1])
    );
    for args in [
        json!({"keys":["Mail","Other"],"part":2}),
        json!({"keys":["Other"],"part":1}),
        json!({"keys":["Mail"],"part":last+1}),
        json!({"keys":["Mail"],"part":0}),
        json!({"keys":["Mail"],"part":1,"page":1}),
        json!({"keys":["Unselected"],"part":1}),
    ] {
        assert_eq!(scope.call("read", &args)["error"], "unavailable");
    }
    let piece = scope.call("read", &json!({"keys":["Mail"],"part":last}));
    assert!(
        piece["notes"][0]["text"]
            .as_str()
            .unwrap()
            .ends_with("Põhja gate 82")
    );
    assert_eq!(scope.tools.opened.len(), 1);
    assert_eq!(scope.tools.opened["Mail"], 2);
}
