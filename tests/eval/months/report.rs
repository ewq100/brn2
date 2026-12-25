//! Keep scores and measured metadata. Provider output stays in the temporary library.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Attempt {
    data: Value,
    pub checks: Value,
}

impl Attempt {
    pub fn turn(&mut self, db: &super::Library, args: &[&str], question: &str, id: &str) -> Value {
        let start = std::time::Instant::now();
        let reply = super::super::live::turn(db, args, question, id);
        self.observe(&reply, start.elapsed().as_millis() as u64);
        reply
    }

    fn observe(&mut self, reply: &Value, elapsed_ms: u64) {
        let meta = reply.get("generation").unwrap_or(&reply["provenance"]);
        self.data = json!({
            "elapsed_ms":elapsed_ms, "tokens":reply["tokens"].as_u64(), "calls":reply["calls"].as_u64(),
            "input_bytes":meta["brn_input_bytes"].as_u64(),
            "instructions_version":meta["instructions_version"].as_str(),
            "skill_version":meta["skill"]["version"].as_str(),
            "model":reply["model"].as_str(), "effort":reply["effort"].as_str(),
            "status":if reply.get("error").is_some() {"error"} else {"miss"}
        });
    }
}

pub(super) struct Report {
    path: PathBuf,
    data: Value,
}

impl Report {
    pub fn new(dir: &Path, suite: &str, client: &str, settings: &Value, scheduled: usize) -> Self {
        std::fs::create_dir_all(dir).unwrap();
        let started: String = rusqlite::Connection::open_in_memory()
            .unwrap()
            .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ','now')", [], |row| {
                row.get(0)
            })
            .unwrap();
        let prefix = format!(
            "{started}-{suite}-{client}-{}-{}-",
            settings["model"].as_str().unwrap(),
            settings["effort"].as_str().unwrap()
        )
        .replace(
            |c: char| !c.is_ascii_alphanumeric() && !".-".contains(c),
            "_",
        );
        let (_, path) = tempfile::Builder::new()
            .prefix(&prefix)
            .suffix(".json")
            .tempfile_in(dir)
            .unwrap()
            .keep()
            .unwrap();
        println!("Saving {}", path.display());
        let archive = concat!(
            include_str!("cases.json"),
            include_str!("articles.json"),
            include_str!("office.json"),
            include_str!("fixture.rs"),
            include_str!("../../../examples/order.eml")
        );
        let mut fixture = String::new();
        for byte in Sha256::digest(archive) {
            write!(fixture, "{byte:02x}").unwrap();
        }
        let report = Self {
            path,
            data: json!({
                "schema":1, "suite":suite, "started_utc":started, "client":client,
                "fixture":fixture,
                "model":settings["model"], "effort":settings["effort"],
                "app_version":env!("CARGO_PKG_VERSION"), "revision":env!("BRN_BUILD_REVISION"),
                "scheduled":scheduled, "complete":false, "passed":0, "cases":{}
            }),
        };
        report.save();
        report
    }

    fn save(&self) {
        let mut file = tempfile::NamedTempFile::new_in(self.path.parent().unwrap()).unwrap();
        serde_json::to_writer_pretty(&mut file, &self.data).unwrap();
        file.persist(&self.path).unwrap();
    }

    pub fn record(&mut self, id: &str, section: &str, group: &str, ok: bool, attempt: Attempt) {
        let mut row = attempt.data;
        if row.is_null() {
            row = json!({"status":"blocked"});
        } else if row["status"] != "error" {
            // A report must describe the model and effort that actually ran.
            for key in ["model", "effort"] {
                assert_eq!(row[key], self.data[key], "Unexpected {key} for {id}");
            }
            if ok {
                row["status"] = json!("pass");
                self.data["passed"] = json!(self.data["passed"].as_u64().unwrap() + 1);
            }
        }
        row["section"] = json!(section);
        row["group"] = json!(group);
        row["checks"] = attempt.checks;
        assert!(
            self.data["cases"]
                .as_object_mut()
                .unwrap()
                .insert(id.into(), row)
                .is_none()
        );
        self.save();
    }

    pub fn finish(&mut self, gains: usize, losses: usize, incomplete: usize) {
        let rows = self.data["cases"].as_object().unwrap();
        assert_eq!(self.data["scheduled"], rows.len());
        let mut totals = std::collections::BTreeMap::new();
        for section in ["chat", "writing", "originals", "wiki", "both", "all"] {
            let attempts: Vec<_> = rows
                .values()
                .filter(|r| {
                    r["elapsed_ms"].is_number() && (section == "all" || r["section"] == section)
                })
                .collect();
            if attempts.is_empty() && section != "all" {
                continue;
            }
            let elapsed = attempts
                .iter()
                .filter_map(|r| r["elapsed_ms"].as_u64())
                .sum::<u64>();
            let mut usage = json!({"attempts":attempts.len(),"elapsed_ms":elapsed});
            for name in ["tokens", "calls"] {
                let values = attempts.iter().filter_map(|r| r[name].as_u64());
                let count = values.clone().count();
                usage[name] = json!((count > 0).then(|| values.sum::<u64>()));
                usage[format!("{name}_reported")] = json!(count);
            }
            println!("{section} {usage}");
            totals.insert(section, usage);
        }
        self.data["usage"] = totals.remove("all").unwrap();
        self.data["usage_by_section"] = json!(totals);
        self.data["both_vs_originals"] =
            json!({"gained":gains,"lost":losses,"incomplete":incomplete});
        self.data["complete"] = json!(true);
        self.save();
        println!("Saved {}", self.path.display());
    }
}

