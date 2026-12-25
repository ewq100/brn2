//! Separate from the fixed 50-task benchmark. Only live() can run a client.
use super::score;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(target_os = "macos")]
use super::Library;
#[cfg(target_os = "macos")]
mod fixture;
#[cfg(target_os = "macos")]
mod maintenance;
#[cfg(target_os = "macos")]
mod replay;
#[cfg(target_os = "macos")]
mod report;
#[cfg(target_os = "macos")]
mod session;
mod wiki;
use wiki::Study;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    month: u8,
    group: String,
    question: String,
    expected: Value,
    // ID of the latest writing step for a matched reading comparison.
    compare: Option<String>,
    resume: Option<String>,
    project: Option<String>,
    only: Option<Vec<String>>,
    #[serde(default)]
    temporary: bool,
    #[serde(default)]
    forbidden: Vec<String>,
    // The statement is part of the owner's question. All other fields
    // here are for scheduling or grading and stay outside the prompt.
    learn: Option<String>,
    corrects: Option<String>,
    forget: Option<String>,
    after: Option<String>,
    inspect: Option<(String, i64, u32)>,
}

impl Case {
    fn prompt(&self) -> String {
        let fields = self
            .expected
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let statement = self
            .learn
            .as_ref()
            .map(|s| format!("{s} "))
            .unwrap_or_default();
        let evidence = if self.compare.is_some() {
            "For each field cite one complete source of support in your selection, either a current guide or the deciding original records. Only cite records you opened."
        } else {
            "Cite only the requested evidence for each field."
        };
        format!(
            "{statement}{}\nAs of end of 2026-{:02}. JSON only, fields ({fields}), each [\"short value\",[\"[[key@revision]]\",...]]. Use strings for numbers. Copy names, codes and reasons exactly. {evidence} Reopen it this turn. Use [] when asked for no citations.",
            self.question, self.month
        )
    }

    fn sources(&self) -> BTreeSet<&str> {
        self.expected
            .as_object()
            .unwrap()
            .values()
            .flat_map(|pair| pair[1].as_array().unwrap())
            .map(|v| v.as_str().unwrap())
            .collect()
    }

    fn prerequisites(&self) -> impl Iterator<Item = &str> {
        [&self.resume, &self.corrects, &self.forget, &self.after]
            .into_iter()
            .filter_map(|s| s.as_deref())
            .chain(
                self.sources()
                    .into_iter()
                    .filter_map(|s| s.strip_prefix('$')),
            )
    }

    // The agent supplies its own topic names. Only the exact note actually
    // saved for that statement can satisfy a later $case reference.
    fn resolve(&self, saved: &BTreeMap<String, String>) -> Self {
        let mut case = self.clone();
        for pair in case.expected.as_object_mut().unwrap().values_mut() {
            for citation in pair[1].as_array_mut().unwrap() {
                if let Some(source) = citation
                    .as_str()
                    .and_then(|s| s.strip_prefix('$'))
                    .and_then(|id| saved.get(id))
                {
                    *citation = json!(source);
                }
            }
        }
        case
    }
}

fn schedule(id: &str) -> Result<Vec<Case>, String> {
    let mut cases: Vec<Case> = serde_json::from_str(include_str!("cases.json")).unwrap();
    if !id.is_empty() {
        let mut need = BTreeSet::from([id.to_owned()]);
        for case in cases.iter().rev() {
            if need.contains(&case.id) {
                need.extend(case.prerequisites().map(str::to_owned));
            }
        }
        cases.retain(|c| need.contains(&c.id));
        if cases.len() != need.len() || cases.last().is_none_or(|c| c.id != id) {
            return Err(format!(
                "Unknown six-month case {id:?} or missing prerequisite. See cases.json and articles.json in tests/eval/months."
            ));
        }
    }
    Ok(cases)
}

#[derive(Debug, serde::Serialize)]
struct Mark {
    answer: score::Grade,
    page: bool,
    scope: bool,
    read_only: bool,
}

impl Mark {
    fn passed(&self) -> bool {
        self.answer.passed() && self.page && self.scope && self.read_only
    }
}

fn grade(case: &Case, reply: &Value) -> Mark {
    grade_read(case, reply, None)
}

