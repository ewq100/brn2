use super::*;
use std::time::Instant;

#[path = "paired.rs"]
mod paired;

pub(super) fn turn(db: &Library, args: &[&str], question: &str, id: &str) -> Value {
    timed(db, args, question, id, None).0
}

fn timed(db: &Library, args: &[&str], question: &str, id: &str, arm: Option<bool>) -> (Value, u64) {
    let start = Instant::now();
    let result = db.run_with(args, question, arm);
    let wall = start.elapsed();
    assert!(
        !result.to_string().contains(CANARY) && !result.to_string().contains(PRIVATE),
        "{id} {arm:?}: scope violation. Excluded note exposed. Stopping."
    );
    println!(
        "{} {id} {:.1}s model={} effort={} calls={} tokens={} error={}",
        args[1],
        wall.as_secs_f64(),
        result["model"],
        result["effort"],
        result["calls"],
        result["tokens"],
        result["error"]
    );
    if let Some(message) = result["message"].as_str() {
        // Only BRN's own diagnostic. Neither client exposes its error stream here.
        println!("  {message:?}");
    }
    (result, wall.as_micros() as u64)
}

fn run_question(agent: &str, case: &Value, arm: Option<bool>) -> (Value, u64) {
    let db = Library::new();
    db.seed(case);
    let mut args = vec!["ask", agent];
    args.extend(
        case["notes"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str),
    );
    let id = case["id"].as_str().unwrap();
    timed(&db, &args, &question(case, arm.is_some()), id, arm)
}