#[test]
fn each_record_survives_reopen_without_saving_provider_text() {
    let dir = tempfile::tempdir().unwrap();
    let settings = json!({"model":"sample/v1", "effort":"medium"});
    let mut report = Report::new(dir.path(), "screen", "codex", &settings, 3);
    let path = report.path.clone();
    let read = || -> Value {
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("SECRET"));
        serde_json::from_str(&text).unwrap()
    };
    let mut turn = Attempt::default();
    turn.observe(
        &json!({
            "answer":"SECRET", "model":"sample/v1", "effort":"medium", "tokens":78, "calls":2,
            "provenance":{"instructions_version":"guide-v1","instructions":"SECRET",
            "skill":{"version":"skill-v2","text":"SECRET"}}
        }),
        1500,
    );
    report.record("first", "writing", "create", true, turn);
    let early = read();
    assert_eq!(early["complete"], false);
    assert_eq!(early["cases"]["first"]["skill_version"], "skill-v2");
    let mut error = Attempt::default();
    error.observe(&json!({"error":"agent", "message":"SECRET"}), 500);
    report.record("bad", "chat", "preferences", false, error);
    report.record("later", "chat", "conversation", false, Attempt::default());
    report.finish(1, 0, 0);
    let saved = read();
    assert_eq!(saved["complete"], true);
    assert_eq!(saved["passed"], 1);
    assert_eq!(saved["model"], "sample/v1");
    assert_eq!(saved["cases"]["first"]["instructions_version"], "guide-v1");
    assert_eq!(saved["cases"]["bad"]["status"], "error");
    assert!(saved["cases"]["bad"]["tokens"].is_null());
    assert_eq!(saved["cases"]["later"]["status"], "blocked");
    assert_eq!(saved["usage"]["elapsed_ms"], 2000);
    assert_eq!(saved["usage"]["attempts"], 2);
    assert_eq!(saved["usage"]["tokens"], 78);
    assert_eq!(saved["usage"]["tokens_reported"], 1);
    let other = Report::new(dir.path(), "screen", "codex", &settings, 3);
    assert_ne!(other.path, report.path);
    assert_eq!(read(), saved);
}