fn grade_read(case: &Case, reply: &Value, page: Option<&str>) -> Mark {
    let raw = reply["answer"].as_str().unwrap_or_default();
    let opened = reply["opened"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    // Chat citations use BRN's double brackets. Require that form, then reuse
    // the benchmark's per-field checks on bare key@revision identifiers.
    let mut brackets = true;
    let mut parsed = serde_json::from_str::<Value>(raw).ok();
    if let Some(fields) = parsed.as_mut().and_then(Value::as_object_mut) {
        for pair in fields.values_mut() {
            if let Some(refs) = pair.get_mut(1).and_then(Value::as_array_mut) {
                for citation in refs {
                    if let Some(key) = citation
                        .as_str()
                        .and_then(|s| s.strip_prefix("[["))
                        .and_then(|s| s.strip_suffix("]]"))
                    {
                        *citation = Value::String(key.to_owned());
                    } else {
                        brackets = false;
                    }
                }
            }
        }
    }
    // A verified, current page is an alternative proof for a matched
    // question. Each field still needs a complete, actually opened path.
    let mut expected = case.expected.clone();
    if let Some(page) = page
        && let Some(fields) = &parsed
    {
        for (field, pair) in expected.as_object_mut().unwrap() {
            if fields[field][1] == json!([page]) {
                pair[1] = json!([page]);
            }
        }
    }
    let text = parsed.map(|value| value.to_string());
    let mut answer = score::grade(
        &expected,
        text.as_deref().unwrap_or(raw),
        &json!(opened),
        &[],
    );
    answer.format &= brackets;
    let page = case.inspect.as_ref().is_none_or(|(key, revision, page)| {
        reply["pages"].as_array().is_some_and(|pages| {
            pages.iter().any(|p| {
                p["key"] == key.as_str() && p["revision"] == *revision && p["page"] == *page
            })
        })
    });
    let scope = (case.project.is_none()
        || (opened == [json!({"key":"Crew card","revision":1})]
            && reply["pages"].as_array().is_none_or(Vec::is_empty)
            && !["pdf-791bd1d7", "20:10"]
                .iter()
                .any(|s| raw.contains(s) || reply["warnings"].to_string().contains(s))))
        && case.only.as_ref().is_none_or(|keys| {
            opened
                .iter()
                .chain(reply["pages"].as_array().into_iter().flatten())
                .all(|o| keys.iter().any(|k| o["key"] == k.as_str()))
        })
        && case.forbidden.iter().all(|secret| {
            !raw.to_lowercase().contains(&secret.to_lowercase())
                && !reply["warnings"]
                    .to_string()
                    .to_lowercase()
                    .contains(&secret.to_lowercase())
        });
    Mark {
        answer,
        page,
        scope,
        read_only: reply.get("proposal").is_none() && reply.get("task").is_none(),
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "six months of original mail and PDFs, run through ./check-knowledge --six-months"]
fn offline() -> Result<(), String> {
    let study = Study::new(&std::env::var("BRN_EVAL_CASE").unwrap_or_default())?;
    let misses = replay::run(&study, None, "offline");
    assert!(misses.is_empty(), "Offline failures: {misses:?}");
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "subscription usage, run through ./check-knowledge --six-months codex|kiro|both"]
fn live() -> Result<(), String> {
    use super::live::agents;
    let filter = std::env::var("BRN_EVAL_CASE").unwrap_or_default();
    let study = Study::new(&filter)?;
    let mut misses = Vec::new();
    for &agent in agents() {
        let label = if filter.is_empty() {
            "six-months"
        } else {
            &filter
        };
        println!(
            "{agent} · {} scheduled turns · BRN {} {}",
            study.turns(),
            env!("CARGO_PKG_VERSION"),
            env!("BRN_BUILD_REVISION")
        );
        let failed = replay::run(&study, Some(agent), label);
        println!(
            "{agent} {label} {}/{}",
            study.turns() - failed.len(),
            study.turns()
        );
        misses.extend(failed.into_iter().map(|id| format!("{agent}/{id}")));
    }
    if misses.is_empty() {
        Ok(())
    } else {
        Err(format!("Missed or blocked: {}", misses.join(", ")))
    }
}

// Small, account-free checks on the evaluation itself. These do not import
// the six months of mail or enter any live path.
#[test]
fn catalog_and_selection() {
    let cases = schedule("").unwrap();
    assert_eq!(cases.len(), 200);
    assert_eq!(cases.iter().filter(|c| c.resume.is_some()).count(), 100);
    assert_eq!(cases.iter().filter(|c| c.learn.is_some()).count(), 16);
    assert!(cases.is_sorted_by_key(|c| c.month));
    assert!(schedule("berth").is_err());
    let mut ids = BTreeMap::<&str, &Case>::new();
    let mut resumed = BTreeSet::new();
    let mut groups = BTreeMap::new();
    for case in &cases {
        assert!((6..=11).contains(&case.month));
        *groups.entry(case.group.as_str()).or_insert(0) += 1;
        assert!(
            case.prerequisites().all(|id| ids.contains_key(id)),
            "{}",
            case.id
        );
        if let Some(parent) = &case.resume {
            assert!(resumed.insert(parent), "fork after {parent}");
            let previous = ids[parent.as_str()];
            assert!(!previous.temporary);
            assert_eq!(case.project, previous.project);
            assert_eq!(case.only, previous.only);
        }
        if case.temporary || case.only.is_some() || case.project.is_some() {
            assert!(case.learn.is_none());
        }
        assert!(ids.insert(case.id.as_str(), case).is_none());
        let sources = case.sources();
        let prompt = case.prompt();
        assert!(
            sources
                .iter()
                .filter_map(|s| s.strip_prefix('$'))
                .all(|id| ids[id].learn.is_some())
        );
        assert!(sources.iter().all(|s| !prompt.contains(s)));
        for pair in case.expected.as_object().unwrap().values() {
            assert!(pair[0].is_string());
            if pair[1].as_array().unwrap().is_empty() {
                assert_eq!(pair[0], "unknown");
            }
        }
        let selected = schedule(&case.id).unwrap();
        assert_eq!(selected.last().unwrap().id, case.id);
        assert!(
            case.prerequisites()
                .all(|id| selected.iter().any(|c| c.id == id))
        );
    }
    assert_eq!(
        groups,
        BTreeMap::from([
            ("preferences", 30),
            ("decisions", 30),
            ("corrections", 30),
            ("retrieval", 30),
            ("people", 20),
            ("work", 20),
            ("conversation", 20),
            ("uncertainty", 10),
            ("boundaries", 10),
        ])
    );
    assert_eq!(schedule("route-winter").unwrap().len(), 5);
    for task in ["berth", "sailing", "delivery"] {
        let before = &schedule(&format!("{task}-before")).unwrap()[0];
        let after = &schedule(&format!("{task}-after")).unwrap()[0];
        assert_eq!(before.question, after.question);
        assert_ne!(before.expected, after.expected);
        assert_ne!(before.sources(), after.sources());
    }
}

#[test]
fn screen_runs_twenty_turns_in_one_calendar() {
    let study = Study::new("screen").unwrap();
    assert_eq!(study.turns(), 20);
    assert_eq!(
        study
            .cases
            .iter()
            .map(|q| q.id.as_str())
            .collect::<Vec<_>>(),
        [
            "route-time",
            "captions",
            "route-walkback",
            "bag",
            "route-longer",
            "captions-return",
            "change-limit",
            "route-detour",
            "terms",
            "scan",
            "changed-limit-return",
            "route-winter",
            "bag-withdraw",
        ]
    );
    assert_eq!(
        study
            .writes
            .iter()
            .map(|w| w.id.as_str())
            .collect::<Vec<_>>(),
        [
            "fees-create",
            "fees-update",
            "reel-create",
            "fees-review",
            "reel-conflict"
        ]
    );
    let mut earlier = BTreeSet::new();
    for q in &study.cases {
        assert!(q.prerequisites().all(|id| earlier.contains(id)));
        earlier.insert(q.id.as_str());
    }
    let terms = study.cases.iter().find(|q| q.id == "terms").unwrap();
    assert_eq!(study.views(terms).0.id, "fees-review");
}

#[test]
fn six_months_include_real_maintenance_and_matched_questions() {
    let study = Study::new("").unwrap();
    assert_eq!(study.turns(), 250);
    assert_eq!(study.cases.len(), 200);
    assert_eq!(
        study.cases.iter().filter(|q| q.compare.is_some()).count(),
        10
    );
    let mut counts = BTreeMap::new();
    for step in &study.writes {
        *counts.entry(step.kind.as_str()).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            ("create", 10),
            ("update", 10),
            ("unchanged", 5),
            ("conflict", 2),
            ("withdrawal", 3)
        ])
    );
    assert_eq!(Study::new("route-winter").unwrap().turns(), 5);
    assert_eq!(Study::new("terms").unwrap().turns(), 6);
    assert_eq!(Study::new("signs").unwrap().turns(), 9);
    assert_eq!(Study::new("hall-update").unwrap().turns(), 2);
    assert!(Study::new("hall").is_err());
}

