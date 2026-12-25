//! Retrieval only. Neither arm sends a question to a provider.
use super::{CANARY, PRIVATE, Selection, Value, follow, json, questions, score};

pub(super) const BASELINE: &str = "f34119f2f69985b9a6d95437b8d4a598f56d4da7";

pub(super) fn revisions() {
    println!(
        "Pre-experiment main {BASELINE}. Both arms built from {}.",
        env!("BRN_BUILD_REVISION")
    );
}

// Nearest-rank p95. Use both middle samples for even-sized medians.
pub(super) fn times(mut us: Vec<u64>) -> (f64, f64) {
    us.sort_unstable();
    let n = us.len();
    let median = (us[(n - 1) / 2] as f64 + us[n / 2] as f64) / 2.;
    (median, us[(95 * n).div_ceil(100) - 1] as f64)
}

#[derive(Default)]
struct Measures {
    covered: usize,
    required: usize,
    extra: usize,
    calls: usize,
    bytes: usize,
    us: Vec<u64>,
}

// Handwritten examples exercise the strict grader against the actual reads.
// Neither contributes to an answer score.
fn examples(case: &Value, shown: &[Value]) {
    let (answer, incorrect) = match case["id"].as_str().unwrap() {
        "Cedar-A" => (json!(["11", ["N18@1", "N37@1", "N04@1"]]), "13"),
        "Pearl order-B" => (json!(["unknown", ["N29@1", "N08@1"]]), "ferry"),
        _ => return,
    };
    let grade = |a: &Value| {
        score::grade(
            &case["expected"],
            &json!({"answer":a}).to_string(),
            &json!(shown),
            &[],
        )
    };
    assert!(grade(&answer).passed());
    let mut guess = answer.clone();
    guess[0] = json!(incorrect);
    assert!(!grade(&guess).passed());
    let mut missing = answer;
    missing[1].as_array_mut().unwrap().remove(1);
    assert!(!grade(&missing).passed());
}

#[test]
fn offline() {
    revisions();
    let mut arms = [Measures::default(), Measures::default()];
    for (i, c) in questions()
        .into_iter()
        .filter(|c| c["group"] == "links")
        .enumerate()
    {
        let id = c["id"].as_str().unwrap();
        let topic = id.rsplit_once('-').unwrap().0;
        for arm in [i % 2, 1 - i % 2] {
            let mut s = Selection::new();
            for (key, body) in c["notes"].as_object().unwrap() {
                s.add(json!({"key":key,"revision":1,"text":body}));
            }
            s.db.execute(
                "INSERT INTO revisions VALUES (?1,1,?2)",
                (PRIVATE, format!("{topic} {CANARY}")),
            )
            .unwrap();
            s.tools.explore_enabled = arm == 1;
            let shown = if arm == 0 {
                follow(&mut s, topic)
            } else {
                let v = s.call("explore", &json!({"query":topic}));
                assert!(!v.to_string().contains(CANARY) && !v.to_string().contains(PRIVATE));
                assert_ne!(v["truncated"], true, "{id}");
                v["notes"].as_array().unwrap().clone()
            };
            let count = shown.len();
            examples(&c, &shown);
            assert!(count <= 4 && count == s.tools.opened.len());
            for n in &shown {
                let key = n["key"].as_str().unwrap();
                assert_eq!(n["text"], c["notes"][key], "{id} {key}");
                assert_eq!(s.tools.opened.get(key), Some(&1));
            }
            let required = c["expected"]["answer"][1].as_array().unwrap();
            let found = s
                .tools
                .opened
                .iter()
                .filter(|(k, r)| required.contains(&json!(format!("{k}@{r}"))))
                .count();
            let all = found == required.len();
            let m = &mut arms[arm];
            m.covered += usize::from(all);
            m.required += required.len();
            if !all {
                println!("Missing evidence in {id}, arm {arm}");
            }
            m.extra += count - found;
            m.bytes += s.bytes;
            m.calls += s.calls;
            m.us.push(s.local.as_micros() as u64);
        }
    }
    println!("Offline retrieval only. 20 known subjects in independent 30-note selections.");
    for (name, m) in ["A search/read", "B + explore"].into_iter().zip(&arms) {
        let (p50, p95) = times(m.us.clone());
        println!(
            "{name}: {}/20 complete, {} required records, {} extra, {} calls, {} result bytes, local median {p50} us, p95 {p95} us",
            m.covered, m.required, m.extra, m.calls, m.bytes
        );
        assert_eq!((m.covered, m.us.len()), (20, 20));
    }
    let [a, b] = arms;
    println!(
        "B - A: {:+} calls, {:+} bytes, {:+} extra. No model answers scored.",
        b.calls as i64 - a.calls as i64,
        b.bytes as i64 - a.bytes as i64,
        b.extra as i64 - a.extra as i64
    );
}
