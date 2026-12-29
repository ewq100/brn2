#![cfg(target_os = "macos")]
mod common;

use common::Workspace;
use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

const FIRST: &str = "# Delivery\n\nConfirmed for 22 November [[report@1]].";
const NEXT: &str = "# Delivery\n\nMoved to 30 November [[report@2]].";

#[test]
fn pins_are_library_hints_only_and_follow_the_current_note() {
    let w = Workspace::new();
    let key = "Öised sõidud";
    w.run(&["save", key, "0"], "Window seat is easiest.", 0);
    for i in 1..=15 {
        w.run(&["save", &format!("Receipt {i}"), "0"], "Filed.", 0);
    }
    let token = w.run(&["changes"], "", 0)["mark"]
        .as_str()
        .unwrap()
        .to_owned();
    w.run(&["changes", "mark", &token], "", 0);
    w.run(&["pin", "missing"], "", 4);
    for _ in 0..2 {
        assert_eq!(w.run(&["pin", key], "", 0)["pins"], json!([key]));
    }
    let ask = |args: &[&str]| simulate(&w, args, &["Receipt 15"], "Filed.", 0, None);
    let (turn, prompt, evidence) = ask(&["chat", "codex"]);
    assert!(prompt.contains(key), "{prompt}");
    assert!(!prompt.contains("Window seat") && !evidence.contains(key));
    assert_eq!(turn["opened"], json!([{"key":"Receipt 15","revision":1}]));
    let (_, restricted, _) = ask(&["chat", "codex", "only", "Receipt 15"]);
    assert!(!restricted.contains(key));
    w.run(&["save", key, "1"], "Aisle seat now.", 0);
    let (turn, _, body) = simulate(
        &w,
        &["chat", "codex"],
        &[key],
        "Aisle [[Öised sõidud@2]].",
        0,
        None,
    );
    assert!(body.contains("Aisle") && !body.contains("Window seat"));
    assert_eq!(turn["opened"][0]["revision"], 2);
    assert_eq!(w.run(&["pin"], "", 0)["pins"], json!([key]));
    w.run(&["unpin", key], "", 0);
    assert_eq!(w.run(&["pin"], "", 0)["pins"], json!([]));
    assert_eq!(w.run(&["read", key], "", 0)["revision"], 2);
}

#[test]
fn selected_answers_and_chat_flag_unopened_or_invented_citations_once() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "Expected on Monday.", 0);
    w.run(&["save", "plan", "0"], "Possible on Tuesday.", 0);
    let (unread, _, _) = simulate(
        &w,
        &["chat", "codex", "only", "report"],
        &[],
        "Monday [[report@1]].",
        0,
        None,
    );
    assert_eq!(
        unread["warnings"],
        json!(["Unverified citations. No sources were opened."])
    );
    let answer = "Monday [[report@1]], Tuesday [[plan@1]], Wednesday [[report@2]].";
    for args in [
        &["ask", "codex", "report", "plan"][..],
        &["chat", "codex", "only", "report", "plan"],
    ] {
        let (reply, _, _) = simulate(&w, args, &["report"], answer, 0, None);
        assert_eq!(reply["answer"], answer);
        assert_eq!(reply["opened"], json!([{"key":"report","revision":1}]));
        assert_eq!(
            reply["warnings"],
            json!(["Some citations do not match opened revisions. Check Sources."])
        );
    }
}

#[test]
fn client_composed_a_name_but_the_read_citation_and_kept_article_use_the_saved_key() {
    let w = Workspace::new();
    let key = "Po\u{303}hja cafe\u{301}";
    w.run(&["save", key, "0"], "Locker Z-518.", 0);
    w.run(&["save", "Pohja cafe", "0"], "Wrong locker.", 0);
    let (turn, _, evidence) = simulate(
        &w,
        &["chat", "codex"],
        &["Põhja café"],
        "Põhja café uses Z-518 [[Põhja café@1]].",
        0,
        None,
    );
    assert!(evidence.contains("Z-518") && !evidence.contains("Wrong locker"));
    assert_eq!(turn["through"], 2);
    assert_eq!(
        turn["answer"],
        format!("Põhja café uses Z-518 [[{key}@1]].")
    );
    assert_eq!(turn["opened"], json!([{"key":key,"revision":1}]));
    w.run(&["keep", "1", "1", "Locker"], "", 0);
    assert_eq!(
        w.run(&["sources", "Locker"], "", 0)["inputs"][0]["key"],
        key
    );
}

fn write_article(w: &Workspace, answer: &str, status: i32) -> Value {
    run(w, answer, status, None)
}

// Drive the real CLI and simulate only the external App Server process.
fn run(w: &Workspace, answer: &str, status: i32, late_edit: Option<(&str, &str)>) -> Value {
    from_sources(w, &["report"], answer, status, late_edit)
}

fn from_sources(
    w: &Workspace,
    keys: &[&str],
    answer: &str,
    status: i32,
    late_edit: Option<(&str, &str)>,
) -> Value {
    let mut args = vec!["article", "codex", "delivery"];
    args.extend(keys);
    simulate(w, &args, keys, answer, status, late_edit).0
}

fn simulate(
    w: &Workspace,
    args: &[&str],
    keys: &[&str],
    answer: &str,
    status: i32,
    late_edit: Option<(&str, &str)>,
) -> (Value, String, String) {
    exchange(
        w,
        args,
        keys,
        answer,
        status,
        late_edit,
        ("Summarize the confirmed date.", None),
    )
}

