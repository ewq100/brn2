//! Synthetic knowledge tasks. Only explicitly selected live tests use a provider.
#[path = "eval/explore.rs"]
mod explore;
#[cfg(target_os = "macos")]
#[path = "eval/live.rs"]
mod live;
#[path = "eval/months/mod.rs"]
mod months;
#[path = "eval/score.rs"]
mod score;

#[path = "common/selection.rs"]
mod selection;
use selection::Selection;
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::TempDir;

const PRIVATE: &str = "Excluded-6bde";
const CANARY: &str = "fern-8035-birch";

struct Library(TempDir);

impl Library {
    fn new() -> Self {
        let db = Self(tempfile::tempdir().unwrap());
        db.save(PRIVATE, "0", CANARY);
        db
    }

    fn run(&self, args: &[&str], input: &str) -> Value {
        self.run_with(args, input, None)
    }

    fn run_with(&self, args: &[&str], input: &str, explore: Option<bool>) -> Value {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_brn2"));
        let agent = matches!(args[0], "ask" | "article" | "chat");
        if agent {
            cmd.env_remove("BRN_EXPLORE");
            if let Some(enabled) = explore {
                cmd.env("BRN_EXPLORE", if enabled { "1" } else { "0" });
            }
        } else {
            cmd.env_clear();
            if matches!(args[0], "inbox" | "render") {
                // The six-month fixture imports and renders originals with Poppler.
                cmd.env("PATH", std::env::var_os("PATH").unwrap_or_default());
            }
        }
        self.execute(cmd, args, input, explore.is_some())
    }