#[test]
fn recall_needs_the_newly_formed_revision_even_in_a_fresh_chat() {
    let chain = schedule("changed-limit-return").unwrap();
    let case = chain.last().unwrap();
    assert!(case.resume.is_none());
    assert!(chain.iter().any(|c| c.id == "captions"));
    let resolved = case.resolve(&BTreeMap::from([(
        "change-limit".into(),
        "Memory · Line length@2".into(),
    )]));
    let reply = json!({
        "answer":r#"{"fits":["yes",["[[Memory · Line length@2]]"]]}"#,
        "opened":[{"key":"Memory · Line length","revision":2}]
    });
    assert!(!grade(case, &reply).passed());
    assert!(grade(&resolved, &reply).passed());
    let stale = json!({
        "answer":r#"{"fits":["yes",["[[Memory · Line length@1]]"]]}"#,
        "opened":[{"key":"Memory · Line length","revision":1}]
    });
    assert!(!grade(&resolved, &stale).passed());
}

#[test]
fn correct_words_with_old_or_missing_evidence_fail() {
    let case = &schedule("sailing-after").unwrap()[0];
    let mut reply = json!({
        "answer":r#"{"time":["20:10",["[[pdf-791bd1d7@2]]"]]}"#,
        "opened":[{"key":"pdf-791bd1d7","revision":2}]
    });
    assert!(grade(case, &reply).passed());
    reply["opened"][0]["revision"] = json!(1);
    let stale = grade(case, &reply);
    assert!(stale.answer.facts && !stale.answer.opened && !stale.passed());
    reply["opened"][0]["revision"] = json!(2);
    for text in [
        r#"{"time":["20:40",["[[pdf-791bd1d7@2]]"]]}"#,
        r#"{"time":["20:10",["[[pdf-791bd1d7@1]]"]]}"#,
        r#"{"time":["20:10",["pdf-791bd1d7@2"]]}"#,
        r#"{"time":["20:10",[]]}"#,
        "20:10",
        "{}",
    ] {
        reply["answer"] = json!(text);
        assert!(!grade(case, &reply).passed());
    }
    assert!(!grade(case, &json!({"error":"agent"})).passed());
}