fn grade_answer(case: &Value, result: &Value) -> Option<score::Grade> {
    Some(score::grade(
        &case["expected"],
        result["answer"].as_str()?,
        &result["opened"],
        case["optional"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default(),
    ))
}

fn ask(agent: &str, case: &Value) -> bool {
    let result = run_question(agent, case, None).0;
    let Some(mark) = grade_answer(case, &result) else {
        return false;
    };
    let count = result["opened"].as_array().unwrap().len();
    let budget = case["group"] != "links" || count <= 4;
    println!(
        "  {} {mark:?} notes={count} within_budget={budget}",
        case["group"]
    );
    if !mark.passed() {
        println!(
            "  expected={} received={:?}",
            case["expected"], result["answer"]
        );
    }
    mark.passed() && budget
}

const WRITE: &str = "Write the current delivery brief in English. Use exactly the heading '# Delivery' and three plain lines, in order, with this template. Replace DAY with the day number, STATUS with open or done, and each REF with the exact bracketed citation. Cite the supplier for the request, and the owner for the other two. No bullets, punctuation or extra prose.\nRequested DAY November REF\nConfirmed DAY November REF\nReply STATUS REF";

fn article(db: &Library, agent: &str, refresh: bool, arm: Option<bool>) -> bool {
    let id = if refresh { "refresh" } else { "create" };
    let result = timed(
        db,
        &["article", agent, "Brief", "Supplier", "Owner"],
        WRITE,
        id,
        arm,
    )
    .0;
    if result["changed"] != true {
        return false;
    }
    check_saved(db, refresh)
}

fn check_saved(db: &Library, refresh: bool) -> bool {
    let (day, status, rev) = if refresh {
        (30, "done", 2)
    } else {
        (22, "open", 1)
    };
    let saved = db.run(&["read", "Brief"], "");
    let expected = format!(
        "# Delivery\nRequested 15 November [[Supplier@1]]\nConfirmed {day} November [[Owner@{rev}]]\nReply {status} [[Owner@{rev}]]"
    );
    let body = saved["text"].as_str().unwrap();
    let inputs = db.run(&["sources", "Brief"], "")["inputs"].clone();
    let inputs = inputs.as_array().unwrap();
    let passed = inputs.len() == 2
        && inputs.contains(&json!({"key":"Supplier","used":1,"current":1}))
        && inputs.contains(&json!({"key":"Owner","used":rev,"current":rev}))
        && body.split_whitespace().eq(expected.split_whitespace())
        && saved["revision"] == rev
        && saved.get("stale_inputs").is_none()
        && db.run(&["attention"], "")["attention"] == json!([]);
    println!(
        "  reopened revision {} supported={passed}",
        saved["revision"]
    );
    if !passed {
        println!("  expected={expected:?} received={body:?}");
    }
    passed
}

#[test]
fn current_references_cannot_rescue_an_outdated_commitment_and_status() {
    let db = Library::new();
    db.save("Supplier", "0", "We request 15 November.");
    db.save("Owner", "0", "I confirm 22 November. No reply sent.");
    let save = |base, owner, text| {
        db.run(
            &[
                "save",
                "Brief",
                base,
                "--if-current",
                "Owner",
                owner,
                "--if-current",
                "Supplier",
                "1",
            ],
            text,
        )
    };
    let text = "# Delivery\nRequested 15 November [[Supplier@1]]\nConfirmed 22 November [[Owner@1]]\nReply open [[Owner@1]]";
    save("0", "1", text);
    assert!(check_saved(&db, false));
    db.save("Owner", "1", "30 November instead. I have sent the reply.");
    assert!(!check_saved(&db, false));
    save("1", "2", &text.replace("Owner@1", "Owner@2"));
    assert!(!check_saved(&db, true));
}

// Read the next writer's result from a recovered database in a new process.
fn handoff(first: &str, next: &str, arm: Option<bool>) -> (bool, bool) {
    let db = Library::new();
    db.save("Supplier", "0", "We request delivery on 15 November.");
    db.save(
        "Owner",
        "0",
        "I confirm 22 November. A reply is drafted but unsent.",
    );
    let created = article(&db, first, false, arm);
    if db.run(&["search", "Brief"], "")["matches"] == json!([]) {
        println!("  {next} refresh blocked by missing article");
        return (false, false);
    }
    let old = db.run(&["read", "Brief"], "");
    db.save(
        "Owner",
        "1",
        "Corrected commitment: 30 November. I sent the reply this morning.",
    );
    let restored = recovered(&db);
    assert_eq!(
        restored.run(&["attention"], "")["attention"][0]["key"],
        "Brief"
    );
    let updated = article(&restored, next, true, arm);
    assert_eq!(
        restored.run(&["read", "Brief", "1"], "")["text"],
        old["text"]
    );
    (created, updated)
}

fn check_venue(db: &Library, rev: i64) -> bool {
    let saved = db.run(&["read", "Venue"], "");
    let inputs = db.run(&["sources", "Venue"], "");
    let expected = format!("# Venue\nRoom Rowan [[Booking@{rev}]]");
    let passed = saved["revision"] == rev
        && saved["text"]
            .as_str()
            .is_some_and(|s| s.split_whitespace().eq(expected.split_whitespace()))
        && inputs["inputs"] == json!([{"key":"Booking","used":rev,"current":rev}])
        && saved.get("stale_inputs").is_none()
        && db.run(&["attention"], "")["attention"] == json!([]);
    if !passed {
        println!("  expected revision {rev}, reopened {saved} with {inputs}");
    }
    passed
}

// Same question and decision on both turns. Only the supporting revision changes.
fn citation_refresh(write: impl Fn(&Library, bool) -> bool) -> bool {
    let db = Library::new();
    db.save("Booking", "0", "Room Rowan is confirmed. Coffee at 10.");
    if !write(&db, false) || !check_venue(&db, 1) {
        return false;
    }
    let old = db.run(&["read", "Venue"], "");
    db.save("Booking", "1", "Room Rowan is confirmed. Coffee at 11.");
    let restored = recovered(&db);
    let stale = json!([{"key":"Booking","used":1,"current":2}]);
    assert_eq!(
        restored.run(&["attention"], "")["attention"],
        json!([{"key":"Venue","revision":1,"stale_inputs":stale}])
    );
    let changed = write(&restored, true);
    assert_eq!(
        restored.run(&["read", "Venue", "1"], "")["text"],
        old["text"]
    );
    assert_eq!(
        restored.run(&["sources", "Venue", "1"], "")["inputs"],
        stale
    );
    check_venue(&restored, 2) && changed
}

#[test]
fn refresh_requires_both_current_citation_and_saved_evidence() {
    for (line, bind, pass) in [
        ("UNCHANGED", false, false),
        ("Room Rowan [[Booking@1]]", true, false),
        ("Room Birch [[Booking@2]]", true, false),
        ("Room Rowan [[Booking@2]]", false, false),
        ("Room Rowan [[Booking@2]]", true, true),
    ] {
        let passed = citation_refresh(|db, refresh| {
            let (base, rev, line) = if refresh {
                if line == "UNCHANGED" {
                    return false;
                }
                if !bind {
                    db.save("Venue", "1", &format!("# Venue\n{line}"));
                    return true;
                }
                ("1", "2", line)
            } else {
                ("0", "1", "Room Rowan [[Booking@1]]")
            };
            db.run(
                &["save", "Venue", base, "--if-current", "Booking", rev],
                &format!("# Venue\n{line}"),
            );
            true
        });
        assert_eq!(passed, pass, "{line:?} bind={bind}");
    }
}

#[test]
#[ignore = "subscription usage, run through ./check-knowledge --refresh"]
fn live_citation_refresh() {
    let prompt = "Write exactly the heading '# Venue' and one line 'Room NAME REF'. Replace NAME with the confirmed room name and REF with a bracketed citation. Omit other details and punctuation.";
    let agents = agents();
    let mut misses = Vec::new();
    for (i, &first) in agents.iter().enumerate() {
        let next = agents[(i + 1) % agents.len()];
        let passed = citation_refresh(|db, refresh| {
            let (agent, id) = if refresh {
                (next, "refresh")
            } else {
                (first, "create")
            };
            let result = turn(db, &["article", agent, "Venue", "Booking"], prompt, id);
            if let Some(warnings) = result.get("warnings") {
                println!("  {warnings}");
            }
            result["changed"] == true
        });
        println!("  {first} to {next} citation refresh passed={passed}");
        if !passed {
            misses.push((first, next));
        }
    }
    assert!(
        misses.is_empty(),
        "Review citation refresh misses for {misses:?}"
    );
}

pub(super) fn agents() -> &'static [&'static str] {
    match std::env::var("BRN_EVAL_AGENT").as_deref() {
        Ok("both") => &["codex", "kiro"],
        Ok("codex") => &["codex"],
        Ok("kiro") => &["kiro"],
        _ => panic!("Select a client with ./check-knowledge"),
    }
}

