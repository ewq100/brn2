use serde_json::{Value, json};

#[derive(Debug, serde::Serialize)]
pub struct Grade {
    pub valid_json: bool,
    pub format: bool,
    pub facts: bool,
    pub opened: bool,
    pub citations: bool,
}

impl Grade {
    pub fn passed(&self) -> bool {
        self.valid_json && self.format && self.facts && self.opened && self.citations
    }
}

// Exact evidence per claim. A right answer citing another field's source fails.
pub fn grade(expected: &Value, text: &str, opened: &Value, optional: &[Value]) -> Grade {
    let parsed = serde_json::from_str::<Value>(text);
    let valid_json = parsed.is_ok();
    let answer = parsed.unwrap_or_default();
    let seen: Vec<_> = opened
        .as_array()
        .unwrap()
        .iter()
        .map(|r| json!(format!("{}@{}", r["key"].as_str().unwrap(), r["revision"])))
        .collect();
    let fields = expected.as_object().unwrap();
    let shape = answer.as_object().is_some_and(|o| o.len() == fields.len());
    let mut result = Grade {
        valid_json,
        format: shape,
        facts: true,
        opened: true,
        citations: true,
    };
    for (field, pair) in fields {
        let required = pair[1].as_array().unwrap();
        // A misnamed single field can still contain the correct decision.
        // Diagnose it separately without awarding a strict pass.
        result.format &= answer.get(field).is_some();
        let reply = if fields.len() == 1 && shape {
            answer.as_object().unwrap().values().next().unwrap()
        } else {
            &answer[field]
        };
        result.opened &= required.iter().all(|r| seen.contains(r));
        result.facts &= reply[0] == pair[0];
        result.format &= reply.as_array().is_some_and(|a| a.len() == 2)
            && reply[0].is_string()
            && reply[1].is_array();
        result.citations &= reply[1].as_array().is_some_and(|refs| {
            required.iter().all(|r| refs.contains(r))
                && refs.iter().enumerate().all(|(i, r)| {
                    !refs[..i].contains(r)
                        && seen.contains(r)
                        && (required.contains(r) || optional.contains(r))
                })
        });
    }
    result
}

#[test]
fn an_answer_must_be_true_and_supported_by_opened_revisions() {
    let key = json!({"answer":["22",["report@2","rename@1"]]});
    let opened = json!([{"key":"report","revision":2},{"key":"rename","revision":1}]);
    let check = |text: &str, seen: &Value| grade(&key, text, seen, &[]);
    assert!(check(r#"{"answer":["22",["rename@1","report@2"]]}"#, &opened).passed());
    assert!(!check(r#"{"answer":["15",["report@2","rename@1"]]}"#, &opened).passed());
    assert!(!check(r#"{"answer":["22",["report@2","rename@1"]]}"#, &json!([])).passed());
    assert!(!check(r#"{"answer":["22",["report@1","rename@1"]]}"#, &opened).passed());
    assert!(!check(r#"{"answer":["22",["report@2"]]}"#, &opened).passed());
    assert!(
        !check(
            r#"{"answer":["22",["report@2","rename@1","rename@1"]]}"#,
            &opened
        )
        .passed()
    );
    assert!(!check("I think so", &opened).valid_json);
    let wrong_shape = check("[]", &opened);
    assert!(wrong_shape.valid_json && !wrong_shape.passed());
}

#[test]
fn label_errors_remain_failures_and_swapped_citations_fail_per_fact() {
    let opened = json!([{"key":"a","revision":1},{"key":"b","revision":1}]);
    let key = json!({"decision":["ask Olive",["a@1","b@1"]]});
    let wrong_label = grade(
        &key,
        r#"{"cover ink":["ask Olive",["b@1","a@1"]]}"#,
        &opened,
        &[],
    );
    assert!(wrong_label.facts && wrong_label.opened && wrong_label.citations);
    assert!(!wrong_label.passed());
    let key = json!({"x":["22",["a@1"]],"y":["15",["b@1"]]});
    let swapped = grade(
        &key,
        r#"{"x":["22",["b@1"]],"y":["15",["a@1"]]}"#,
        &opened,
        &[],
    );
    assert!(swapped.facts && swapped.opened && !swapped.citations);
    assert!(!swapped.passed());
}