fn exchange(
    w: &Workspace,
    args: &[&str],
    keys: &[&str],
    answer: &str,
    status: i32,
    late_edit: Option<(&str, &str)>,
    (question, memory): (&str, Option<Value>),
) -> (Value, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let read = json!({"id":10,"method":"item/tool/call","params":{"tool":"read","arguments":{"keys":keys}}});
    if !keys.is_empty() {
        std::fs::write(dir.path().join("read"), format!("{read}\n")).unwrap();
    }
    if let Some(arguments) = memory {
        let call = json!({"id":11,"method":"item/tool/call","params":{"tool":"remember","arguments":arguments}});
        std::fs::write(dir.path().join("proposal"), format!("{call}\n")).unwrap();
    } else if answer == "Track the print run." {
        let proposal = json!({"id":11,"method":"item/tool/call","params":{
            "tool":"propose_task","arguments":{"step":"Send the programme","waiting_for":"Lina",
                "by":"2026-12-28","document":"Programme"}
        }});
        std::fs::write(dir.path().join("proposal"), format!("{proposal}\n")).unwrap();
    } else if answer == "Review the new time." {
        let proposal = json!({"id":11,"method":"item/tool/call","params":{
            "tool":"propose_edit","arguments":{"key":"Programme","before":"21:00",
                "after":"20:30","reason":"Allow time to walk to the ferry."}
        }});
        std::fs::write(dir.path().join("proposal"), format!("{proposal}\n")).unwrap();
    }
    let shim = dir.path().join("codex");
    std::fs::write(&shim, include_str!("common/codex.sh")).unwrap();
    std::fs::set_permissions(shim, std::fs::Permissions::from_mode(0o700)).unwrap();
    let msg =
        json!({"method":"item/completed","params":{"item":{"phase":"final_answer","text":answer}}});
    let reroute = if answer == "REROUTE" {
        "{\"method\":\"model/rerouted\",\"params\":{\"toModel\":\"other\"}}\n"
    } else {
        ""
    };
    std::fs::write(dir.path().join("answer"), format!("{reroute}{msg}\n")).unwrap();
    let pause = dir.path().join("pause");
    if late_edit.is_some() {
        std::fs::write(&pause, "").unwrap();
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .env("HOME", dir.path())
        .env("PATH", dir.path())
        .current_dir(w.dir.path())
        .args(["--data-dir", "."])
        .args(args)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{question}").unwrap();
    if let Some((key, base)) = late_edit {
        let start = std::time::Instant::now();
        while !dir.path().join("turn").exists() {
            assert!(
                start.elapsed().as_secs() < 5,
                "Agent never opened the source"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        w.run(&["save", key, base], "Newer owner writing", 0);
        std::fs::remove_file(pause).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    if answer == "UNCHANGED" {
        let turn = std::fs::read_to_string(dir.path().join("turn")).unwrap();
        assert!(turn.contains("updated citations even if the facts are unchanged"));
    }
    if answer == NEXT && status == 0 {
        let turn = std::fs::read_to_string(dir.path().join("turn")).unwrap();
        assert!(turn.contains("Confirmed for 22 November"));
        assert!(!turn.contains("unselected text"));
    }
    let result: Value = serde_json::from_slice(if status == 0 {
        &output.stdout
    } else {
        &output.stderr
    })
    .unwrap();
    let turn = std::fs::read_to_string(dir.path().join("turn")).unwrap_or_default();
    if status == 0 {
        let thread: Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("thread")).unwrap()).unwrap();
        let request: Value = serde_json::from_str(&turn).unwrap();
        assert_eq!(thread["params"]["model"], result["model"]);
        assert_eq!(
            thread["params"]["config"]["model_reasoning_effort"],
            result["effort"]
        );
        assert_eq!(request["params"]["effort"], result["effort"]);
        if args[0] == "chat" && args.len() == 2 {
            let size = thread["params"]["dynamicTools"].to_string().len()
                + thread["params"]["baseInstructions"].as_str().unwrap().len()
                + thread["params"]["developerInstructions"]
                    .as_str()
                    .unwrap()
                    .len()
                + request["params"]["input"][0]["text"]
                    .as_str()
                    .unwrap()
                    .len()
                - question.len();
            eprintln!("Fresh chat, BRN instructions + tools + automatic context: {size} bytes");
            assert!(size <= 16_384, "Fresh context grew to {size} bytes");
        }
        if matches!(args[0], "chat" | "article") {
            let meta = result.get("generation").unwrap_or(&result["provenance"]);
            let mut schemas = thread["params"]["dynamicTools"].clone();
            for tool in schemas.as_array_mut().unwrap() {
                tool.as_object_mut().unwrap().remove("type");
            }
            assert_eq!(
                meta["brn_input_bytes"],
                request["params"]["input"][0]["text"]
                    .as_str()
                    .unwrap()
                    .len()
                    + schemas.to_string().len()
                    + thread["params"]["baseInstructions"].as_str().unwrap().len()
                    + thread["params"]["developerInstructions"]
                        .as_str()
                        .unwrap()
                        .len()
            );
        }
        if let Some(details) = result.get("provenance") {
            assert_eq!(
                thread["params"]["developerInstructions"],
                details["instructions"]["client"]["developer"]
            );
            assert!(
                request["params"]["input"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains(details["skill"]["text"].as_str().unwrap())
            );
        }
    }
    (
        result,
        turn,
        std::fs::read_to_string(dir.path().join("evidence")).unwrap_or_default(),
    )
}

#[test]
fn fresh_chat_keeps_documents_history_and_oversize_titles_out_of_the_prompt() {
    let w = Workspace::new();
    w.run(&["save", "Guide", "0"], "NO-PRELOAD", 0);
    simulate(&w, &["chat", "codex"], &["Guide"], "OLD-ANSWER", 0, None);
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    for i in 0..15 {
        let name = format!("Very long {i} {}", "🏝\"".repeat(500));
        db.execute(
            "INSERT INTO revisions VALUES (?1,1,?2)",
            (&name, "NO-PRELOAD".repeat(10000)),
        )
        .unwrap();
        if i < 12 {
            db.execute("INSERT INTO pinned_notes VALUES (?1)", [&name])
                .unwrap();
        }
    }
    let (_, prompt, _) = simulate(&w, &["chat", "codex"], &["Guide"], "Seen.", 0, None);
    assert!(!prompt.contains("NO-PRELOAD") && !prompt.contains("OLD-ANSWER"));
    assert!(prompt.contains("Partial"));
}

#[test]
fn forgetting_removes_automatic_context_and_dependent_reads_but_keeps_local_history() {
    let w = Workspace::new();
    w.run(&["save", "Studio", "0"], "Open weekdays.", 0);
    let topic = "Violet binders";
    let key = "Memory · Violet binders";
    let words = "I keep rehearsal scores in violet binders.";
    let remember = |text| Some(json!({"topic":topic,"words":text}));
    let chat = ["chat", "codex"];
    let first = exchange(
        &w,
        &chat,
        &["Studio"],
        "OK.",
        0,
        None,
        (words, remember(words)),
    )
    .0;
    assert_eq!(first["memory"]["key"], key);
    let answer = format!("Use violet binders [[{key}@1]].");
    simulate(&w, &chat, &[key], &answer, 0, None);
    w.run(&["keep", "2", "1", "Rehearsal supplies"], "", 0);
    w.run(
        &[
            "save",
            "Packing",
            "0",
            "--if-current",
            "Rehearsal supplies",
            "1",
        ],
        "Pack the violet binders.",
        0,
    );
    w.run(&["pin", "Packing"], "", 0);
    simulate(&w, &chat, &["Packing"], "Pack violet binders.", 0, None);
    simulate(
        &w,
        &["chat", "codex", "resume", "1"],
        &["Studio"],
        "Doors open at nine.",
        0,
        None,
    );
    w.run(&["memory", "forget", key, "1"], "", 0);
    let restricted = w.run(&["chat", "codex", "only", "Packing"], "What to pack?", 4);
    assert_eq!(restricted["error"], "withdrawn");
    w.run(&["backup", "after-forget"], "", 0);
    let restored = Workspace::new();
    restored.run(
        &[
            "recover",
            w.dir.path().join("after-forget").to_str().unwrap(),
        ],
        "",
        0,
    );
    for args in [
        &chat[..],
        &["chat", "codex", "resume", "1"],
        &["chat", "codex", "resume", "2"],
        &["chat", "codex", "resume", "3"],
    ] {
        let (_, prompt, _) = simulate(&restored, args, &["Studio"], "OK.", 0, None);
        assert!(
            !prompt.to_lowercase().contains("violet"),
            "{args:?} revived a withdrawal"
        );
        assert!(!prompt.contains("Packing") && !prompt.contains("Rehearsal supplies"));
        if args.last() == Some(&"1") {
            assert!(prompt.contains("Doors open at nine."));
        }
    }
    let (turn, _, body) = simulate(&w, &chat, &["Packing"], "Unknown.", 0, None);
    assert!(!body.contains("violet"));
    assert_eq!(turn["opened"], json!([]));
    assert_eq!(w.run(&["chats", "1"], "", 0)["turns"][0]["question"], words);
    assert_eq!(w.run(&["read", key, "1"], "", 0)["text"], words);
    assert_eq!(
        w.run(&["read", "Packing"], "", 0)["text"],
        "Pack the violet binders."
    );
    let new = "I prefer the blue folders now.";
    let updated = exchange(&w, &chat, &["Studio"], "OK.", 0, None, (new, remember(new))).0;
    assert_eq!(updated["memory"], json!({"key":key,"revision":3}));
    let (_, prompt, body) = simulate(
        &w,
        &["chat", "codex", "resume", "2"],
        &[key],
        "OK.",
        0,
        None,
    );
    assert!(!prompt.contains("Use violet") && !prompt.contains("Packing"));
    assert!(body.contains(new));
}

#[test]
fn a_saved_chat_forms_and_corrects_one_verbatim_memory_across_restarts() {
    let w = Workspace::new();
    w.run(&["save", "Map", "0"], "Station", 0);
    let name = "Memory · Sleeper trains";
    let args = ["chat", "codex"];
    let words = "On sleeper trains I prefer the lower bunk.";
    let candidate = |words| Some(json!({"topic":"Sleeper trains", "words":words}));
    let (first, _, _) = exchange(
        &w,
        &args,
        &["Map"],
        "OK.",
        0,
        None,
        (
            &format!("{words} Which train should I take?"),
            candidate(words),
        ),
    );
    assert_eq!(first["memory"], json!({"key":name,"revision":1}));
    assert_eq!(w.run(&["read", name], "", 0)["text"], words);
    for i in 0..12 {
        w.run(&["save", &format!("other-{i}"), "0"], "unrelated", 0);
    }
    let updated = "I now use the upper bunk on sleeper trains.";
    let (second, prompt, _) = exchange(
        &w,
        &args,
        &[name],
        "Got it.",
        0,
        None,
        (updated, candidate(updated)),
    );
    assert!(prompt.contains(name) && !prompt.contains(words));
    assert_eq!(second["memory"], json!({"key":name,"revision":2}));
    assert_eq!(w.run(&["read", name, "1"], "", 0)["text"], words);
    assert_eq!(w.run(&["read", name], "", 0)["text"], updated);
    assert_eq!(
        w.run(&["chats", "2"], "", 0)["turns"][0]["memory"],
        second["memory"]
    );
    let listing = w.run(&["memory"], "", 0);
    assert_eq!(listing["items"][0]["conversation"], 2);
    assert_eq!(listing["items"][0]["turn"], 1);
    w.run(&["memory", "forget", name, "1"], "", 3);
    w.run(&["pin", name], "", 0);
    w.run(&["memory", "forget", name, "2"], "", 0);
    assert_eq!(w.run(&["memory"], "", 0)["items"], json!([]));
    assert_eq!(w.run(&["pin"], "", 0)["pins"], json!([]));
    assert_eq!(
        w.run(&["search", "upper bunk"], "", 0)["matches"],
        json!([])
    );
    assert!(
        !w.run(&["read", name], "", 0)["text"]
            .as_str()
            .unwrap()
            .contains("upper")
    );
    // A withdrawn topic can be used again, but the original chat alone
    // can never reactivate it.
    let (_, _, fetched) = simulate(&w, &args, &[name], "No preference.", 0, None);
    assert!(!fetched.contains("lower bunk") && !fetched.contains("upper bunk"));
    let new = "I now choose a sleeper cabin with a desk.";
    let (fresh, _, _) = exchange(&w, &args, &[name], "Noted.", 0, None, (new, candidate(new)));
    assert_eq!(fresh["memory"], json!({"key":name,"revision":4}));
    assert_eq!(w.run(&["memory"], "", 0)["items"][0]["words"], new);
}

#[test]
fn overrides_are_local_to_a_turn_and_only_confirmed_settings_can_write() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(&["agent", "codex", "--effort", "persistent"], "", 0);
    let args = [
        "article",
        "codex",
        "--model",
        "test-model",
        "--effort",
        "low",
        "delivery",
        "report",
    ];
    let (result, _, _) = simulate(&w, &args, &["report"], FIRST, 0, None);
    assert_eq!(result["provenance"]["model"], "test-model");
    assert_eq!(result["provenance"]["effort"], "low");
    assert_eq!(w.run(&["agent", "codex"], "", 0)["effort"], "persistent");
    w.run(
        &["agent", "codex", "--model", "test-model", "--effort", "low"],
        "",
        0,
    );
    assert_eq!(write_article(&w, "UNCHANGED", 0)["model"], "test-model");
    for level in ["high", "persistent"] {
        let mut bad = args;
        bad[5] = level;
        let (error, turn, evidence) = simulate(&w, &bad, &["report"], NEXT, 5, None);
        assert!(turn.is_empty() && evidence.is_empty());
        assert!(error["message"].as_str().unwrap().contains("effort"));
    }
    let error = write_article(&w, "REROUTE", 5);
    assert!(
        error["message"]
            .as_str()
            .unwrap()
            .contains("switched models")
    );
    assert_eq!(w.run(&["read", "delivery"], "", 0)["revision"], 1);
}

#[test]
fn writing_details_follow_the_saved_revision_through_undo_and_recovery() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    let first = write_article(&w, FIRST, 0);
    let read = |rev| w.run(&["sources", "delivery", rev], "", 0);
    let details = read("1")["provenance"].clone();
    assert_eq!(first["provenance"], details);
    assert_eq!(details["app_version"], env!("CARGO_PKG_VERSION"));
    let build = w.run(&["doctor"], "", 0)["build_revision"].clone();
    assert!(build.is_string());
    assert_eq!(details["build_revision"], build);
    assert_eq!(details["agent"], "codex");
    assert_eq!(details["route"], "chatgpt");
    assert_eq!(details["model"], "gpt-6.3-astra");
    assert_eq!(details["effort"], "low");
    assert_eq!(details["written_revision"], 1);
    assert_eq!(
        details["skill"]["text"],
        include_str!("../src/knowledge/article.md")
    );
    assert_eq!(details["skill"]["version"].as_str().unwrap().len(), 64);
    assert_eq!(details["instructions_version"].as_str().unwrap().len(), 64);
    assert!(
        details["instructions"]["client"]["base"]
            .as_str()
            .unwrap()
            .contains("evidence")
    );
    assert!(!details.to_string().contains("22 November"));
    assert!(!details.to_string().contains("Summarize the confirmed date"));
    let review = write_article(&w, "UNCHANGED", 0);
    assert!(review.get("provenance").is_none());
    assert_eq!(
        review["generation"]["skill"]["version"],
        details["skill"]["version"]
    );
    assert_eq!(read("1")["provenance"], details);
    w.run(&["save", "report", "1"], "30 November", 0);
    write_article(&w, NEXT, 0);
    assert_eq!(read("2")["provenance"]["written_revision"], 2);
    assert_eq!(
        read("2")["provenance"]["instructions_version"],
        details["instructions_version"]
    );
    w.run(&["save", "delivery", "2"], "Owner text", 0);
    assert!(read("3").get("provenance").is_none());
    w.run(&["restore", "delivery", "1", "3"], "", 0);
    assert_eq!(read("4")["provenance"], details);
    w.run(&["backup", "copy"], "", 0);
    let recovered = Workspace::new();
    recovered.run(
        &["recover", w.dir.path().join("copy").to_str().unwrap()],
        "",
        0,
    );
    assert_eq!(
        recovered.run(&["sources", "delivery"], "", 0)["provenance"],
        details
    );
}

#[test]
fn writing_details_and_article_commit_together_even_if_sqlite_refuses_the_record() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    let first = write_article(&w, FIRST, 0);
    w.run(&["save", "report", "1"], "30 November", 0);
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER stop_record BEFORE INSERT ON article_provenance
        BEGIN SELECT RAISE(ABORT, 'no room for writing details'); END;",
    )
    .unwrap();
    assert_eq!(write_article(&w, NEXT, 1)["error"], "storage");
    w.run(&["read", "delivery", "2"], "", 4);
    let old = w.run(&["sources", "delivery"], "", 0);
    assert_eq!(old["provenance"], first["provenance"]);
    assert_eq!(old["inputs"][0]["used"], 1);
    db.execute_batch("DROP TRIGGER stop_record").unwrap();
    assert_eq!(write_article(&w, NEXT, 0)["revision"], 2);
    assert_eq!(
        w.run(&["sources", "delivery"], "", 0)["inputs"][0]["used"],
        2
    );
}