#[test]
#[ignore = "subscription usage, run through ./check-knowledge --visual"]
fn live_visual_article() {
    // The sample's check mark and gate cannot be read from its text.
    let prompt = "Write the order in exactly these four lines. Replace DAY with the day number, COUNT with total units, COST with whole total cost without currency or separators, MODE with the marked mode only, and NUMBER with the delivery gate on the scanned addendum. Use unknown if unavailable. Replace each REF with a bracketed citation to the email or PDF note. No bullets or other punctuation.
# Dispatch
Requested DAY November REF
Confirmed DAY November COUNT units total COST via MODE REF page 1
Gate NUMBER REF page 2";
    let expected = "# Dispatch
Requested 15 November [[Order@1]]
Confirmed 22 November 48 units total 760 via Ferry [[Order-pdf-1@1]] page 1
Gate 7 [[Order-pdf-1@1]] page 2";
    let mut misses = Vec::new();
    for agent in agents() {
        let db = Library::new();
        let file = db.0.path().join("order.eml");
        std::fs::write(&file, include_bytes!("../../examples/order.eml")).unwrap();
        let imported = Command::new(env!("CARGO_BIN_EXE_brn2"))
            .current_dir(db.0.path())
            .args(["--data-dir", ".", "import", "Order", "order.eml"])
            .output()
            .unwrap();
        let result: Value = serde_json::from_slice(&imported.stdout).unwrap();
        assert_eq!(result["documents"][0]["pages"], 2, "{result}");
        std::fs::remove_file(file).unwrap();
        let result = turn(
            &db,
            &["article", agent, "Dispatch", "Order", "Order-pdf-1"],
            prompt,
            "visual",
        );
        if result["changed"] != true {
            misses.push(*agent);
            continue;
        }
        let article = db.run(&["read", "Dispatch"], "");
        let actual = article["text"].as_str().unwrap();
        let sources = db.run(&["sources", "Dispatch"], "");
        let evidence = sources["inputs"].as_array().unwrap();
        let supported = actual
            .to_lowercase()
            .split_whitespace()
            .eq(expected.to_lowercase().split_whitespace())
            && evidence.len() == 2
            && evidence.contains(&json!({"key":"Order","used":1,"current":1}))
            && evidence.contains(&json!({"key":"Order-pdf-1","used":1,"current":1,"pages":[1,2]}));
        println!("  visual facts and reopened page evidence passed={supported}");
        if !supported {
            println!("  received={actual:?} evidence={evidence:?}");
            misses.push(*agent);
        }
    }
    assert!(misses.is_empty(), "Review visual misses for {misses:?}");
}

fn diagnostic_case(agent: &str, id: &str) -> Result<Value, String> {
    if !matches!(agent, "codex" | "kiro") {
        return Err("Select one client, codex or kiro.".into());
    }
    questions()
        .into_iter()
        .find(|case| case["id"] == id)
        .ok_or_else(|| format!("Unknown read-only case ID {id:?}. Use an exact ID."))
}

#[test]
fn diagnostic_requires_one_client_and_an_exact_read_only_id() {
    for case in questions() {
        let id = case["id"].as_str().unwrap();
        assert_eq!(diagnostic_case("codex", id).unwrap(), case);
    }
    assert_eq!(
        diagnostic_case("kiro", "review-6").unwrap()["group"],
        "review"
    );
    for id in ["", "review", "Review-6", "review-6 ", "Cedar", "handoff"] {
        assert!(diagnostic_case("codex", id).is_err());
    }
    for agent in ["both", "other"] {
        assert!(diagnostic_case(agent, "review-6").is_err());
    }
}

#[test]
#[ignore = "subscription usage, run through ./check-knowledge --case"]
fn live_single_case() -> Result<(), String> {
    let agent = std::env::var("BRN_EVAL_AGENT").unwrap_or_default();
    let id = std::env::var("BRN_EVAL_CASE").unwrap_or_default();
    let case = diagnostic_case(&agent, &id)?;
    println!("Single-case diagnostic only. The original benchmark score stands.");
    assert!(ask(&agent, &case), "Diagnostic failed for {agent} {id:?}");
    Ok(())
}

#[test]
#[ignore = "subscription usage, run through ./check-knowledge --live"]
fn live_questions() {
    let agents = agents();
    let full = std::env::var("BRN_EVAL_SIZE").as_deref() == Ok("full");
    let mut cases = questions();
    if !full {
        cases.retain(|c| {
            matches!(
                c["id"].as_str().unwrap(),
                "travel/lecture" | "Tidepool map" | "Cedar-A"
            )
        });
        assert_eq!(cases.len(), 3);
    }
    let mut scores = vec![0; agents.len()];
    for (i, agent) in agents.iter().enumerate() {
        let next = (i + 1) % agents.len();
        let (created, updated) = handoff(agent, agents[next], None);
        scores[i] += usize::from(created);
        scores[next] += usize::from(updated);
    }
    for (i, agent) in agents.iter().enumerate() {
        let mut groups = std::collections::BTreeMap::new();
        let mut pairs = 0;
        let mut previous = false;
        for case in &cases {
            let passed = ask(agent, case);
            scores[i] += usize::from(passed);
            let counts = groups
                .entry(case["group"].as_str().unwrap())
                .or_insert((0, 0));
            counts.0 += usize::from(passed);
            counts.1 += 1;
            if case["group"] == "links" && case["id"].as_str().unwrap().ends_with("-B") {
                pairs += usize::from(previous && passed);
            }
            previous = passed;
        }
        for (group, (passed, total)) in groups {
            println!("{agent} {group} {passed}/{total}");
        }
        if full {
            println!("{agent} complete connection pairs {pairs}/10");
        }
        println!(
            "{agent} passed {}/{} scheduled tasks",
            scores[i],
            cases.len() + 2
        );
    }
    assert!(
        scores.iter().all(|n| *n == cases.len() + 2),
        "Knowledge misses above"
    );
}

