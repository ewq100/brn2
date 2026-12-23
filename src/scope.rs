//! A turn sees only the selected snapshots. Neither client requests nor note
//! contents can add a key, expose a local path, or advance an observed revision.
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Scope {
    notes: BTreeMap<String, Value>,
    pub opened: BTreeMap<String, i64>,
}

impl Scope {
    pub fn add(&mut self, note: Value) {
        let key = note["key"].as_str().unwrap();
        let mut visible = json!({"key":key, "revision":note["revision"], "text":note["text"]});
        if note.get("stale_inputs").is_some() {
            visible["stale"] = json!(true);
        }
        if let Some(pdf) = note.get("pdf") {
            visible["pdf"] = pdf.clone();
        }
        self.notes.insert(key.to_owned(), visible);
    }

    pub fn call(&mut self, tool: &str, args: &Value) -> Value {
        let denied = json!({"error":"unavailable"});
        match tool {
            "search" => {
                let Some(query) = args["query"].as_str().filter(|s| !s.trim().is_empty()) else {
                    return denied;
                };
                let query = query.to_lowercase();
                let hits: Vec<_> = self
                    .notes
                    .iter()
                    .filter(|(k, n)| {
                        k.to_lowercase().contains(&query)
                            || n["text"].as_str().unwrap().to_lowercase().contains(&query)
                    })
                    .map(|(key, n)| json!({"key":key, "revision":n["revision"]}))
                    .collect();
                json!({"matches":hits})
            }
            "read" => {
                let Some(keys) = args["keys"].as_array() else {
                    return denied;
                };
                if !(1..=12).contains(&keys.len()) {
                    return denied;
                }
                let Some(notes) = keys
                    .iter()
                    .map(|k| self.notes.get(k.as_str()?))
                    .collect::<Option<Vec<_>>>()
                else {
                    return denied;
                };
                for note in &notes {
                    self.opened.insert(
                        note["key"].as_str().unwrap().to_owned(),
                        note["revision"].as_i64().unwrap(),
                    );
                }
                json!({"notes":notes})
            }
            _ => denied,
        }
    }
}

#[cfg(target_os = "macos")]
pub fn tools() -> [Value; 2] {
    [
        json!({"name":"search","description":"Find selected notes by case-insensitive substring in key or text.",
            "inputSchema":{"type":"object","properties":{"query":{"type":"string"}},
                "required":["query"],"additionalProperties":false}}),
        json!({"name":"read","description":"Open selected notes together by exact key.",
            "inputSchema":{"type":"object","properties":{"keys":{
                "type":"array","items":{"type":"string"},"minItems":1,"maxItems":12}},
                "required":["keys"],"additionalProperties":false}}),
    ]
}
