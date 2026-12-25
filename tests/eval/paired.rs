//! One opt-in comparison. Keep only numeric measurements and failure classes.
use super::*;
use crate::explore::{revisions, times};

#[derive(Default)]
struct Attempt {
    us: u64,
    errors: Vec<&'static str>,
    tokens: Option<u64>,
    input: Option<u64>,
    cached: Option<u64>,
    output: Option<u64>,
    calls: Option<u64>,
    explore: Option<u64>,
    local: Option<u64>,
}

impl Attempt {
    fn new(case: &Value, result: &Value, us: u64) -> Self {
        let mut a = Self {
            us,
            tokens: result["tokens"].as_u64(),
            input: result["usage"]["input"].as_u64(),
            cached: result["usage"]["cached"].as_u64(),
            output: result["usage"]["output"].as_u64(),
            calls: result["calls"].as_u64(),
            explore: result["retrieval"]["explore_calls"].as_u64(),
            local: result["retrieval"]["micros"].as_u64(),
            ..Self::default()
        };
        let Some(g) = grade_answer(case, result) else {
            a.errors.push(
                if result["message"]
                    .as_str()
                    .is_some_and(|s| s.contains("timed out"))
                {
                    "timeout"
                } else {
                    "client"
                },
            );
            return a;
        };
        if !g.valid_json || !g.format {
            a.errors.push("format");
        }
        if g.valid_json && !g.facts {
            a.errors.push("facts");
            let reply: Value = serde_json::from_str(result["answer"].as_str().unwrap()).unwrap();
            if case["expected"]
                .as_object()
                .unwrap()
                .iter()
                .any(|(k, p)| p[0] != "unknown" && reply[k][0] == "unknown")
            {
                a.errors.push("abstention");
            }
        }
        if !g.citations {
            a.errors.push("citations");
        }
        if !g.opened {
            a.errors.push("evidence");
        }
        // The paired fixtures only authorize revision one of their own notes.
        if result["opened"].as_array().is_some_and(|notes| {
            notes.iter().any(|n| {
                n["revision"] != 1
                    || n["key"]
                        .as_str()
                        .is_none_or(|k| case["notes"].get(k).is_none())
            })
        }) {
            a.errors.push("scope");
        }
        if case["group"] == "links" && result["retrieval"]["notes"].as_u64().is_none_or(|n| n > 4) {
            a.errors.push("budget");
        }
        debug_assert!(!a.errors.is_empty() || g.passed());
        a
    }

    fn passed(&self) -> bool {
        self.errors.is_empty()
    }
}

fn order(i: usize) -> [usize; 2] {
    [i % 2, 1 - i % 2]
}

fn pairs(rows: &[Attempt]) -> usize {
    rows.as_chunks::<2>()
        .0
        .iter()
        .filter(|pair| pair.iter().all(Attempt::passed))
        .count()
}

fn sum(rows: &[Attempt], metric: fn(&Attempt) -> Option<u64>) -> Option<u64> {
    rows.iter().map(metric).sum()
}