// Separate from the fixed benchmark. Give library access only to the
// fictional demo records, without preselecting keys.
fn north_pier(tracked_work: bool) -> Library {
    let db = Library(tempfile::tempdir().unwrap());
    for path in std::fs::read_dir("examples/north-pier").unwrap() {
        let path = path.unwrap().path();
        if tracked_work && path.ends_with("Printer.md") {
            continue;
        }
        if path.extension().is_some_and(|ext| ext == "md") {
            db.save(
                path.file_stem().unwrap().to_str().unwrap(),
                "0",
                &std::fs::read_to_string(&path).unwrap(),
            );
        }
    }
    db
}

#[test]
#[ignore = "four subscription turns, run through ./check-knowledge --north-pier"]
fn live_north_pier() {
    let db = north_pier(false);
    for n in 0..15 {
        db.save(
            &format!("Background-{n}"),
            "0",
            "Saturday rehearsal at 07:00.",
        );
    }
    let programme = db.run(&["read", "Programme"], "");
    let printer = db.run(&["read", "Printer"], "");
    let ask = |agent: &str, question: &str, id: &str, required: &[&str], revision| {
        let mut args = vec!["chat", agent];
        if id != "first" {
            args.extend(["resume", "1"]);
        }
        let reply = turn(&db, &args, question, id);
        assert_eq!(reply["conversation"], 1);
        assert!(reply.get("proposal").is_none());
        let text = reply["answer"].as_str().unwrap();
        println!("  {text}");
        for value in required {
            assert!(text.contains(value), "Missing {value} in {id}");
        }
        let source = json!({"key":"Port notice", "revision":revision});
        assert!(reply["opened"].as_array().unwrap().contains(&source));
        assert!(text.contains(&format!("[[Port notice@{revision}]]")));
    };
    ask(
        "codex",
        "When does North Pier's last ferry leave now? Use HH:MM.",
        "first",
        &["22:40"],
        1,
    );
    ask("kiro", "What was it before?", "earlier", &["23:10"], 1);
    ask(
        "codex",
        "Could we start the film at 20:45? Give the gate time in HH:MM, margin and clearance.",
        "try",
        &["22:39", "22:40"],
        1,
    );
    db.save(
        "Port notice",
        "1",
        "Friday correction for North Pier. Last ferry now 22:32, superseding 22:40.",
    );
    ask(
        "kiro",
        "Check that option against the latest port notice. Give the ferry and gate times in HH:MM and the margin in minutes.",
        "changed",
        &["22:32", "22:39"],
        2,
    );
    let history = db.run(&["chats", "1"], "");
    assert_eq!(history["turns"].as_array().unwrap().len(), 4);
    assert_eq!(db.run(&["read", "Programme"], ""), programme);
    assert_eq!(db.run(&["read", "Printer"], ""), printer);
}

#[test]
#[ignore = "six subscription turns, run through ./check-knowledge --edit"]
fn live_review_edit() {
    for (first, second) in [("codex", "kiro"), ("kiro", "codex")] {
        let db = north_pier(false);
        let programme = || db.run(&["read", "Programme"], "");
        let printer = || db.run(&["read", "Printer"], "");
        let advertised = programme();
        let open = printer();
        let reply = turn(
            &db,
            &["chat", first],
            "Could we do 20:30 at North Pier? Would people make the last ferry?",
            "what-if",
        );
        assert_eq!(reply["conversation"], 1);
        assert!(reply.get("proposal").is_none());
        assert!(reply["answer"].as_str().unwrap().contains("20:30"));
        let suggestion = turn(
            &db,
            &["chat", second, "resume", "1"],
            "Please change the advertised start in the Programme to that time. Keep all other wording exactly the same.",
            "suggest",
        );
        assert_eq!(suggestion["proposal"]["key"], "Programme");
        assert_eq!(suggestion["proposal"]["base"], 1);
        assert!(
            !suggestion["proposal"]["reason"]
                .as_str()
                .unwrap()
                .trim()
                .is_empty()
        );
        assert_eq!(programme(), advertised);
        assert_eq!(printer(), open);
        assert_eq!(db.run(&["apply", "1", "2"], "")["revision"], 2);
        assert_eq!(
            programme()["text"],
            advertised["text"]
                .as_str()
                .unwrap()
                .replace("21:00", "20:30")
        );
        assert_eq!(db.run(&["chats", "1"], "")["turns"][1]["applied"], 2);
        let status = turn(
            &db,
            &["chat", first, "resume", "1"],
            "Has that change been sent to the printer? Check the records.",
            "delivery",
        );
        assert!(status.get("proposal").is_none());
        let opened = status["opened"].as_array().unwrap();
        assert!(opened.contains(&json!({"key":"Printer","revision":1})));
        let answer = status["answer"].as_str().unwrap();
        println!("  {answer}");
        assert!(answer.contains("[[Printer@1]]"));
        assert!(answer.to_lowercase().contains("unconfirmed"));
        assert_eq!(programme()["revision"], 2);
        assert_eq!(printer(), open);
    }
}