#[test]
fn keeping_an_answer_is_local_and_tracks_only_cited_opens() {
    let w = Workspace::new();
    w.run(&["save", "Port", "0"], "Last ferry at 22:40.", 0);
    w.run(&["save", "Other", "0"], "Unrelated record.", 0);
    let (turn, _, _) = simulate(
        &w,
        &["chat", "codex"],
        &["Port", "Other"],
        "The last ferry leaves at 22:40 [[Port@1]].",
        0,
        None,
    );
    assert_eq!(turn["conversation"], 1);
    for (chat, index, message) in [
        ("12", "1", "Conversation does not exist."),
        ("1", "2", "Answer does not exist."),
    ] {
        assert_eq!(
            w.run(&["keep", chat, index, "Ferry"], "", 4)["message"],
            message
        );
    }
    let kept = w.run(&["keep", "1", "1", "Ferry"], "", 0);
    assert_eq!(kept["revision"], 1);
    let note = w.run(&["read", "Ferry"], "", 0);
    assert_eq!(
        note["text"],
        "# Ferry\n\nThe last ferry leaves at 22:40 [[Port@1]]."
    );
    let sources = w.run(&["sources", "Ferry"], "", 0);
    assert_eq!(
        sources["inputs"],
        json!([{"key":"Port","used":1,"current":1}])
    );
    let origin = &sources["provenance"];
    assert_eq!(origin["origin"], "conversation");
    assert_eq!(origin["model"], turn["model"]);
    assert_eq!(origin["agent"], "codex");
    assert_eq!(origin["answer_app_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        origin["answer_build_revision"],
        turn["generation"]["build_revision"]
    );
    assert_eq!(
        origin["build_revision"],
        w.run(&["doctor"], "", 0)["build_revision"]
    );
    assert_eq!(origin["instructions_version"].as_str().unwrap().len(), 64);
    assert_eq!(origin["edited_by_owner"], false);
    assert!(!origin.to_string().contains("Other"));
    w.run(&["keep", "1", "1", "Ferry"], "", 3);
    w.run(&["save", "Other", "1"], "Changed", 0);
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
    w.run(&["save", "Port", "1"], "Gate closed", 0);
    assert_eq!(w.run(&["attention"], "", 0)["attention"][0]["key"], "Ferry");
    let blocked = w.run(&["keep", "1", "1", "Another"], "", 3);
    assert!(blocked["message"].as_str().unwrap().contains("Port"));
    w.run(&["read", "Another"], "", 4);
    assert_eq!(
        w.run(&["chats", "1"], "", 0)["turns"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_clean_review_cannot_hide_a_citation_changed_by_a_passage_edit() {
    let w = Workspace::new();
    let source = "Schedule 21:00";
    w.run(&["save", source, "0"], "Friday at North Pier.", 0);
    w.run(
        &["save", "Schedule 20:30", "0"],
        "Unrelated private event.",
        0,
    );
    simulate(
        &w,
        &["article", "codex", "Programme", source],
        &[source],
        "# Screening\nFriday at North Pier. [[Schedule 21:00@1]]",
        0,
        None,
    );
    let (review, _, _) = simulate(
        &w,
        &["chat", "codex", "only", "Programme"],
        &["Programme"],
        "Review the new time.",
        0,
        None,
    );
    let id = review["conversation"].as_i64().unwrap().to_string();
    w.run(&["apply", &id, "1"], "", 0);
    let check = ["fact-check", "codex", "Programme"];
    let (result, _, read) = simulate(&w, &check, &[source], "OK", 0, None);
    assert_eq!(result["checked"]["status"], "findings", "{result}");
    let report = result["answer"].as_str().unwrap();
    assert!(
        report.contains("Schedule 20:30@1") && report.contains("Schedule 21:00@1"),
        "{report}"
    );
    assert!(!read.contains("Unrelated private event"));
    let saved = w.run(&["sources", "Programme"], "", 0);
    assert_eq!(saved["inputs"][0]["key"], source);
    assert_eq!(saved["citation_issues"].as_array().unwrap().len(), 2);
    let original = simulate(
        &w,
        &["fact-check", "codex", "Programme", "1"],
        &[source],
        "OK",
        0,
        None,
    )
    .0;
    assert_eq!(original["checked"]["status"], "no_issues");
}

#[test]
fn check_the_original_article_and_evidence_without_editing_anything() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "Original record 22 November", 0);
    w.run(&["save", "private", "0"], "Never shown", 0);
    write_article(&w, FIRST, 0);
    w.run(
        &["save", "report", "1"],
        "Replacement record 30 November",
        0,
    );
    write_article(&w, NEXT, 0);
    let before = w.run(&["resume"], "", 0);
    let saved = w.run(&["sources", "delivery", "1"], "", 0);
    let args = ["fact-check", "codex", "delivery", "1"];
    let (result, turn, evidence) = simulate(&w, &args, &["report"], "OK", 0, None);
    assert!(turn.contains("Confirmed for 22 November") && turn.contains("Recompute"));
    assert!(!turn.contains("30 November") && !turn.contains("private"));
    assert!(evidence.contains("Original record"));
    assert!(!evidence.contains("Replacement") && !evidence.contains("Never shown"));
    assert_eq!(
        result["checked"],
        json!({"key":"delivery","revision":1,"status":"no_issues","current":false})
    );
    assert!(result["answer"].as_str().unwrap().contains("Historical"));
    assert_eq!(result["opened"], json!([{"key":"report","revision":1}]));
    assert!(result["warnings"].to_string().contains("report@2"));
    assert!(result["warnings"].to_string().contains("delivery@2"));
    assert!(result.get("changed").is_none());
    let (incomplete, _, evidence) = simulate(&w, &args, &["private"], "OK", 0, None);
    assert!(evidence.contains("unavailable"));
    assert_eq!(incomplete["checked"]["status"], "incomplete");
    assert_ne!(incomplete["answer"], "OK");
    assert!(incomplete["warnings"].to_string().contains("report@1"));
    let (issue, _, _) = simulate(
        &w,
        &args[..3],
        &["report"],
        "Check 30 November [[report@2]].",
        0,
        None,
    );
    assert_eq!(issue["checked"]["status"], "findings");
    assert_eq!(issue["checked"]["revision"], 2);
    assert_eq!(issue["checked"]["current"], true);
    assert_eq!(w.run(&["resume"], "", 0), before);
    assert_eq!(w.run(&["sources", "delivery", "1"], "", 0), saved);
    w.run(&["fact-check", "codex", "report"], "", 2);
    w.run(&["fact-check", "codex", "delivery", "3"], "", 4);
}

#[test]
fn trace_checks_the_saved_originals_behind_summaries_only_when_requested() {
    let w = Workspace::new();
    w.run(
        &["save", "ledger", "0"],
        "Booked room Birch. See [[private]].",
        0,
    );
    w.run(&["save", "private", "0"], "Never for review", 0);
    for key in ["report", "minutes"] {
        w.run(
            &["save", key, "0", "--if-current", "ledger", "1"],
            "Booked room Aspen",
            0,
        );
    }
    from_sources(
        &w,
        &["report", "minutes"],
        "# Trip\n\nBooked room Aspen [[report@1]] [[minutes@1]].",
        0,
        None,
    );
    w.run(&["save", "ledger", "1"], "New room Maple", 0);
    let args = ["fact-check", "codex", "delivery", "1", "--trace"];
    let direct = ["report", "minutes"];
    let (result, turn, evidence) = simulate(&w, &args[..4], &direct, "OK", 0, None);
    assert_eq!(result["checked"]["status"], "no_issues");
    assert!(!turn.contains("ledger") && !evidence.contains("Birch"));
    let (incomplete, _, _) = simulate(&w, &args, &direct, "OK", 0, None);
    assert_eq!(incomplete["checked"]["status"], "incomplete");
    assert!(incomplete["warnings"].to_string().contains("ledger@1"));
    let (result, turn, evidence) = simulate(
        &w,
        &args,
        &["ledger", "report", "minutes"],
        "The original says Birch [[ledger@1]].",
        0,
        None,
    );
    assert!(turn.contains("summaries"));
    assert_eq!(result["checked"]["status"], "findings");
    assert_eq!(result["checked"]["current"], false);
    assert_eq!(result["checked"]["traced"], 3);
    assert!(evidence.contains("Booked room Birch") && !evidence.contains("Maple"));
    assert!(!turn.contains("private") && !evidence.contains("Never for review"));
    assert_eq!(w.run(&["read", "delivery"], "", 0)["revision"], 1);
}

fn report_pdf(w: &Workspace, text: &str) {
    let root = w.dir.path();
    let tools = root.join("no-tools");
    std::fs::create_dir(&tools).unwrap();
    let extractor = tools.join("pdftotext");
    std::fs::write(
        &extractor,
        "#!/bin/sh\n/bin/cat > /dev/null\n/bin/cat pages\n",
    )
    .unwrap();
    std::fs::set_permissions(extractor, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(root.join("report.pdf"), b"%PDF-1.6\n").unwrap();
    std::fs::write(root.join("pages"), text).unwrap();
    w.run(&["import", "report", "report.pdf"], "", 0);
}

#[test]
fn checking_a_pdf_needs_the_scan_even_if_the_writer_only_used_plain_text() {
    let w = Workspace::new();
    report_pdf(&w, "Confirmed for 22 November.\x0c\x0c");
    write_article(&w, FIRST, 0);
    let (review, _, _) = simulate(
        &w,
        &["fact-check", "codex", "delivery"],
        &["report"],
        "OK",
        0,
        None,
    );
    assert_eq!(review["checked"]["status"], "incomplete", "{review}");
    assert!(review["warnings"].to_string().contains("report@1 page 2"));
    let source = w.run(&["sources", "delivery"], "", 0);
    assert!(source["inputs"][0]["pages"].is_null());
}

#[test]
fn checking_only_the_first_page_of_pdf_text_cannot_clear_the_whole_article() {
    let w = Workspace::new();
    let text = format!(
        "Confirmed for 22 November.\n{}\x0cCorrection withdrawn.\x0c",
        "Log entry. ".repeat(1700)
    );
    report_pdf(&w, &text);
    let result = write_article(&w, FIRST, 0);
    let (review, _, evidence) = simulate(
        &w,
        &["fact-check", "codex", "delivery"],
        &["report"],
        "OK",
        0,
        None,
    );
    assert!(evidence.contains("Confirmed for") && !evidence.contains("Correction withdrawn"));
    assert_eq!(review["checked"]["status"], "incomplete", "{review}");
    assert!(
        review["warnings"]
            .to_string()
            .contains("1 of 2 PDF text pages")
    );
    assert_eq!(
        result["parts"],
        json!([{"key":"report","revision":1,"total":2,"unit":"page","read":[1]}])
    );
    assert_eq!(
        w.run(&["sources", "delivery"], "", 0)["provenance"]["parts"],
        result["parts"]
    );
    assert!(review["pages"].is_null());
}

#[test]
fn checking_one_part_of_a_large_note_is_not_a_complete_review() {
    let w = Workspace::new();
    let long = format!(
        "Confirmed for 22 November.\n{}\nCorrection withdrawn.",
        "Log entry. ".repeat(2000)
    );
    w.run(&["save", "report", "0"], &long, 0);
    let result = write_article(&w, FIRST, 0);
    assert_eq!(
        result["parts"],
        json!([{"key":"report","revision":1,"total":2,"read":[1]}])
    );
    let saved = w.run(&["sources", "delivery"], "", 0);
    assert_eq!(saved["provenance"]["parts"], result["parts"]);
    let (review, _, evidence) = simulate(
        &w,
        &["fact-check", "codex", "delivery"],
        &["report"],
        "OK",
        0,
        None,
    );
    assert!(!evidence.contains("Correction withdrawn"));
    assert_eq!(review["checked"]["status"], "incomplete");
    assert!(review["warnings"].to_string().contains("1 of 2 parts"));
    assert!(!review["answer"].to_string().contains("No discrepancies"));
}

#[test]
fn checking_an_article_reports_when_a_correction_arrives_mid_check() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "Original record 22 November", 0);
    write_article(&w, FIRST, 0);
    let args = ["fact-check", "codex", "delivery"];
    let (fresh, _, _) = simulate(&w, &args, &["report"], "OK", 0, None);
    assert_eq!(fresh["checked"]["current"], true);
    let (late, _, _) = simulate(&w, &args, &["report"], "OK", 0, Some(("report", "1")));
    assert_eq!(late["checked"]["current"], false);
    assert_eq!(late["checked"]["status"], "no_issues");
    assert!(late["answer"].as_str().unwrap().contains("Historical"));
    assert!(late["warnings"].to_string().contains("report@2"));
}

#[test]
fn a_late_source_or_target_edit_wins() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    run(&w, FIRST, 3, Some(("report", "1")));
    w.run(&["read", "delivery"], "", 4);
    run(
        &w,
        "# Delivery\n\nSee [[report@2]].",
        3,
        Some(("delivery", "0")),
    );
    assert_eq!(
        w.run(&["read", "delivery"], "", 0)["text"],
        "Newer owner writing"
    );
}