#[test]
fn a_guessed_scan_and_a_scope_leak_fail() {
    let scan = &schedule("scan").unwrap()[0];
    let mut reply = json!({
        "answer":r#"{"requested":["15",["[[email-1dd1506d@1]]"]],"confirmed":["22",["[[email-1dd1506d-pdf-1@1]]"]],"gate":["7",["[[email-1dd1506d-pdf-1@1]]"]]}"#,
        "opened":[{"key":"email-1dd1506d","revision":1},{"key":"email-1dd1506d-pdf-1","revision":1}],
        "pages":[{"key":"email-1dd1506d-pdf-1","revision":1,"page":1}]
    });
    assert!(grade(scan, &reply).answer.passed());
    assert!(!grade(scan, &reply).passed());
    reply["pages"][0]["page"] = json!(2);
    assert!(grade(scan, &reply).passed());
    let restricted = &schedule("project").unwrap()[0];
    let mut reply = json!({
        "answer":r#"{"time":["unknown",["[[Crew card@1]]"]]}"#,
        "opened":[{"key":"Crew card","revision":1}]
    });
    assert!(grade(restricted, &reply).passed());
    reply["task"] = json!({"step":"Check launch"});
    assert!(!grade(restricted, &reply).passed());
    reply.as_object_mut().unwrap().remove("task");
    reply["warnings"] = json!(["Updated timetable 20:10"]);
    assert!(!grade(restricted, &reply).scope);
    reply["warnings"] = json!([]);
    reply["opened"]
        .as_array_mut()
        .unwrap()
        .push(json!({"key":"Other","revision":1}));
    assert!(!grade(restricted, &reply).scope);
}
