//! Run the scripted client against the same schema and search index as BRN.
use brn2::scope::Scope;
use rusqlite::Connection;
use serde_json::{Value, json};

pub struct Selection {
    db: Connection,
    pub tools: Scope,
}

impl Selection {
    pub fn new() -> Self {
        Self {
            db: brn2::storage::initialize(Connection::open_in_memory().unwrap()).unwrap(),
            tools: Scope::default(),
        }
    }

    pub fn add(&mut self, mut note: Value) {
        let key = note["key"].as_str().unwrap().to_owned();
        let revision = note["revision"].as_i64().unwrap();
        let text = note["text"].as_str().unwrap();
        self.db
            .execute(
                "INSERT INTO revisions VALUES (?1,?2,?3)",
                (&key, revision, text),
            )
            .unwrap();
        let bytes = text.len();
        let mut data = Value::Null;
        for field in ["work_status", "pdf"] {
            if let Some(value) = note.get_mut(field) {
                data[field] = value.take();
            }
        }
        if note.get("stale_inputs").is_some() {
            data["stale"] = json!(true);
        }
        self.tools.register(key, revision, data, bytes);
    }

    pub fn call(&mut self, tool: &str, args: &Value) -> Value {
        self.tools.call_in(&self.db, tool, args)
    }
}