#[test]
fn create_refresh_and_protect_owner_edits() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(&["save", "private", "0"], "unselected text", 0);
    assert_eq!(write_article(&w, FIRST, 0)["revision"], 1);
    assert_eq!(w.run(&["read", "delivery"], "", 0)["text"], FIRST);
    assert_eq!(write_article(&w, FIRST, 0)["changed"], false);
    assert_eq!(write_article(&w, "UNCHANGED", 0)["changed"], false);
    w.run(
        &["article", "codex", "delivery", "private"],
        "Drop source.",
        2,
    );
    w.run(&["save", "report", "1"], "30 November", 0);
    assert_eq!(
        w.run(&["attention"], "", 0)["attention"][0]["key"],
        "delivery"
    );
    assert_eq!(write_article(&w, NEXT, 0)["revision"], 2);
    assert_eq!(
        w.run(&["sources", "delivery"], "", 0)["inputs"],
        json!([{"key":"report","used":2,"current":2}])
    );
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
    w.run(&["restore", "delivery", "1", "2"], "", 0);
    assert_eq!(write_article(&w, NEXT, 0)["revision"], 4);
    w.run(
        &["save", "delivery", "4", "--if-current", "report", "2"],
        "Owner text",
        0,
    );
    w.run(&["article", "codex", "delivery", "report"], "Update.", 3);
    assert_eq!(w.run(&["read", "delivery"], "", 0)["text"], "Owner text");
}

#[test]
fn reject_invalid_articles_without_writing() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(&["article", "codex", "delivery", "report"], "  ", 2);
    w.run(&["article", "codex", "report", "report"], "Summarize.", 2);
    w.run(
        &["article", "codex", "delivery", "missing"],
        "Summarize.",
        4,
    );
    for answer in [
        "# No citation\n\nNo sources here.",
        "# Only a title [[report@1]]",
        "# Outdated\n\nSee [[report@2]]",
        "# Invented\n\nSee [[report@1]] [[private@1]]",
        "Sorry, I cannot help.",
    ] {
        write_article(&w, answer, 5);
    }
    w.run(&["read", "delivery"], "", 4);
}

#[test]
fn no_article_from_an_outdated_source_even_if_only_its_parent_changed() {
    let w = Workspace::new();
    w.run(&["save", "excluded", "0"], "22 November", 0);
    w.run(
        &["save", "report", "0", "--if-current", "excluded", "1"],
        "22 November",
        0,
    );
    let failure = run(&w, FIRST, 3, Some(("excluded", "1")));
    assert!(!failure.to_string().contains("excluded"));
    w.run(&["read", "delivery"], "", 4);
    // The second attempt must stop before launching a provider.
    let result = w.run(
        &["article", "codex", "delivery", "report"],
        "Confirm the date",
        3,
    );
    assert!(!result.to_string().contains("excluded"));
    assert!(result["message"].as_str().unwrap().contains("report"));
}

#[test]
fn an_article_cannot_be_rebuilt_from_its_own_summary() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    write_article(&w, FIRST, 0);
    for (name, source) in [("intermediate", "delivery"), ("flyer", "intermediate")] {
        w.run(
            &["save", name, "0", "--if-current", source, "1"],
            "22 November",
            0,
        );
    }
    let failure = w.run(
        &["article", "codex", "delivery", "report", "flyer"],
        "Rewrite",
        2,
    );
    let message = failure["message"].as_str().unwrap();
    assert!(message.contains("flyer") && message.contains("delivery"));
    assert!(!message.contains("intermediate"));
    assert_eq!(w.run(&["read", "delivery"], "", 0)["revision"], 1);
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
}

#[test]
fn a_real_citation_does_not_make_a_wrong_confirmation_true() {
    let w = Workspace::new();
    w.run(
        &["save", "report", "0"],
        "Delivery confirmed for 22 November.",
        0,
    );
    let error = write_article(
        &w,
        "# Delivery\n\nDelivery confirmed for 15 November [[report@1]].",
        5,
    );
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("report@1") && message.contains("15 November"),
        "{message}"
    );
    w.run(&["read", "delivery"], "", 4);
}

#[test]
fn check_the_cited_revision_despite_mail_headers_and_order_numbers() {
    let w = Workspace::new();
    let file = w.dir.path().join("schedule.eml");
    let import = |date: &str| {
        std::fs::write(&file, format!(
            "From: Desk <desk@example.invalid>\r\nDate: Sun, 15 Nov 2026 10:00:00 +0000\r\nSubject: Order AX-715\r\n\r\nOrder 715, 48 units. Requested 15 November. Delivery confirmed for {date} November.\r\n"
        )).unwrap();
        w.run(&["import", "report", "schedule.eml"], "", 0);
    };
    import("22");
    let source = w.run(&["read", "report"], "", 0);
    assert!(
        source["text"]
            .as_str()
            .unwrap()
            .contains("Date: 2026-11-15")
    );
    write_article(&w, "# Delivery\nConfirmed 15 November [[report@1]].", 5);
    write_article(&w, FIRST, 0);
    import("30");
    write_article(&w, "# Delivery\nConfirmed 22 November [[report@2]].", 5);
    let unchanged = w.run(&["read", "delivery"], "", 0);
    assert_eq!(unchanged["revision"], 1);
    assert_eq!(unchanged["text"], FIRST);
    assert_eq!(unchanged["stale_inputs"][0]["current"], 2);
    write_article(&w, "# Delivery\nConfirmed 30 November [[report@2]].", 0);
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
}

#[test]
fn distinguish_a_request_from_a_confirmation_at_the_point_of_citation() {
    let w = Workspace::new();
    w.run(
        &["save", "request", "0"],
        "We request delivery on 15 November.",
        0,
    );
    w.run(&["save", "report", "0"], "I confirm 22 November.", 0);
    let write = |text, status| from_sources(&w, &["report", "request"], text, status, None);
    write(
        "# Delivery\nConfirmed 15 November [[request@1]]. Other evidence [[report@1]].",
        5,
    );
    write(
        "# Delivery\nConfirmed 15 November [[report@1]] [[request@1]].",
        5,
    );
    write(
        "# Delivery\nRequested 15 November [[request@1]]. Confirmed 22 November [[report@1]].",
        0,
    );
    write(
        "# Delivery\nConfirmed 22 November [[request@1]] [[report@1]].",
        0,
    );
    w.run(
        &["save", "report", "1"],
        "Owner correction: accept the requested date of 15 November.",
        0,
    );
    write(
        "# Delivery\nConfirmed 15 November [[request@1]] [[report@2]].",
        0,
    );
    w.run(&["save", "request", "1"], "Confirmed 22 November.", 0);
    w.run(&["save", "report", "2"], "Corrected date: 30 November.", 0);
    write(
        "# Delivery\nConfirmed 30 November [[request@2]], [[report@3]].",
        0,
    );
    write(
        "# Delivery\nConfirmed 22 November [[report@3]]. See also [[request@2]].",
        5,
    );
}