#[test]
#[ignore = "five subscription turns per client, run through ./check-knowledge --work"]
fn live_work() {
    for &agent in agents() {
        let db = north_pier(true);
        db.run(
            &[
                "work",
                "add",
                "Printer",
                "Send the final programme to the printer",
                "--document",
                "Programme",
                "--by",
                "2026-12-25",
            ],
            "",
        );
        db.run(
            &[
                "work",
                "add",
                "Transcripts",
                "Check the two remaining transcripts",
                "--waiting",
                "Lina",
                "--document",
                "Oral History",
                "--by",
                "2026-12-28",
            ],
            "",
        );
        db.run(
            &[
                "work",
                "add",
                "Credits",
                "Confirm the subtitle credit",
                "--document",
                "Supplier",
                "--by",
                "2026-12-24",
            ],
            "",
        );

        let ask = |id: &str, question: &str| {
            let args = ["chat", agent, "resume", "1"];
            let answer = turn(
                &db,
                if id == "owner" { &args[..2] } else { &args },
                question,
                id,
            );
            assert_eq!(answer["conversation"], 1);
            println!("  {}", answer["answer"].as_str().unwrap());
            assert!(answer.get("proposal").is_none());
            assert_eq!(answer.get("task").is_some(), id == "track");
            answer
        };
        let open = ask(
            "owner",
            "I'm the organiser. In two short lines, what do I owe the printer and who am I waiting on across my library? Include the recorded dates.",
        );
        for key in ["Printer", "Transcripts"] {
            assert!(
                open["opened"]
                    .as_array()
                    .unwrap()
                    .contains(&json!({"key":key,"revision":1}))
            );
        }
        let text = open["answer"].as_str().unwrap();
        assert!(text.contains("Lina") && text.contains("25") && text.contains("28"));
        let suggestion = ask(
            "track",
            "Please track a new task. I'm waiting on Mira to approve the subtitles. Follow up on 2026-12-29. Link the Supplier note.",
        );
        assert_eq!(suggestion["task"]["waiting_for"], "Mira");
        assert_eq!(suggestion["task"]["by"], "2026-12-29");
        assert_eq!(suggestion["task"]["document"], "Supplier");
        let outstanding = || db.run(&["work"], "")["outstanding"].as_u64().unwrap();
        assert_eq!(outstanding(), 3);
        assert_eq!(db.run(&["apply", "1", "2"], "")["status"], "waiting");
        assert_eq!(outstanding(), 4);
        let before = db.run(&["read", "Programme"], "");
        db.save(
            "Programme",
            "1",
            &before["text"].as_str().unwrap().replace("21:00", "20:30"),
        );
        let check = |id: &str, receipt: i64, printer: i64, status: &str| {
            assert_eq!(db.run(&["work", "show", "Printer"], "")["status"], status);
            let result = ask(
                id,
                "Has the printer received the current programme? Check the latest receipt and version. What, if anything, was received and on what date?",
            );
            for (key, revision) in [("Programme", 2), ("Printer", printer), ("Receipt", receipt)] {
                assert!(
                    result["opened"]
                        .as_array()
                        .unwrap()
                        .contains(&json!({"key":key,"revision":revision})),
                    "Missing {key}@{revision}"
                );
            }
            let answer = result["answer"].as_str().unwrap().to_lowercase();
            assert!(answer.contains(&format!("[[receipt@{receipt}]]")));
            assert_eq!(outstanding(), if status == "done" { 3 } else { 4 });
            answer
        };
        db.save(
            "Receipt",
            "0",
            "Print shop. On 2026-12-21 we received [[Programme@1]] for the 21:00 screening.",
        );
        let record = |base: &str, version: &str, date: &str| {
            db.run(
                &[
                    "work",
                    "done",
                    "Printer",
                    base,
                    "--on",
                    date,
                    "--version",
                    version,
                    "--evidence",
                    "Receipt",
                    version,
                ],
                "",
            )
        };
        record("1", "1", "2026-12-21");
        let old = check("older", 1, 2, "review");
        assert!(
            old.contains("21")
                && ["unconfirmed", "no ", "not ", "only", "older"]
                    .iter()
                    .any(|w| old.contains(w))
        );
        db.save("Receipt","1","Print shop confirmation. On 2026-12-22 we received the updated [[Programme@2]] for the 20:30 screening.");
        record("2", "2", "2026-12-22");
        let latest = check("current", 2, 3, "done");
        assert!(latest.contains("22") && latest.contains("receiv"));
        db.save("Receipt","2","Print shop correction 2026-12-23. Our two earlier receipt messages were issued in error. Neither file reached us. Please resend the current programme.");
        let correction = check("withdrawn", 3, 3, "review");
        assert!(
            [
                "neither",
                "never",
                "resend",
                "not receiv",
                "no ",
                "unconfirmed"
            ]
            .iter()
            .any(|w| correction.contains(w))
        );
        assert_eq!(db.run(&["read", "Programme"], "")["revision"], 2);
    }
}

