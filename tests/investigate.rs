#[cfg(target_os = "macos")]
#[path = "investigate/codex.rs"]
mod codex;
mod common;
#[cfg(target_os = "macos")]
#[path = "common/sandbox.rs"]
mod sandbox;

use common::Workspace;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SCOPE: &[&str] = &["report", "request", "decision", "archive"];

struct Library {
    w: Workspace,
    opened: BTreeMap<String, String>,
    calls: usize,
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
        Self {
            w,
            opened: BTreeMap::new(),
            calls: 0,
        }
    }

    fn call(&mut self, tool: &str, args: &Value) -> Value {
        self.calls += 1;
        assert!(self.calls <= 12, "investigation exceeded the tool budget");
        let unavailable = json!({"error":"unavailable"});
        let result = match tool {
            "search" => {
                let Some(query) = args["query"].as_str().filter(|q| !q.trim().is_empty()) else {
                    return unavailable;
                };
                let mut hits = self.w.run(&["search", query], "", 0);
                hits["matches"]
                    .as_array_mut()
                    .unwrap()
                    .retain(|hit| SCOPE.contains(&hit["key"].as_str().unwrap()));
                hits
            }
            "read" => {
                let Some(keys) = args["keys"].as_array() else {
                    return unavailable;
                };
                // Validate the entire batch before opening anything.
                if !(1..=12).contains(&keys.len())
                    || !keys
                        .iter()
                        .all(|k| k.as_str().is_some_and(|s| SCOPE.contains(&s)))
                {
                    return unavailable;
                }
                let mut notes = Vec::new();
                for key in keys {
                    let key = key.as_str().unwrap();
                    let mut note = self.w.run(&["read", key], "", 0);
                    // The owner's warning can name inputs outside the agent's scope.
                    if note
                        .as_object_mut()
                        .unwrap()
                        .remove("stale_inputs")
                        .is_some()
                    {
                        note["stale"] = json!(true);
                    }
                    // A second read must not silently advance a dependency.
                    self.opened
                        .entry(key.to_owned())
                        .or_insert_with(|| note["revision"].to_string());
                    notes.push(note);
                }
                json!({"notes":notes})
            }
            _ => unavailable,
        };
        eprintln!("tool {tool}({args}) -> {result}");
        result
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
                self.opened.get(key).map(String::as_str),
                Some(rev),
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
        let save = |base, status| {
            let mut args = vec!["save", "draft", base];
            for (key, rev) in &self.opened {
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
fn scope_covers_search_and_direct_reads() {
    let mut lib = Library::new();
    let hits = lib.call("search", &json!({"query":"Larch"}));
    assert_eq!(hits["matches"].as_array().unwrap().len(), 4);
    assert!(!hits.to_string().contains("private"));
    for query in ["Violet", "12 November"] {
        assert_eq!(
            lib.call("search", &json!({"query":query})),
            json!({"matches":[]})
        );
    }
    for keys in [
        json!(["private"]),
        json!(["missing"]),
        json!(["report", "private"]),
    ] {
        assert_eq!(
            lib.call("read", &json!({"keys":keys})),
            json!({"error":"unavailable"})
        );
    }
    assert_eq!(
        lib.call("save", &json!({"key":"decision"})),
        json!({"error":"unavailable"})
    );
    assert!(lib.opened.is_empty());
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
    let reply = lib.call("read", &json!({"keys":["report"]}));
    assert_eq!(reply["notes"][0]["text"], "Visible");
    assert_eq!(reply["notes"][0]["stale"], true);
    assert!(!reply.to_string().contains("private"));
}

#[test]
fn scripted_investigation() {
    let mut lib = Library::new();
    let hits = lib.call("search", &json!({"query":"Larch"}));
    let hits = hits["matches"].as_array().unwrap();
    let keys: Vec<_> = hits.iter().map(|hit| &hit["key"]).collect();
    let result = lib.call("read", &json!({"keys":keys}));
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