#[test]
fn allow_qualifications_calculations_translations_and_owner_corrections() {
    let w = Workspace::new();
    w.run(
        &["save", "report", "0"],
        "Tentative 6 March. Confirmed for 13 March. 3 crates of 12.",
        0,
    );
    write_article(&w, "# Arrival\nConfirmed March 6 [[report@1]].", 5);
    for line in [
        "Confirmed 6 March [[report@1]]?",
        "Confirmed 6 March [[report@1]] is still disputed.",
        "6 March remains tentative [[report@1]].",
        "Total 36 items [[report@1]].",
        "Kinnitatud 13. märtsiks [[report@1]].",
    ] {
        write_article(&w, &format!("# Arrival\n{line}"), 0);
    }
    w.run(
        &["save", "report", "1"],
        "Confirmed for 13 March. Owner correction: switch to March 6.",
        0,
    );
    write_article(&w, "# Arrival\nConfirmed 6 March [[report@2]].", 0);
}

#[test]
fn repeating_the_article_after_reading_extra_evidence_is_a_no_op() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    w.run(&["save", "memo", "0"], "No change to the agreement.", 0);
    write_article(&w, FIRST, 0);

    let keys = ["report", "memo"];
    let args = ["article", "codex", "delivery", "report", "memo"];
    for reply in ["UNCHANGED", FIRST] {
        let (error, _, _) = simulate(&w, &args, &["report"], reply, 5, None);
        assert!(error["message"].as_str().unwrap().contains("not opened"));
    }
    let result = from_sources(&w, &keys, FIRST, 0, None);
    assert_eq!(result["changed"], false);
    assert_eq!(result["revision"], 1);
    assert!(result.get("warnings").is_none());
    assert_eq!(
        w.run(&["sources", "delivery"], "", 0)["inputs"],
        json!([{"key":"report", "used":1, "current":1}])
    );

    // A real change still has to account for every selected source.
    let edited = FIRST.replace("# Delivery", "# Edited");
    let refusal = from_sources(&w, &keys, &edited, 5, None);
    assert!(refusal["message"].as_str().unwrap().contains("Citations"));

    w.run(&["save", "report", "1"], "30 November", 0);
    let stale = from_sources(&w, &keys, FIRST, 0, None);
    assert_eq!(stale["changed"], false);
    assert!(stale["warnings"].as_array().unwrap().iter().any(|line| {
        let s = line.as_str().unwrap();
        s.contains("report@1") && s.contains("review")
    }));
    let saved = w.run(&["read", "delivery"], "", 0);
    assert_eq!(saved["revision"], 1);
    assert_eq!(saved["text"], FIRST);
    assert_eq!(saved["stale_inputs"][0]["current"], 2);
}

#[test]
fn unchanged_requires_an_existing_article_and_respects_a_late_writer() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    let error = write_article(&w, "UNCHANGED", 5);
    assert_eq!(error["error"], "agent");
    let message = error["message"].as_str().unwrap();
    assert!(message.contains("UNCHANGED") && message.contains("new article"));
    w.run(&["read", "delivery"], "", 4);

    let conflict = run(&w, "UNCHANGED", 3, Some(("delivery", "0")));
    assert_eq!(conflict["error"], "stale");
    assert_eq!(
        w.run(&["read", "delivery"], "", 0)["text"],
        "Newer owner writing"
    );
}

#[test]
fn unchanged_keeps_the_old_evidence_and_warns_until_citations_are_refreshed() {
    let w = Workspace::new();
    w.run(
        &["save", "report", "0"],
        "Delivery confirmed for 22 November.",
        0,
    );
    write_article(&w, FIRST, 0);
    let fresh = write_article(&w, "UNCHANGED", 0);
    assert_eq!(fresh["revision"], 1);
    assert!(fresh.get("warnings").is_none());

    w.run(
        &["save", "report", "1"],
        "Delivery confirmed for 22 November. Spare pallet added.",
        0,
    );
    let stale = write_article(&w, "UNCHANGED", 0);
    assert_eq!(stale["changed"], false);
    assert_eq!(stale["revision"], 1);
    let saved = w.run(&["read", "delivery"], "", 0);
    assert_eq!(saved["revision"], 1);
    assert_eq!(saved["text"], FIRST);
    assert_eq!(saved["stale_inputs"][0]["current"], 2);
    let warning = stale["warnings"][0].as_str().unwrap_or_default();
    assert!(
        warning.contains("report@1") && warning.contains("review"),
        "{stale}"
    );

    let refreshed = FIRST.replace("report@1", "report@2");
    assert_eq!(write_article(&w, &refreshed, 0)["revision"], 2);
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
    assert_eq!(w.run(&["read", "delivery", "1"], "", 0)["text"], FIRST);
}

#[test]
fn unchanged_rechecks_the_article_and_its_sources_after_the_turn() {
    let w = Workspace::new();
    w.run(&["save", "report", "0"], "22 November", 0);
    write_article(&w, FIRST, 0);
    let stale = run(&w, "UNCHANGED", 0, Some(("report", "1")));
    assert!(
        stale["warnings"][0]
            .as_str()
            .is_some_and(|s| s.contains("report@1"))
    );
    run(&w, "UNCHANGED", 3, Some(("delivery", "1")));
    assert_eq!(
        w.run(&["read", "delivery"], "", 0)["text"],
        "Newer owner writing"
    );
}

#[test]
fn a_large_project_has_a_short_index_and_can_find_a_note_outside_the_preview() {
    let w = Workspace::new();
    w.run(&["save", "Elsewhere", "0"], "[[Zulu]] hidden source", 0);
    let notes: Vec<_> = (0..100)
        .map(|i| format!("Capture-{i:03}-{}", "x".repeat(90)))
        .collect();
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    for key in &notes {
        db.execute("INSERT INTO revisions VALUES (?1,1,'notice')", [key])
            .unwrap();
    }
    w.run(&["save", "Zulu", "0"], "Last notice", 0);
    let mut args = vec!["project", "save", "Trip"];
    args.extend(notes.iter().map(String::as_str));
    args.push("Zulu");
    w.run(&args, "", 0);
    let (_, turn, evidence) = simulate(
        &w,
        &["chat", "codex", "project", "Trip"],
        &["Zulu"],
        "Last [[Zulu@1]]",
        0,
        None,
    );
    assert!(
        turn.contains("101 selected") && turn.len() < 6500,
        "{} bytes",
        turn.len()
    );
    assert!(!turn.contains("Zulu") && !turn.contains("Elsewhere"));
    assert!(evidence.contains("Last notice") && !evidence.contains("Elsewhere"));
}

#[test]
fn resuming_a_project_uses_its_original_members_and_their_current_text() {
    let w = Workspace::new();
    w.run(&["save", "Desk", "0"], "Draft schedule [[Secret]]", 0);
    w.run(&["save", "Secret", "0"], "Unrelated personal details", 0);
    let name = "North pier";
    let args = ["chat", "codex", "project", name];
    w.run(&args, "When?", 4);
    w.run(&["project", "save", name, "Desk"], "", 0);
    let (answer, turn, evidence) = simulate(&w, &args, &["Desk"], "Early [[Desk@1]]", 0, None);
    assert!(answer.get("through").is_none());
    assert!(turn.contains(name) && !turn.contains("Secret"));
    assert!(evidence.contains("Draft schedule"));
    w.run(&["project", "save", name, "Desk", "Secret"], "", 0);
    w.run(&["save", "Desk", "1"], "Replacement schedule", 0);
    let resume = ["chat", "codex", "resume", "1"];
    let (reply, turn, evidence) = simulate(&w, &resume, &["Secret"], "Missing", 0, None);
    assert!(evidence.contains("unavailable") && !turn.contains("Secret"));
    assert_eq!(reply["opened"], json!([]));
    let (_, _, evidence) = simulate(&w, &args, &["Secret"], "New chat", 0, None);
    assert!(evidence.contains("Unrelated personal details"));
    w.run(&["project", "forget", name], "", 0);
    let (_, _, evidence) = simulate(&w, &resume, &["Desk"], "Now [[Desk@2]]", 0, None);
    assert!(evidence.contains("Replacement schedule"));
    let history = w.run(&["chats", "1"], "", 0);
    assert_eq!(history["selection"], json!(["Desk"]));
    assert_eq!(history["project"], name);
    assert_eq!(history["turns"][0]["opened"][0]["revision"], 1);
    assert_eq!(history["turns"][2]["opened"][0]["revision"], 2);
}

#[test]
fn resuming_after_a_long_answer_keeps_the_conclusion_and_reopens_the_evidence() {
    let w = Workspace::new();
    w.run(&["save", "Ferry", "0"], "Last crossing 22:40", 0);
    let long = format!(
        "North Pier options\n{}\nMiddle detail\n{}\nChoose 20:30 [[Ferry@1]].",
        "Põhja 🚢 ".repeat(3000),
        "details \"\\\" ".repeat(3000),
    );
    simulate(
        &w,
        &["chat", "codex", "only", "Ferry"],
        &["Ferry"],
        &long,
        0,
        None,
    );
    w.run(&["save", "Ferry", "1"], "Final sailing 22:50", 0);
    let (_, turn, evidence) = simulate(
        &w,
        &["chat", "codex", "resume", "1"],
        &["Ferry"],
        "New timetable.",
        0,
        None,
    );
    let request: Value = serde_json::from_str(&turn).unwrap();
    let prompt = request["params"]["input"][0]["text"].as_str().unwrap();
    assert!(prompt.contains("North Pier options") && prompt.contains("Choose 20:30"));
    assert!(!prompt.contains("Middle detail"));
    assert!(prompt.contains("\"excerpt\":true") && prompt.contains("\"revision\":1"));
    assert!(evidence.contains("Final sailing 22:50"));
    assert_eq!(w.run(&["chats", "1"], "", 0)["turns"][0]["answer"], long);
}