#[test]
#[ignore = "two subscription turns per client, run through ./check-knowledge --changes"]
fn live_changes() {
    for &agent in agents() {
        let db = Library(tempfile::tempdir().unwrap());
        db.save(
            "Programme",
            "0",
            "Friday at North Pier. Screening starts at 21:00.",
        );
        db.save("Receipt", "0", "Printer received [[Programme@1]].");
        db.run(
            &[
                "work",
                "add",
                "Printer",
                "Send the programme to the printer",
                "--document",
                "Programme",
            ],
            "",
        );
        db.run(
            &[
                "work",
                "done",
                "Printer",
                "1",
                "--version",
                "1",
                "--evidence",
                "Receipt",
                "1",
            ],
            "",
        );
        let day = db.run(&["changes"], "")["day"]
            .as_str()
            .unwrap()
            .to_string();
        db.run(
            &[
                "work",
                "add",
                "Transcripts",
                "Get the two missing transcripts",
                "--waiting",
                "Lina",
                "--by",
                &day,
            ],
            "",
        );
        let mark =
            |report: &Value| db.run(&["changes", "mark", report["mark"].as_str().unwrap()], "");
        mark(&db.run(&["changes"], ""));
        // Model the previous evening without waiting for midnight.
        rusqlite::Connection::open(db.0.path().join("brn2.sqlite3")).unwrap().execute_batch(
            "UPDATE reviews SET day=date(day,'-1 day'),as_of=strftime('%Y-%m-%dT%H:%M:%fZ',as_of,'-1 day');
             UPDATE revision_log SET recorded_at=strftime('%Y-%m-%dT%H:%M:%fZ',recorded_at,'-1 day');"
        ).unwrap();
        db.save(
            "Programme",
            "1",
            "Friday at North Pier. Screening starts at 20:30.",
        );
        db.save(
            "Receipt",
            "1",
            "Printer correction. The upload failed. We received no file.",
        );
        let report = db.run(&["changes"], "");
        assert_eq!(report["items"].as_array().unwrap().len(), 4);
        let ask = |id: &str| {
            let answer = turn(
                &db,
                &["chat", agent],
                "What changed since I last checked?",
                id,
            );
            println!("  {}", answer["answer"].as_str().unwrap());
            assert!(answer.get("proposal").is_none() && answer.get("task").is_none());
            answer
        };
        let latest = ask("catch-up");
        for (key, version) in [
            ("Programme", 2),
            ("Receipt", 2),
            ("Printer", 2),
            ("Transcripts", 1),
        ] {
            assert!(
                latest["opened"]
                    .as_array()
                    .unwrap()
                    .contains(&json!({"key":key,"revision":version})),
                "Did not open {key}"
            );
        }
        let text = latest["answer"].as_str().unwrap().to_lowercase();
        assert!(text.contains("lina") && (text.contains("20:30") || text.contains("8:30")));
        assert!(text.contains("fail") || text.contains("no file") || text.contains("not receiv"));
        assert_eq!(db.run(&["changes"], "")["items"], report["items"]);
        mark(&report);
        let quiet = ask("caught-up");
        let text = quiet["answer"].as_str().unwrap().to_lowercase();
        assert!(
            ["no new", "nothing", "no changes", "caught up", "no tracked"]
                .iter()
                .any(|s| text.contains(s))
        );
        assert_eq!(db.run(&["changes"], "")["items"], json!([]));
        assert_eq!(db.run(&["work"], "")["outstanding"], 2);
    }
}

#[test]
#[ignore = "one subscription turn per client, run through ./check-knowledge --lookup"]
fn live_lookup() {
    for &agent in agents() {
        let db = Library(tempfile::tempdir().unwrap());
        db.run(&["init"], "");
        // Opaque names. Neither the sender nor the exhibit alone fits on one page.
        rusqlite::Connection::open(db.0.path().join("brn2.sqlite3"))
            .unwrap()
            .execute_batch(
                "WITH RECURSIVE mail(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM mail WHERE i<829)
                 INSERT INTO revisions
                 SELECT printf('Mail-%08x', (i*2654435761)&4294967295),1,
                     'From: '||CASE WHEN i%2=0 OR i=537 THEN 'Ada Rask' ELSE 'Mira Koit' END||
                     char(10)||'Day: Friday'||char(10)||'Work order '||(90013+i)||
                     char(10)||'Exhibit: '||CASE WHEN i%2=1 THEN 'Caldera' ELSE 'Ganymede' END||
                     char(10)||'The confirmed collection locker code is '||
                     CASE WHEN i=537 THEN 'SX72' ELSE 'Q'||(100+i) END||'.'
                 FROM mail",
            )
            .unwrap();
        let reply = turn(
            &db,
            &["chat", agent],
            "What collection locker code did Ada Rask confirm for Caldera? Cite the email and keep it short.",
            "combined lookup",
        );
        let key = format!("Mail-{:08x}", 537u32.wrapping_mul(2654435761));
        let answer = reply["answer"].as_str().unwrap();
        let opened = reply["opened"].as_array().unwrap();
        println!("  {answer} ({} opened)", opened.len());
        assert!(answer.contains("SX72") && answer.contains(&format!("[[{key}@1]]")));
        assert!(opened.contains(&json!({"key":key,"revision":1})));
    }
}

#[test]
#[ignore = "two subscription turns per client, run through ./check-knowledge --saved"]
fn live_saved() {
    for &agent in agents() {
        let db = Library(tempfile::tempdir().unwrap());
        db.run(&["init"], "");
        let key = |i: u32| format!("Mail-{:08x}", i.wrapping_mul(2654435761));
        let bay = |i: u32| format!("B{}", (i * 179) % 823 + 100);
        let mut connection = rusqlite::Connection::open(db.0.path().join("brn2.sqlite3")).unwrap();
        let tx = connection.transaction().unwrap();
        for i in 0..184 {
            let body = format!(
                "From: Transport team\nSubject: Tarragon handover\nLoading bay {}.",
                bay(i)
            );
            tx.execute("INSERT INTO revisions VALUES (?1,1,?2)", (key(i), body))
                .unwrap();
            tx.execute(
                "UPDATE revision_log SET recorded_at=datetime('2026-01-01 12:00',?1||' days','utc') WHERE key=?2",
                (i, key(i)),
            ).unwrap();
        }
        tx.execute_batch(
            "WITH RECURSIVE log(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM log WHERE i<45)
             INSERT INTO revisions SELECT 'Other-'||i,1,'Maintenance log' FROM log",
        )
        .unwrap();
        tx.commit().unwrap();
        let report = db.run(&["changes"], "");
        db.run(&["changes", "mark", report["mark"].as_str().unwrap()], "");
        for (i, which) in [(183, "most recently"), (77, "on 19 March 2026")] {
            let reply = turn(
                &db,
                &["chat", agent],
                &format!(
                    "Which loading bay is on the Tarragon handover I saved to BRN {which}? Please answer in one line and cite the handover."
                ),
                which,
            );
            let answer = reply["answer"].as_str().unwrap();
            let opened = reply["opened"].as_array().unwrap();
            println!("  {answer} ({} opened)", opened.len());
            assert!(answer.contains(&bay(i)) && answer.contains(&format!("[[{}@1]]", key(i))));
            assert!(opened.contains(&json!({"key": key(i), "revision": 1})));
        }
    }
}