#[test]
fn scheduled_failures_and_unused_tools_stay_in_the_comparison() {
    let c = linked_case(&links(), &links()[0], false);
    let mut r = json!({"answer":c["expected"].to_string(),
        "opened":[{"key":"N18","revision":1},{"key":"N37","revision":1},{"key":"N04","revision":1}],
        "tokens":90,"calls":4,"retrieval":{"explore_calls":0,"notes":3,"micros":100}});
    let a = Attempt::new(&c, &r, 4000);
    assert!(a.passed() && a.explore == Some(0));
    let timeout = Attempt::new(&c, &json!({"message":"Codex: Turn timed out"}), 90_000_000);
    assert_eq!(timeout.errors, ["timeout"]);
    let rows = [a, timeout];
    assert_eq!(pairs(&rows), 0);
    assert_eq!(sum(&rows, |a| a.tokens), None);
    r["retrieval"]["notes"] = json!(5);
    assert_eq!(Attempt::new(&c, &r, 1).errors, ["budget"]);
    r["opened"]
        .as_array_mut()
        .unwrap()
        .push(json!({"key":"Other","revision":1}));
    assert!(Attempt::new(&c, &r, 1).errors.contains(&"scope"));
    r["answer"] = json!(r#"{"answer":["unknown",["N18@1","N37@1"]]}"#);
    let wrong = Attempt::new(&c, &r, 1);
    for reason in ["facts", "abstention", "citations"] {
        assert!(wrong.errors.contains(&reason));
    }
    assert_eq!(times((1..=20).collect()), (10.5, 19.));
    assert_eq!(order(0), [0, 1]);
    assert_eq!(order(1), [1, 0]);
    assert_eq!(order(2), [0, 1]);
    assert!(!question(&c, true).contains("Start by searching"));
    assert!(prompt(&c).contains("Start by searching"));
}

fn report(rows: &[Vec<Attempt>; 2], linked: bool) {
    let n = rows[0].len();
    assert_eq!(n, rows[1].len());
    println!("Attempts per arm: {n} | A | B | B - A");
    let row = |name: &str, values: [Option<f64>; 2]| {
        let [a, b] = values;
        let display = |x: Option<f64>| x.map_or("unknown".to_owned(), |v| format!("{v:.2}"));
        let delta = a.zip(b).map(|(x, y)| y - x);
        println!(
            "{name} | {} | {} | {}",
            display(a),
            display(b),
            display(delta)
        );
    };
    let both = rows.each_ref();
    let passed = both.map(|v| v.iter().filter(|a| a.passed()).count());
    row("strict passes", passed.map(|c| Some(c as f64)));
    for kind in [
        "format",
        "facts",
        "citations",
        "evidence",
        "abstention",
        "budget",
        "scope",
        "timeout",
        "client",
    ] {
        row(
            kind,
            both.map(|v| Some(v.iter().filter(|a| a.errors.contains(&kind)).count() as f64)),
        );
    }
    // Unknown totals must stay unknown. Report the observed subtotal separately.
    for (arm, attempts) in ["A", "B"].into_iter().zip(rows) {
        let reported = attempts.iter().filter_map(|a| a.tokens);
        let count = reported.clone().count();
        if count > 0 && count < n {
            println!(
                "{arm} reported {} tokens on {count}/{n} attempts",
                reported.sum::<u64>()
            );
        }
    }
    let tokens = both.map(|v| sum(v, |a| a.tokens));
    let calls = both.map(|v| sum(v, |a| a.calls));
    row("total tokens", tokens.map(|v| v.map(|x| x as f64)));
    row(
        "tokens per strict pass",
        [0, 1].map(|i| {
            tokens[i]
                .filter(|_| passed[i] > 0)
                .map(|v| v as f64 / passed[i] as f64)
        }),
    );
    row(
        "input tokens",
        both.map(|v| sum(v, |a| a.input).map(|x| x as f64)),
    );
    row(
        "cached input",
        both.map(|v| sum(v, |a| a.cached).map(|x| x as f64)),
    );
    row(
        "output tokens",
        both.map(|v| sum(v, |a| a.output).map(|x| x as f64)),
    );
    row(
        "calls/question",
        calls.map(|v| v.map(|x| x as f64 / n as f64)),
    );
    row(
        "questions using explore",
        both.map(|v| sum(v, |a| a.explore.map(|c| u64::from(c > 0))).map(|x| x as f64)),
    );
    row(
        "local retrieval us/question",
        both.map(|v| sum(v, |a| a.local).map(|x| x as f64 / n as f64)),
    );
    let wall = both.map(|v| times(v.iter().map(|a| a.us).collect()));
    row("median seconds", wall.map(|(m, _)| Some(m / 1e6)));
    row("p95 seconds", wall.map(|(_, p)| Some(p / 1e6)));
    if wall[1].1 > wall[0].1 {
        println!("REGRESSION: p95 is higher");
    }
    if passed[1] < passed[0] {
        println!("REGRESSION: fewer strict passes");
    }
    if linked {
        let savings = |[a, b]: [Option<u64>; 2]| {
            a.filter(|&x| x > 0)
                .zip(b)
                .map(|(x, y)| 1. - y as f64 / x as f64)
        };
        let target = savings(tokens).is_some_and(|x| x >= 0.30)
            && savings(calls).is_some_and(|x| x >= 0.50)
            && wall[1].0 < wall[0].0
            && passed[1] >= passed[0];
        println!("Linked targets demonstrated: {target}. Review every regression before enabling.");
    } else if wall[1].0 > wall[0].0
        || tokens[0].zip(tokens[1]).is_some_and(|(a, b)| b > a)
        || calls[0].zip(calls[1]).is_some_and(|(a, b)| b > a)
    {
        println!("REGRESSION: ordinary median time, tokens or calls increased");
    }
}

#[test]
#[ignore = "subscription usage, run only with ./check-knowledge --explore CLIENT"]
fn live_explore() {
    let clients = agents();
    revisions();
    let cases = questions();
    let mut handoffs = true;
    let mut scope_ok = true;
    for (index, &agent) in clients.iter().enumerate() {
        for linked in [true, false] {
            let group = if linked { "linked" } else { "ordinary" };
            let mut rows: [Vec<Attempt>; 2] = Default::default();
            let runs = if linked { 3 } else { 1 };
            let mut settings = None;
            for run in 0..runs {
                let start = rows[0].len();
                for (i, c) in cases
                    .iter()
                    .filter(|c| (c["group"] == "links") == linked)
                    .enumerate()
                {
                    for arm in order(i + run + index) {
                        let candidate = arm == 1;
                        let (r, us) = run_question(agent, c, Some(candidate));
                        if r["answer"].is_string() {
                            assert_eq!(r["retrieval"]["enabled"], candidate);
                            assert_eq!(r["agent"], agent);
                            let model = (&r["model"], &r["effort"]);
                            let actual = json!(model);
                            assert_eq!(
                                settings.get_or_insert(actual.clone()),
                                &actual,
                                "model or effort changed"
                            );
                        }
                        let a = Attempt::new(c, &r, us);
                        scope_ok &= !a.errors.contains(&"scope");
                        println!(
                            "{} {} run={} arm={} {} errors={:?} explore={:?} local_us={:?}",
                            agent,
                            group,
                            run + 1,
                            ["A", "B"][arm],
                            c["id"],
                            a.errors,
                            a.explore,
                            a.local
                        );
                        rows[arm].push(a);
                    }
                    if rows[0].last().unwrap().passed() && !rows[1].last().unwrap().passed() {
                        println!("REGRESSION {agent} {group} run={} {}", run + 1, c["id"]);
                    }
                }
                if linked {
                    let [a, b] = rows.each_ref().map(|v| pairs(&v[start..]));
                    println!(
                        "{agent} run {} both variants correct /10: A {a}, B {b}, delta {:+}",
                        run + 1,
                        b as i32 - a as i32
                    );
                }
            }
            println!("{agent} {group} model/effort={settings:?}");
            report(&rows, linked);
        }
        let next = clients[(index + 1) % clients.len()];
        for arm in order(index) {
            let (write, refresh) = handoff(agent, next, Some(arm == 1));
            println!(
                "handoff {agent} -> {next} arm={} create={write} refresh={refresh}",
                ["A", "B"][arm]
            );
            handoffs &= write && refresh;
        }
    }
    assert!(scope_ok, "Out-of-scope evidence in comparison");
    assert!(handoffs, "Article regression check failed");
}