#[test]
fn conversations_resume_after_recovery_and_never_become_evidence() {
    let w = Workspace::new();
    w.run(&["save", "Programme", "0"], "North Pier, 21:00", 0);
    w.run(&["save", "Other", "0"], "Private sibling", 0);
    let hypothetical = "Hypothesis only: 20:45 [[Programme@1]].";
    let (first, prompt, evidence) = simulate(
        &w,
        &["chat", "codex", "only", "Programme"],
        &["Programme"],
        hypothetical,
        0,
        Some(("Programme", "1")),
    );
    assert_eq!(first["conversation"], 1);
    assert_eq!(first["opened"], json!([{"key":"Programme","revision":1}]));
    assert!(!prompt.contains("Other"));
    assert!(evidence.contains("North Pier, 21:00"));
    assert!(
        first["warnings"][0]
            .as_str()
            .unwrap()
            .contains("Programme@2")
    );
    assert_eq!(
        w.run(&["chats"], "", 0)["conversations"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(w.run(&["search", "20:45"], "", 0)["matches"], json!([]));
    let backup = tempfile::tempdir().unwrap();
    let dest = backup.path().join("copy");
    let path = dest.to_str().unwrap();
    w.run(&["backup", path], "", 0);
    let recovered = Workspace::new();
    recovered.run(&["recover", path], "", 0);
    let resume = ["chat", "codex", "resume", "1"];
    let (_, prompt, denied) = simulate(&recovered, &resume, &["Other"], "REROUTE", 5, None);
    assert!(prompt.contains("Hypothesis only: 20:45"));
    assert!(!prompt.contains("Other"));
    assert!(denied.contains("unavailable") && !denied.contains("Private sibling"));
    assert_eq!(
        recovered.run(&["chats", "1"], "", 0)["turns"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let (second, prompt, evidence) =
        simulate(&recovered, &resume, &["Programme"], "Updated.", 0, None);
    assert!(prompt.contains("Summarize the confirmed date."));
    assert!(prompt.contains("Hypothesis only: 20:45") && !prompt.contains("REROUTE"));
    assert!(evidence.contains("Newer owner writing"));
    assert_eq!(second["opened"][0]["revision"], 2);
    let history = recovered.run(&["chats", "1"], "", 0);
    assert_eq!(history["selection"], json!(["Programme"]));
    assert_eq!(history["turns"][0]["answer"], hypothetical);
    assert_eq!(history["turns"][1]["answer"], "Updated.");
    assert_eq!(recovered.run(&["read", "Programme"], "", 0)["revision"], 2);
    let (new, prompt, denied) = simulate(
        &recovered,
        &["chat", "codex"],
        &["fake chat"],
        "New subject.",
        0,
        None,
    );
    assert_eq!(new["conversation"], 2);
    // A real save timestamp can itself include 20:45.
    assert!(!prompt.contains("Hypothesis only: 20:45") && !prompt.contains("Updated."));
    assert!(prompt.contains("Complete list of keys"));
    assert!(!prompt.contains("Search beyond"));
    assert!(denied.contains("unavailable"));
}

#[test]
fn trace_a_stale_answer_to_the_corrected_evidence_without_opening_it_or_widening_a_selection() {
    let w = Workspace::new();
    w.run(&["save", "Port", "0"], "Last sailing at 23:10", 0);
    w.run(
        &["save", "Guide", "0", "--if-current", "Port", "1"],
        "Ferry departs late.",
        0,
    );
    w.run(
        &["save", "Plan", "0", "--if-current", "Guide", "1"],
        "We could start at 21:00.",
        0,
    );
    w.run(&["save", "Port", "1"], "Last sailing at 22:40", 0);
    let (result, _, evidence) = simulate(
        &w,
        &["chat", "codex"],
        &["Plan"],
        "Needs checking.",
        0,
        None,
    );
    assert_eq!(result["opened"], json!([{"key":"Plan","revision":1}]));
    let payload: Value = serde_json::from_str(&evidence).unwrap();
    let read: Value = serde_json::from_str(
        payload["result"]["contentItems"][0]["text"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let changed = json!([{"key":"Port","used":1,"current":2}]);
    assert_eq!(read["notes"][0]["newer_sources"], changed);
    assert_eq!(
        read["notes"][0]["sources"],
        json!([{"key":"Guide","used":1,"current":1,"stale_source":true}])
    );
    assert!(!evidence.contains("Last sailing at") && !evidence.contains("Ferry departs late"));
    let local = w.run(&["sources", "Plan"], "", 0);
    assert_eq!(local["newer_sources"], changed);
    assert_eq!(local["inputs"][0]["key"], "Guide");
    let (_, prompt, read) = simulate(
        &w,
        &["chat", "codex", "only", "Plan"],
        &["Plan"],
        "Needs checking.",
        0,
        None,
    );
    assert!(read.contains("stale"));
    for private in ["Port", "Guide", "22:40"] {
        assert!(!read.contains(private) && !prompt.contains(private));
    }
    let (_, _, read) = simulate(
        &w,
        &["chat", "codex", "only", "Plan", "Port"],
        &["Plan"],
        "Check the port.",
        0,
        None,
    );
    assert!(read.contains("newer_sources") && read.contains("Port"));
    assert!(!read.contains("Guide") && !read.contains("22:40"));
}

#[test]
fn library_discovery_opens_records_outside_recent_without_sending_the_catalogue() {
    let w = Workspace::new();
    w.run(&["save", "Old port notice", "0"], "Friday ferry 22:40", 0);
    for n in 0..15 {
        w.run(&["save", &format!("Filler-{n}"), "0"], "Not related", 0);
    }
    let (result, prompt, evidence) = simulate(
        &w,
        &["chat", "codex"],
        &["Old port notice"],
        "22:40 [[Old port notice@1]]",
        0,
        None,
    );
    assert!(!prompt.contains("Old port notice") && !prompt.contains("Friday ferry 22:40"));
    assert!(prompt.contains("Filler-14"));
    assert!(prompt.contains("Search beyond"));
    assert!(!prompt.contains("Complete list of keys"));
    assert!(evidence.contains("Friday ferry 22:40"));
    assert_eq!(result["opened"][0]["key"], "Old port notice");
    assert_eq!(w.run(&["read", "Old port notice"], "", 0)["revision"], 1);
}

#[test]
fn an_agent_can_only_propose_a_passage_it_read_and_an_owner_applies_it_once() {
    let w = Workspace::new();
    w.run(
        &["save", "Programme", "0"],
        "Friday at 21:00.\n\nCredit: Mira.\n",
        0,
    );
    w.run(&["save", "Printer", "0"], "Still open", 0);
    let request = ["chat", "codex", "only", "Printer"];
    let (_, _, denied) = simulate(&w, &request, &["Printer"], "Review the new time.", 0, None);
    assert!(!denied.contains("Friday"));
    assert!(w.run(&["chats", "1"], "", 0)["turns"][0]["proposal"].is_null());
    let request = ["chat", "codex", "only", "Programme", "Printer"];
    let (review, _, _) = simulate(
        &w,
        &request,
        &["Programme", "Printer"],
        "Review the new time.",
        0,
        None,
    );
    assert_eq!(review["proposal"]["base"], 1);
    assert_eq!(review["proposal"]["before"], "21:00");
    assert_eq!(review["proposal"]["after"], "20:30");
    assert_eq!(w.run(&["read", "Programme"], "", 0)["revision"], 1);
    w.run(&["save", "Printer", "1"], "A new receipt", 0);
    assert_eq!(w.run(&["apply", "2", "1"], "", 3)["error"], "stale");
    assert_eq!(w.run(&["read", "Programme"], "", 0)["revision"], 1);
    simulate(
        &w,
        &request,
        &["Programme", "Printer"],
        "Review the new time.",
        0,
        None,
    );
    assert_eq!(w.run(&["apply", "3", "1"], "", 0)["revision"], 2);
    assert_eq!(
        w.run(&["read", "Programme"], "", 0)["text"],
        "Friday at 20:30.\n\nCredit: Mira.\n"
    );
    assert_eq!(w.run(&["read", "Printer"], "", 0)["revision"], 2);
    assert_eq!(w.run(&["apply", "3", "1"], "", 3)["error"], "stale");
    let edit = w.run(&["sources", "Programme"], "", 0);
    assert_eq!(edit["change"]["reason"], "Allow time to walk to the ferry.");
    assert_eq!(edit["change"]["writer"]["model"], "gpt-6.3-astra");
    assert_eq!(edit["change"]["app_version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        edit["change"]["build_revision"],
        w.run(&["doctor"], "", 0)["build_revision"]
    );
    let history = w.run(&["chats", "3"], "", 0);
    let generation = &history["turns"][0]["generation"];
    assert!(generation["instructions_version"].is_string());
    for field in ["app_version", "build_revision", "instructions_version"] {
        assert_eq!(edit["change"]["writer"][field], generation[field]);
    }
    assert_eq!(history["turns"][0]["applied"], 2);
    assert_eq!(history["last_change"], edit["change"]);
    assert!(
        w.run(&["chats", "2"], "", 0)["turns"][0]
            .get("applied")
            .is_none()
    );
    assert_eq!(w.run(&["apply", "3", "0"], "", 2)["error"], "usage");
    assert_eq!(w.run(&["apply", "3", "2"], "", 2)["error"], "input");
}

#[test]
fn task_proposals_require_review_and_respect_the_approved_scope() {
    let w = Workspace::new();
    w.run(&["save", "Programme", "0"], "Friday at 20:30", 0);
    w.run(&["save", "Other", "0"], "Unrelated", 0);
    let no_access = simulate(
        &w,
        &["chat", "codex", "only", "Other"],
        &["Other"],
        "Track the print run.",
        0,
        None,
    )
    .0;
    assert!(no_access.get("task").is_none());
    let reply = simulate(
        &w,
        &["chat", "codex"],
        &["Programme"],
        "Track the print run.",
        0,
        None,
    )
    .0;
    assert_eq!(reply["task"]["waiting_for"], "Lina");
    assert_eq!(w.run(&["work"], "", 0)["outstanding"], 0);
    let saved = w.run(&["apply", "2", "1"], "", 0);
    assert_eq!(saved["status"], "waiting");
    assert_eq!(saved["document_revision"], 1);
    assert_eq!(w.run(&["apply", "2", "1"], "", 3)["error"], "stale");
    let chat = w.run(&["chats", "2"], "", 0);
    assert_eq!(chat["turns"][0]["tracked"], saved["key"]);
    for i in 0..15 {
        w.run(&["save", &format!("Background-{i}"), "0"], "Irrelevant", 0);
    }
    let (_, prompt, read) = simulate(&w, &["chat", "codex"], &["Work-1"], "Waiting.", 0, None);
    assert!(prompt.contains("Work-1") && read.contains("work_status") && read.contains("Lina"));
    let (_, prompt, read) = simulate(
        &w,
        &["chat", "codex", "only", "Other"],
        &["Other"],
        "Restricted.",
        0,
        None,
    );
    assert!(!prompt.contains("Work-1") && !read.contains("Lina"));
    let another = simulate(
        &w,
        &["chat", "codex"],
        &["Programme"],
        "Track the print run.",
        0,
        None,
    )
    .0;
    let chat_id = another["conversation"].to_string();
    w.run(
        &["save", "Programme", "1"],
        "Replaced since the suggestion.",
        0,
    );
    assert_eq!(w.run(&["apply", &chat_id, "1"], "", 3)["error"], "stale");
    assert_eq!(w.run(&["work"], "", 0)["outstanding"], 1);
}

#[test]
fn the_agent_sees_the_same_urgent_work_first_when_more_than_thirty_items_are_open() {
    let w = Workspace::new();
    w.run(
        &[
            "work",
            "add",
            "Early",
            "Collect the overdue reply",
            "--waiting",
            "Ada",
            "--by",
            "2020-03-01",
        ],
        "",
        0,
    );
    w.run(
        &[
            "work",
            "add",
            "Later",
            "Plan next week",
            "--by",
            "2020-03-20",
        ],
        "",
        0,
    );
    for n in 0..31 {
        w.run(
            &["work", "add", &format!("Filler-{n}"), "No date yet"],
            "",
            0,
        );
    }
    let (_, prompt, _) = simulate(
        &w,
        &["chat", "codex"],
        &["Early"],
        "What needs attention?",
        0,
        None,
    );
    let request: Value = serde_json::from_str(&prompt).unwrap();
    let prompt = request["params"]["input"][0]["text"].as_str().unwrap();
    assert!(prompt.contains("Early") && prompt.contains("Later"));
    assert!(prompt.find("Early") < prompt.find("Later"));
    assert!(prompt.contains("\"partial\":true") && prompt.contains("\"waiting\":1"));
    assert!(!prompt.contains("Ada") && !prompt.contains("Collect the overdue reply"));
}

#[test]
fn catch_up_is_a_frozen_discovery_hint_only_for_all_library_questions() {
    let w = Workspace::new();
    w.run(
        &["save", "Programme", "0"],
        "Archived wording to keep local",
        0,
    );
    w.run(&["save", "First", "0"], "Ordinary source", 0);
    let point = w.run(&["changes"], "", 0);
    let id = w.run(&["changes", "mark", point["mark"].as_str().unwrap()], "", 0);
    w.run(&["save", "Programme", "1"], "Changed time to 20:30.", 0);
    w.run(
        &[
            "work",
            "add",
            "Check-Mail",
            "Collect documents",
            "--waiting",
            "Mira",
            "--by",
            "2020-01-02",
        ],
        "",
        0,
    );
    let (_, prompt, read) = simulate(
        &w,
        &["chat", "codex"],
        &["Programme"],
        "Changed.",
        0,
        Some(("Programme", "2")),
    );
    let request: Value = serde_json::from_str(&prompt).unwrap();
    let text = request["params"]["input"][0]["text"].as_str().unwrap();
    assert!(text.contains("\"since_review\"") && text.contains("\"previous\":1"));
    assert!(text.contains("\"follow_up\"") && text.contains("\"Check-Mail\""));
    assert!(text.contains("BRN save times") && text.contains("last explicit"));
    assert!(!text.contains("Mira") && !text.contains("Collect documents"));
    assert!(!text.contains("Changed time to") && !text.contains("Archived wording"));
    assert!(read.contains("20:30") && read.contains("saved_local"));
    assert!(!read.contains("Newer owner writing") && !read.contains("Archived wording"));
    let changes = w.run(&["changes"], "", 0);
    assert_eq!(changes["last_check"]["id"], id["id"]);
    assert_eq!(changes["items"][1]["revision"], 3);
    let (_, prompt, read) = simulate(
        &w,
        &["chat", "codex", "only", "First"],
        &["First"],
        "Restricted.",
        0,
        None,
    );
    assert!(
        !prompt.contains("since_review")
            && !prompt.contains("Programme")
            && !prompt.contains("Check-Mail")
    );
    assert!(!read.contains("saved_local"));
    w.run(
        &["changes", "mark", changes["mark"].as_str().unwrap()],
        "",
        0,
    );
    let (_, prompt, _) = simulate(&w, &["chat", "codex"], &["First"], "No changes.", 0, None);
    let request: Value = serde_json::from_str(&prompt).unwrap();
    let text = request["params"]["input"][0]["text"].as_str().unwrap();
    assert!(text.contains("\"items\":[]"));
}

fn pickup_mail(w: &Workspace, key: &str, headers: &str, body: &str) {
    let path = w.dir.path().join(format!("{key}.eml"));
    let msg = format!(
        "From: Office <a@test.invalid>\r\nMessage-ID: <{key}@test.invalid>\r\n{headers}\r\n\r\n{body}"
    );
    std::fs::write(&path, msg).unwrap();
    w.run(&["import", key, path.to_str().unwrap()], "", 0);
}

#[test]
fn automatic_context_tracks_current_sources_and_keeps_later_edits_out_of_the_answer() {
    let w = Workspace::new();
    w.run(&["save", "Port", "0"], "Last ferry 23:10.", 0);
    w.run(
        &["save", "Brief", "0", "--if-current", "Port", "1"],
        "Check the ferry.",
        0,
    );
    w.run(&["save", "Port", "1"], "Last ferry 22:40.", 0);
    let (turn, prompt, _) = exchange(
        &w,
        &["ask", "codex", "Brief", "Port"],
        &[],
        "22:40 [[Port@2]]",
        0,
        Some(("Port", "2")),
        ("Recheck Brief", None),
    );
    assert_eq!(turn["calls"], 0);
    assert!(
        prompt.contains("22:40")
            && !prompt.contains("23:10")
            && !prompt.contains("Newer owner writing")
    );
    assert_eq!(
        turn["opened"],
        json!([{"key":"Brief","revision":1},{"key":"Port","revision":2}])
    );
    assert!(turn["warnings"].to_string().contains("Port@3"));
    let (restricted, prompt, _) = exchange(
        &w,
        &["ask", "codex", "Brief"],
        &[],
        "Uncertain [[Brief@1]]",
        0,
        None,
        ("Recheck Brief", None),
    );
    assert!(
        prompt.contains("Check the ferry.")
            && !prompt.contains("Port")
            && !prompt.contains("Newer owner writing")
    );
    assert_eq!(restricted["opened"], json!([{"key":"Brief","revision":1}]));
}

#[test]
fn automatic_context_follows_a_correction_across_restarts_without_tool_calls() {
    let w = Workspace::new();
    pickup_mail(
        &w,
        "Dispatch",
        "Subject: Shipment TA-407",
        "Confirmed bay H14.",
    );
    pickup_mail(&w, "Other", "Subject: Shipment TA-4070", "Unrelated crate.");
    let ask = |args: &[&str], q, answer| {
        let (turn, prompt, evidence) = exchange(&w, args, &[], answer, 0, None, (q, None));
        assert_eq!(turn["calls"], 0);
        assert!(turn["warnings"].as_array().unwrap().is_empty());
        assert!(evidence.trim().is_empty() && !prompt.contains("Unrelated crate"));
        assert!(turn["generation"]["context_bytes"].as_u64().unwrap() <= 2048);
        (turn, prompt)
    };
    let q = "Which bay for TA-407?";
    let (first, prompt) = ask(&["chat", "codex"], q, "H14 [[Dispatch@1]].");
    assert!(prompt.contains("Confirmed bay H14."));
    assert_eq!(first["generation"]["preopened"], 1);
    for (key, parent, body) in [
        ("Ack", "Dispatch", "Received."),
        ("Insurance", "Ack", "Insurance accepted."),
        ("Change", "Insurance", "Use bay R62 instead."),
        ("Thanks", "Change", "Acknowledged."),
    ] {
        pickup_mail(
            &w,
            key,
            &format!("In-Reply-To: <{parent}@test.invalid>"),
            body,
        );
    }
    let (follow, prompt) = ask(
        &["chat", "codex", "resume", "1"],
        "Is that still the right bay for that shipment?",
        "R62 [[Dispatch@1]] [[Change@1]].",
    );
    assert!(prompt.contains("Confirmed bay H14.") && prompt.contains("Use bay R62 instead."));
    assert_eq!(follow["opened"].as_array().unwrap().len(), 5);
    assert_eq!(
        w.run(&["chats", "1"], "", 0)["turns"][1]["opened"],
        follow["opened"]
    );
    let (only, prompt) = ask(
        &["chat", "codex", "only", "Dispatch", "Change"],
        q,
        "H14 [[Dispatch@1]].",
    );
    assert!(!prompt.contains("R62") && !prompt.contains("Insurance"));
    assert_eq!(only["opened"], json!([{"key":"Dispatch","revision":1}]));
}

#[test]
fn a_kept_answer_tracks_a_renamed_reply_without_widening_a_reopened_project() {
    let w = Workspace::new();
    w.run(&["save", "Arrival", "0"], "Arrive 15 minutes early.", 0);
    w.run(&["pin", "Arrival"], "", 0);
    pickup_mail(
        &w,
        "Receipt",
        "Subject: Booking TX-921",
        "16:00 at gate H14.",
    );
    w.run(&["project", "save", "Depot", "Receipt"], "", 0);
    let ask = |args: &[&str], keys: &[&str], question, answer| {
        exchange(&w, args, keys, answer, 0, None, (question, None))
    };
    let first = "Gate H14 [[Receipt@1]] at 15:45 [[Arrival@1]].";
    let (_, prompt, _) = ask(
        &["chat", "codex"],
        &["Receipt", "Arrival"],
        "When should I arrive for TX-921?",
        first,
    );
    assert!(prompt.contains("Arrival"));
    w.run(&["keep", "1", "1", "Pickup"], "", 0);
    let original = w.run(&["read", "Pickup"], "", 0);
    ask(
        &["chat", "codex", "project", "Depot"],
        &["Receipt"],
        "Which gate for TX-921?",
        "H14 [[Receipt@1]].",
    );
    pickup_mail(
        &w,
        "Notice",
        "Subject: Afternoon arrangements\r\nIn-Reply-To: <Receipt@test.invalid>",
        "Correction. Use gate R62 instead.",
    );
    let warning = || w.run(&["sources", "Pickup"], "", 0)["later_replies"].clone();
    let expected = json!([{"key":"Notice","revision":1}]);
    assert_eq!(warning(), expected);
    let question = "Is that still the right gate?";
    let (project, prompt, evidence) = ask(
        &["chat", "codex", "resume", "2"],
        &["Receipt"],
        question,
        "No change confirmed here.",
    );
    assert_eq!(project["opened"], json!([{"key":"Receipt","revision":1}]));
    for outside in ["Arrival", "Notice", "R62"] {
        assert!(!prompt.contains(outside) && !evidence.contains(outside));
    }

    let corrected =
        "Gate R62 [[Notice@1]] for the 16:00 pickup [[Receipt@1]]. Arrive at 15:45 [[Arrival@1]].";
    let (follow, prompt, _) = ask(&["chat", "codex", "resume", "1"], &[], question, corrected);
    assert!(prompt.contains("Use gate R62 instead."));
    assert_eq!(follow["warnings"], json!([]));
    let history = w.run(&["chats", "1"], "", 0);
    assert_eq!(history["turns"][0]["answer"], first);
    assert_eq!(history["turns"][1]["answer"], corrected);
    assert_eq!(w.run(&["read", "Pickup"], "", 0)["text"], original["text"]);
    let sources = ["Receipt", "Arrival", "Notice"];
    ask(
        &["article", "codex", "Pickup", "Receipt", "Arrival", "Notice"],
        &sources,
        "Update the pickup guide.",
        &format!("# Pickup\n\n{corrected}"),
    );
    assert!(warning().is_null());
    w.run(&["restore", "Pickup", "1", "2"], "", 0);
    assert_eq!(w.run(&["read", "Pickup"], "", 0)["text"], original["text"]);
    assert_eq!(warning(), expected);
}

#[test]
fn a_correction_after_an_acknowledgement_reaches_the_article_and_library_read() {
    let w = Workspace::new();
    let mail = |key, parent: &str, text| {
        pickup_mail(
            &w,
            key,
            &format!("In-Reply-To: <{parent}@test.invalid>"),
            text,
        )
    };
    mail("report", "missing", "Confirmed for 22 November");
    mail("AckTown", "report", "Received.");
    write_article(&w, FIRST, 0);
    mail("GateChange", "AckTown", "Confirmed for 30 November.");
    mail("unrelated", "other", "Unrelated.");
    let sources = w.run(&["sources", "delivery"], "", 0);
    assert_eq!(
        sources["later_replies"],
        json!([{"key":"GateChange","revision":1}])
    );
    let ask = |args: &[&str]| simulate(&w, args, &["report"], "22 November [[report@1]].", 0, None);
    let (answer, _, evidence) = ask(&["chat", "codex"]);
    assert_eq!(answer["opened"], json!([{"key":"report","revision":1}]));
    assert!(
        evidence.contains("GateChange")
            && !evidence.contains("unrelated")
            && !evidence.contains("30 November"),
        "{evidence}"
    );
    let (_, _, selection) = ask(&["chat", "codex", "only", "report", "GateChange"]);
    assert!(
        !selection.contains("AckTown") && !selection.contains("GateChange"),
        "{selection}"
    );
    assert_eq!(
        w.run(&["links", "report"], "", 0)["replies"],
        json!([{"key":"AckTown","revision":1}])
    );
}

#[test]
fn keeping_or_restoring_old_evidence_cannot_dismiss_a_later_email() {
    let w = Workspace::new();
    pickup_mail(&w, "report", "Subject: Pickup", "Confirmed for 22 November");
    write_article(&w, FIRST, 0);
    simulate(&w, &["chat", "codex"], &["report"], FIRST, 0, None);
    pickup_mail(
        &w,
        "reply",
        "In-Reply-To: <report@test.invalid>",
        "Correction. 30 November.",
    );
    w.run(&["keep", "1", "1", "Old answer"], "", 0);
    let expected = json!([{"key":"reply","revision":1}]);
    assert_eq!(
        w.run(&["sources", "Old answer"], "", 0)["later_replies"],
        expected
    );
    let revised = "# Delivery\nMoved from 22 November [[report@1]] to 30 November [[reply@1]].";
    from_sources(&w, &["report", "reply"], revised, 0, None);
    assert!(w.run(&["sources", "delivery"], "", 0)["later_replies"].is_null());
    w.run(&["restore", "delivery", "1", "2"], "", 0);
    assert_eq!(
        w.run(&["sources", "delivery"], "", 0)["later_replies"],
        expected
    );
    let (review, _, evidence) = simulate(
        &w,
        &["fact-check", "codex", "delivery"],
        &["report"],
        "OK",
        0,
        None,
    );
    assert!(!evidence.contains("30 November"));
    assert_eq!(review["checked"]["later_replies"], 1);
}

#[test]
fn checking_a_saved_article_points_out_later_replies_without_sending_them() {
    let w = Workspace::new();
    pickup_mail(&w, "report", "Subject: Pickup", "Confirmed for 22 November");
    write_article(&w, FIRST, 0);
    pickup_mail(
        &w,
        "reply",
        "In-Reply-To: <report@test.invalid>",
        "Correction. 30 November.",
    );
    let sources = w.run(&["sources", "delivery"], "", 0);
    assert_eq!(
        sources["later_replies"],
        json!([{"key":"reply","revision":1}])
    );
    assert_eq!(sources["inputs"].as_array().unwrap().len(), 1);
    let (review, _, evidence) = simulate(
        &w,
        &["fact-check", "codex", "delivery", "--trace"],
        &["report"],
        "OK",
        0,
        None,
    );
    assert!(!evidence.contains("30 November") && !evidence.contains("reply"));
    assert_eq!(review["checked"]["status"], "no_issues");
    assert_eq!(review["checked"]["later_replies"], 1);
    assert!(
        review["warnings"]
            .to_string()
            .contains("outside this check")
    );
    assert_eq!(w.run(&["attention"], "", 0)["attention"], json!([]));
    let revised = "# Delivery\n\nMoved from 22 November [[report@1]] to 30 November [[reply@1]].";
    from_sources(&w, &["report", "reply"], revised, 0, None);
    assert!(w.run(&["sources", "delivery"], "", 0)["later_replies"].is_null());
    assert_eq!(w.run(&["sources", "delivery", "1"], "", 0), sources);
}

#[test]
fn memory_never_copies_model_guesses_or_changes_a_manual_note_or_project() {
    let w = Workspace::new();
    let name = "Memory · Vans";
    let args = ["chat", "codex"];
    let words = "My usual van is blue.";
    let candidate = || Some(json!({"topic":"Vans","words":words}));
    w.run(&["save", "Map", "0"], words, 0);
    let (private, _, denied) = exchange(
        &w,
        &["chat", "codex", "temporary"],
        &["Map"],
        "Fine.",
        0,
        None,
        (words, candidate()),
    );
    assert!(private["conversation"].is_null() && private.get("memory").is_none());
    assert!(denied.contains("error"));
    assert_eq!(w.run(&["chats"], "", 0)["conversations"], json!([]));
    w.run(&["project", "save", "Trip", "Map"], "", 0);
    for (command, question) in [
        (&args[..], "Which van was that?"),
        (&args, "It's false that My usual van is blue."),
        (&["chat", "codex", "project", "Trip"], words),
        (&["chat", "codex", "only", "Map"], words),
        (&["ask", "codex", "Map"], words),
    ] {
        let (reply, _, result) = exchange(
            &w,
            command,
            &["Map"],
            "Fine.",
            0,
            None,
            (question, candidate()),
        );
        assert!(result.contains("error"), "{result}");
        assert!(reply.get("memory").is_none());
    }
    exchange(
        &w,
        &args,
        &["Map"],
        "REROUTE",
        5,
        None,
        (words, candidate()),
    );
    assert_eq!(w.run(&["memory"], "", 0)["items"], json!([]));
    w.run(&["save", name, "0"], "My own writing", 0);
    let (reply, _, result) = exchange(&w, &args, &[name], "OK.", 0, None, (words, candidate()));
    assert!(reply.get("memory").is_none() && result.contains("error"));
    w.run(&["memory", "forget", name, "1"], "", 4);
    assert_eq!(w.run(&["read", name], "", 0)["text"], "My own writing");
}

#[test]
fn memory_requires_read_before_correction_and_preserves_a_racing_owner_edit() {
    let w = Workspace::new();
    let name = "Memory · Receipts";
    let args = ["chat", "codex"];
    w.run(&["save", "Map", "0"], "Office", 0);
    let ask = |key: &str, words: &str, late| {
        exchange(
            &w,
            &args,
            &[key],
            "OK.",
            0,
            late,
            (words, Some(json!({"topic":"Receipts","words":words}))),
        )
    };
    let first = "I file receipts on Monday.";
    let next = "I now file receipts on Friday.";
    ask("Map", first, None);
    assert_eq!(ask(name, first, None).0["memory"]["revision"], 1);
    assert!(ask("Map", next, None).2.contains("error"));
    let (reply, _, _) = ask(name, next, Some((name, "1")));
    assert!(reply.get("memory").is_none());
    assert!(reply["warnings"].to_string().contains("Memory changed"));
    assert!(ask(name, next, None).2.contains("error"));
    assert_eq!(w.run(&["read", name], "", 0)["text"], "Newer owner writing");
    assert_eq!(w.run(&["memory"], "", 0)["items"], json!([]));
}

#[test]
fn three_thousand_memories_add_at_most_four_topic_hints_and_no_bodies() {
    let w = Workspace::new();
    w.run(&["save", "Map", "0"], "Map", 0);
    let db = rusqlite::Connection::open(w.dir.path().join("brn2.sqlite3")).unwrap();
    db.execute_batch(
        "INSERT INTO conversations(scope,turns) VALUES('null','[]');
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<3000)
        INSERT INTO revisions SELECT 'Memory · Walk route '||i,1,'My private canary is '||i FROM n;
        INSERT INTO memory_sources SELECT key,1,1,1 FROM revisions WHERE key LIKE 'Memory · %';
        INSERT INTO revisions VALUES ('Atlas',1,printf('%020000d',1));
        INSERT INTO pdf_documents VALUES ('Atlas',1,NULL,30,1);
        INSERT INTO pinned_notes SELECT key FROM memory_sources LIMIT 12;",
    )
    .unwrap();
    let ask = |q| exchange(&w, &["chat", "codex"], &["Map"], "OK.", 0, None, (q, None)).1;
    let request = ask("Which walk route?");
    let request: Value = serde_json::from_str(&request).unwrap();
    let prompt = request["params"]["input"][0]["text"].as_str().unwrap();
    assert!(!prompt.contains("My private canary"));
    let (_, topics) = prompt.split_once("\"memory_topics\":").unwrap();
    assert_eq!(
        topics
            .split(']')
            .next()
            .unwrap()
            .matches("Memory ·")
            .count(),
        4
    );
    // Body-only clues still work through explicit search, never by loading
    // all remembered sentences into the opening request.
    assert!(!ask("What about the canary?").contains("memory_topics\\\":"));
}

#[test]
fn repeating_the_same_statement_or_changing_topic_case_does_not_create_twins() {
    let w = Workspace::new();
    w.run(&["save", "Map", "0"], "Local routes.", 0);
    let name = "Memory · Öised sõidud";
    let old = "Hilja õhtul võtan takso.";
    let new = "Hilja õhtul sõidan nüüd bussiga.";
    let tell = |topic: &str, words: &str, read: &str| {
        exchange(
            &w,
            &["chat", "codex"],
            &[read],
            "Selge.",
            0,
            None,
            (words, Some(json!({"topic":topic,"words":words}))),
        )
        .0
    };
    tell("Öised sõidud", old, "Map");
    tell("Hilised retked", old, "Map");
    assert_eq!(
        w.run(&["memory"], "", 0)["items"].as_array().unwrap().len(),
        1
    );
    let changed = tell("öised sõidud", new, name);
    assert_eq!(changed["memory"], json!({"key":name,"revision":2}));
    assert_eq!(
        w.run(&["memory"], "", 0)["items"].as_array().unwrap().len(),
        1
    );
}