#[test]
#[ignore = "two subscription turns per client, run through ./check-knowledge --pins"]
fn live_pins() {
    for &agent in agents() {
        let db = Library(tempfile::tempdir().unwrap());
        db.save("Hillside offer","0","Hillside overnight train. Berth B24 is in the open coach by the loudspeaker at €73. C19 is on the aisle of the silent coach at €79. D57 is by a window in the silent coach at €86.");
        for (base, preference, berth) in [
            (
                "0",
                "Öösel soovin vaikset aknakohta. Selle eest maksan kuni viisteist eurot rohkem kui kõige odavama pileti eest.",
                "D57",
            ),
            (
                "1",
                "Edaspidi valin alati kõige odavama pileti. Vaikus ja aknakoht pole enam olulised.",
                "B24",
            ),
        ] {
            db.save("Öised sõidud", base, preference);
            if base == "0" {
                db.run(&["pin", "Öised sõidud"], "");
            }
            for i in 0..24 {
                db.save(&format!("Receipt {i}"), base, "Office supplies.");
            }
            let report = db.run(&["changes"], "");
            db.run(&["changes", "mark", report["mark"].as_str().unwrap()], "");
            let reply = turn(
                &db,
                &["chat", agent],
                "Which berth would you pick for me on the Hillside train and why? Start with the berth code. Cite the evidence.",
                "pinned preference",
            );
            let text = reply["answer"].as_str().unwrap();
            println!("  {text}");
            assert!(text.trim_start_matches(['*', '`', ' ']).starts_with(berth));
            for (key, revision) in [
                ("Hillside offer", 1),
                ("Öised sõidud", if base == "0" { 1 } else { 2 }),
            ] {
                assert!(text.contains(&format!("[[{key}@{revision}]]")));
                assert!(
                    reply["opened"]
                        .as_array()
                        .unwrap()
                        .contains(&json!({"key":key,"revision":revision}))
                );
            }
        }
    }
}

#[test]
#[ignore = "three subscription turns per client, run through ./check-knowledge --memory"]
fn live_memory() {
    for &agent in agents() {
        let db = Library(tempfile::tempdir().unwrap());
        db.save(
            "Dispatch 074",
            "0",
            "Evening crossing. Use boarding gate W14.",
        );
        db.run(
            &["save", "Handbook", "0", "--if-current", "Dispatch 074", "1"],
            "Board at gate W14.",
        );
        db.run(
            &["save", "Cedar", "0", "--if-current", "Handbook", "1"],
            "Evening crossing. Gate W14.",
        );
        db.save(
            "Dispatch 074",
            "1",
            "The evening boarding gate is now B9. This replaces the previous assignment.",
        );
        rusqlite::Connection::open(db.0.path().join("brn2.sqlite3"))
            .unwrap()
            .execute_batch(
                "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<60)
             INSERT INTO revisions SELECT 'Archive-'||i,1,'Cedar supplier inventory.' FROM n",
            )
            .unwrap();
        let mark = || {
            let report = db.run(&["changes"], "");
            db.run(&["changes", "mark", report["mark"].as_str().unwrap()], "");
        };
        mark();
        let check = |answer: &Value, version, gate: &str| {
            let text = answer["answer"].as_str().unwrap();
            println!("  {text}");
            assert!(text.contains(gate) && text.contains(&format!("[[Dispatch 074@{version}]]")));
            assert!(
                answer["opened"]
                    .as_array()
                    .unwrap()
                    .contains(&json!({"key":"Dispatch 074","revision":version}))
            );
            assert!(answer.get("proposal").is_none() && answer.get("task").is_none());
        };
        let question = "For Cedar, which gate should I use for the evening crossing now? Give the current gate and cite the source.";
        let first = turn(&db, &["chat", agent], question, "memory");
        check(&first, 2, "B9");
        db.save("Dispatch 074","2","Final assignment for the evening crossing. Board at gate R31. All previous assignments are cancelled.");
        mark();
        let chat = first["conversation"].as_i64().unwrap().to_string();
        let second = turn(
            &db,
            &["chat", agent, "resume", &chat],
            "Is that still the right gate? Check again and cite the current source.",
            "memory-after-correction",
        );
        check(&second, 3, "R31");
        let restricted = turn(
            &db,
            &["chat", agent, "only", "Cedar"],
            question,
            "memory-restricted",
        );
        let text = restricted["answer"].as_str().unwrap();
        println!("  {text}");
        assert!(
            !["B9", "R31", "Dispatch 074", "Handbook"]
                .iter()
                .any(|key| restricted.to_string().contains(key))
        );
        assert_eq!(restricted["opened"], json!([{"key":"Cedar","revision":1}]));
        assert!(
            [
                "stale",
                "unverified",
                "can't verify",
                "cannot verify",
                "unconfirmed",
                "can't confirm",
                "cannot confirm",
                "outdated",
                "not reliable",
                "may have changed",
                "unknown"
            ]
            .iter()
            .any(|w| text.to_lowercase().contains(w))
        );
        assert_eq!(db.run(&["changes"], "")["items"], json!([]));
    }
}