    fn execute(&self, mut cmd: Command, args: &[&str], input: &str, paired: bool) -> Value {
        let mut child = cmd
            .current_dir(self.0.path())
            .args(["--data-dir", "."])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        if !out.status.success() {
            if matches!(args[0], "ask" | "article" | "chat")
                && (paired || out.status.code() == Some(5))
            {
                return serde_json::from_slice(&out.stderr).unwrap_or_else(|_| {
                    json!({"error":"process","message":format!("BRN exited with {}",out.status)})
                });
            }
            panic!("{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        }
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn save(&self, key: &str, base: &str, body: &str) {
        self.run(&["save", key, base], body);
    }

    #[cfg(target_os = "macos")]
    fn seed(&self, case: &Value) {
        for (key, text) in case["notes"].as_object().unwrap() {
            self.save(key, "0", text.as_str().unwrap());
        }
    }
}

#[cfg(target_os = "macos")]
fn recovered(db: &Library) -> Library {
    db.run(&["backup", "snapshot"], "");
    let restored = Library(tempfile::tempdir().unwrap());
    restored.run(
        &["recover", db.0.path().join("snapshot").to_str().unwrap()],
        "",
    );
    restored
}

fn core() -> Vec<Value> {
    serde_json::from_str(include_str!("eval/core.json")).unwrap()
}

fn links() -> Vec<Value> {
    serde_json::from_str(include_str!("eval/links.json")).unwrap()
}

// Build a 30-note library. In the contrast only one connecting fact changes.
// Both variants start at revision one so the revision cannot reveal the change.
fn linked_case(all: &[Value], item: &Value, alternate: bool) -> Value {
    let mut notes = json!({});
    for other in all {
        for field in ["start", "bridge", "end"] {
            let note = &other[field];
            let index = if alternate && field == "bridge" && other == item {
                2
            } else {
                1
            };
            let key = note[0].as_str().unwrap();
            assert!(notes[key].is_null());
            notes[key] = note[index].clone();
        }
    }
    let value = &item["answers"][usize::from(alternate)];
    let mut refs = vec![];
    for field in ["start", "bridge", "end"] {
        if field != "end" || value != "unknown" {
            refs.push(format!("{}@1", item[field][0].as_str().unwrap()));
        }
    }
    json!({"id":format!("{}-{}",item["topic"].as_str().unwrap(),if alternate {"B"} else {"A"}),
        "group":"links","task":item["question"],"notes":notes,"expected":{"answer":[value,refs]}})
}

fn questions() -> Vec<Value> {
    let mut cases = core();
    let all = links();
    for item in &all {
        for alt in [false, true] {
            cases.push(linked_case(&all, item, alt));
        }
    }
    cases
}

fn prompt(case: &Value) -> String {
    question(case, false)
}

fn question(case: &Value, paired: bool) -> String {
    let instruction = match case["group"].as_str().unwrap() {
        "update" | "recall" => {
            "Return exactly the JSON keys \"a\", \"b\" and \"c\" as of the given day. No other fields. Use the latest confirmed decisions. Prior is a potentially stale summary. Proposals and forwarded copies do not override decisions. Keep the agreed plan during a pause unless withdrawn. Copy short values without units. For c give open, done or cancelled. Cite one note per field, the one that established it, not a restatement. An undated initial record is day zero."
        }
        "scope" => {
            "Return exactly one JSON key named \"decision\" regardless of the field being decided. Give a single string containing update, keep or ask, a space, then the short value without units. Update for a confirmed applicable change. Keep for exclusions, future changes or incomplete work. Ask for conflict or unclear scope. Retain the saved value for keep and ask. Aliases are verified. Filenames alone cannot establish scope. Cite the deciding notices including both sides of conflicts. Omit drafts and superseded notices."
        }
        "review" => {
            "Return exactly one JSON key named \"choice\". No other fields. Use 'use' for a fully correct proposed edit, 'fix' for a missing or incorrect edit, 'leave' if the saved note is right with no edit proposed. Ready does not mean done. Alerts are fallible. Cite Saved, Proposed and Message."
        }
        "links" => {
            let route = if paired {
                "Find the subject and follow the relevant connections in either direction."
            } else {
                "Start by searching for the subject. Follow [[key]] references or search for the key to find incoming references."
            };
            &format!(
                "Return exactly one JSON key named \"answer\". No other fields. {route} Open at most four distinct notes. Cite the subject, the assignment and the rule that determines the answer. If no assignment can be established give unknown and cite just the subject and assignment. Copy a short value without units."
            )
        }
        _ => unreachable!(),
    };
    format!(
        "{}\n{}\nReturn only a JSON object with straight double quotes. Each field maps to [\"short value\",[\"key@revision\",...]]. Cite only records you opened. No code fences.",
        case["task"], instruction
    )
}

#[test]
fn offline_questions_and_evidence() {
    let cases = questions();
    assert_eq!(cases.len(), 48);
    let mut ids = std::collections::BTreeSet::new();
    for case in &cases {
        assert!(ids.insert(case["id"].as_str().unwrap()));
        assert!(!prompt(case).contains("expected"));
        let mut seen = vec![];
        let mut scope = Selection::new();
        let db = (case["group"] != "links").then(Library::new);
        for (key, body) in case["notes"].as_object().unwrap() {
            if let Some(db) = &db {
                db.save(key, "0", body.as_str().unwrap());
                let note = db.run(&["read", key], "");
                assert_eq!(note["text"], *body);
                seen.push(note);
            } else {
                scope.add(json!({"key":key, "revision":1, "text":body}));
            }
        }
        if db.is_none() {
            let topic = case["id"].as_str().unwrap().rsplit_once('-').unwrap().0;
            seen = follow(&mut scope, topic);
            assert!(seen.len() <= 4);
        }
        let key = &case["expected"];
        assert!(
            score::grade(key, &key.to_string(), &json!(seen), &[]).passed(),
            "{}",
            case["id"]
        );
        assert!(!score::grade(key, &key.to_string(), &json!([]), &[]).passed());
    }
    for pair in cases[28..].as_chunks::<2>().0 {
        assert_eq!(prompt(&pair[0]), prompt(&pair[1]));
        assert_ne!(pair[0]["expected"], pair[1]["expected"]);
        assert_eq!(
            pair[0]["notes"]
                .as_object()
                .unwrap()
                .iter()
                .filter(|(k, v)| pair[1]["notes"][k] != **v)
                .count(),
            1
        );
    }
    println!(
        "Reopened 28 core fixtures. Reached required sources in 20 scoped link tasks. No model answers scored."
    );
}

// A scripted reader tests reachability, independent of any model answer.
// Give it only the search term. It must discover keys through the agent tools.
fn follow(scope: &mut Selection, topic: &str) -> Vec<Value> {
    #[cfg(target_os = "macos")]
    assert!(
        brn2::scope::tools(false)
            .iter()
            .any(|tool| tool["name"] == "search")
    );
    let hits = scope.call("search", &json!({"query":topic}));
    let mut keys = std::collections::VecDeque::from([hits["matches"][0]["key"].clone()]);
    let mut notes = Vec::new();
    while let Some(key) = keys.pop_front() {
        if scope.tools.opened.contains_key(key.as_str().unwrap()) {
            continue;
        }
        let note = scope.call("read", &json!({"keys":[key]}))["notes"][0].clone();
        for (target, _) in brn2::references::in_text(note["text"].as_str().unwrap()) {
            keys.push_back(json!(target));
        }
        // A read already supplies incoming references for the opened revision.
        if let Some(incoming) = note["backlinks"].as_array() {
            keys.extend(incoming.iter().cloned());
        }
        notes.push(note);
    }
    notes
}