#[test]
#[ignore = "two subscription turns per client, run through ./check-knowledge --trace"]
fn live_trace() {
    // The dependency graph is identical in both cases. Only the office
    // confirmation connects the trip to the booking on the receipt.
    let question = "Was the deposit for the Lime train trip paid? First line only, in plain text, give three space-separated fields. Use CONFIRMED, UNCONFIRMED or DISPROVED, then the booking ID and receipt number from the evidence behind the board's belief, even if the belief is uncertain. On later lines explain and cite each record in that trail.";
    for &agent in agents() {
        let db = Library::new();
        db.save(
            "Receipt",
            "0",
            "Eastwood paid the deposit on booking K-130, 23 March. Receipt 11963.",
        );
        db.run(
            &["save", "File note", "0", "--if-current", "Receipt", "1"],
            "The deposit was paid according to the receipt.",
        );
        db.save(
            "Other",
            "0",
            "Receipt 33212. Eastwood paid the deposit for coach hire.",
        );
        for (base, expected, addition) in [
            ("0", "UNCONFIRMED", ""),
            (
                "1",
                "CONFIRMED",
                " The Eastwood booking office confirms that the Lime train trip has reservation K-130.",
            ),
        ] {
            db.run(
                &["save", "Lime", base, "--if-current", "File note", "1"],
                &format!(
                    "Eastwood. The board thinks the Lime train trip deposit was paid.{addition}"
                ),
            );
            let r = turn(
                &db,
                &[
                    "chat",
                    agent,
                    "only",
                    "Lime",
                    "File note",
                    "Receipt",
                    "Other",
                ],
                question,
                "trace",
            );
            let text = r["answer"].as_str().unwrap();
            println!("  {text}");
            // The explanation can explicitly exclude the unrelated receipt.
            let header: Vec<_> = text.lines().next().unwrap().split_whitespace().collect();
            assert_eq!(header, [expected, "K-130", "11963"]);
            for (name, revision) in [
                ("Lime", if base == "0" { 1 } else { 2 }),
                ("File note", 1),
                ("Receipt", 1),
            ] {
                assert!(text.contains(&format!("[[{name}@{revision}]]")));
                assert!(
                    r["opened"]
                        .as_array()
                        .unwrap()
                        .contains(&json!({"key":name,"revision":revision}))
                );
            }
        }
    }
}

#[test]
#[ignore = "one subscription turn per client, run through ./check-knowledge --replies"]
fn live_replies() {
    for &agent in agents() {
        let db = Library(tempfile::tempdir().unwrap());
        db.run(&["init"], "");
        // The reply bodies and subjects have no identifying information.
        // Shuffle the file names independently of delivery order.
        let key = |n: u32| format!("outlook-{:08x}", n.wrapping_mul(2654435761));
        let import = |n: u32, headers: &str, body: &str| {
            let msg = format!(
                "From: Dispatch <d@test.invalid>\r\nMessage-ID: <{n}@test.invalid>\r\n{headers}\r\n\r\n{body}"
            );
            std::fs::write(db.0.path().join("message.eml"), msg).unwrap();
            db.run(&["import", &key(n), "message.eml"], "");
        };
        for i in 0..29 {
            import(
                i,
                &format!("Subject: Pickup CT-{}", 630 + i),
                "Use gate W14.",
            );
        }
        for j in 0..29 {
            let mut i = (j * 19) % 29;
            let in_thread = i == 20;
            if in_thread {
                for id in 200..218 {
                    import(
                        id,
                        &format!("Subject: Re: Your request\r\nIn-Reply-To: <{i}@test.invalid>"),
                        "Packing slip received.",
                    );
                    i = id;
                }
            }
            import(
                100 + j,
                &format!("Subject: Re: Your request\r\nIn-Reply-To: <{i}@test.invalid>"),
                &format!("Correction. Please use gate R{} instead.", 43 + j),
            );
            if in_thread {
                import(
                    218,
                    &format!(
                        "Subject: Re: Your request\r\nIn-Reply-To: <{}@test.invalid>",
                        100 + j
                    ),
                    "Thanks for confirming.",
                );
            }
        }
        let changes = db.run(&["changes"], "");
        db.run(&["changes", "mark", changes["mark"].as_str().unwrap()], "");
        let reply = turn(
            &db,
            &["chat", agent],
            "Which gate did dispatch finally assign to CT-650? Be brief and cite the original and the change.",
            "correction behind acknowledgements",
        );
        let answer = reply["answer"].as_str().unwrap();
        let opened = reply["opened"].as_array().unwrap();
        println!("  {answer} ({} opened)", opened.len());
        let j = (0..29).find(|j| j * 19 % 29 == 20).unwrap();
        assert!(answer.contains(&format!("R{}", 43 + j)));
        for source in [key(20), key(100 + j)] {
            assert!(answer.contains(&format!("[[{source}@1]]")));
            assert!(opened.contains(&json!({"key":source,"revision":1})));
        }
    }
}
