//! Exercise the real article command. Reopen what BRN saved before deciding
//! whether a later reader can rely on this page as evidence.
use super::{Library, fixture, report::Attempt, wiki::Article};
use rusqlite::Connection;
use serde_json::{Value, json};

fn latest(db: &Connection, key: &str) -> i64 {
    db.query_row(
        "SELECT coalesce(max(revision),0) FROM revisions WHERE key=?1",
        [key],
        |r| r.get(0),
    )
    .unwrap()
}

// The offline path has only the repository's scripted client on PATH.
// It cannot use an installed client, account or the owner's configuration.
pub(super) fn scripted(
    db: &Library,
    args: &[&str],
    prompt: &str,
    keys: &[&str],
    answer: &str,
) -> Value {
    use std::{fs, os::unix::fs::PermissionsExt, process::Command};
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let client = dir.join("codex");
    fs::write(&client, include_str!("../../common/codex.sh")).unwrap();
    fs::set_permissions(client, fs::Permissions::from_mode(0o700)).unwrap();
    let read = json!({"id":10,"method":"item/tool/call","params":{"tool":"read","arguments":{"keys":keys}}});
    let result =
        json!({"method":"item/completed","params":{"item":{"phase":"final_answer","text":answer}}});
    fs::write(dir.join("read"), format!("{read}\n")).unwrap();
    fs::write(dir.join("answer"), format!("{result}\n")).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_brn2"));
    cmd.env_clear().env("PATH", dir).env("HOME", dir);
    db.execute(cmd, args, prompt, false)
}

impl Article {
    pub fn exists(&self, db: &Library) -> bool {
        let sql = Connection::open(db.0.path().join("brn2.sqlite3")).unwrap();
        latest(&sql, &self.page) > 0
    }

    pub fn current(&self, db: &Library) -> bool {
        self.inspect(db).0
    }

    fn inspect(&self, db: &Library) -> (bool, Value) {
        let sql = Connection::open(db.0.path().join("brn2.sqlite3")).unwrap();
        if latest(&sql, &self.page) != self.version {
            return (false, json!({"expected_revision":false}));
        }
        let note = db.run(&["read", &self.page], "");
        let sources = db.run(&["sources", &self.page], "");
        let inputs = self.inputs();
        let bound = sources["inputs"].as_array().is_some_and(|items| {
            items.len() == inputs.len()
                && inputs
                    .iter()
                    .all(|(k, v)| items.contains(&json!({"key":k, "used":v, "current":v})))
        });
        let body = note["text"].as_str().unwrap();
        let mark = self.check(body);
        let fresh = note.get("stale_inputs").is_none()
            && sources["provenance"]["written_revision"] == self.version
            && sources.get("citation_issues").is_none();
        println!(
            "  {}@{} {mark:?} current={fresh} inputs={bound} bytes={}",
            self.page,
            self.version,
            body.len()
        );
        (
            mark.passed() && fresh && bound,
            json!({"grade":mark,"fresh":fresh,"inputs":bound}),
        )
    }

    pub fn write(&self, db: &Library, agent: Option<&str>, attempt: &mut Attempt) -> bool {
        let sql = Connection::open(db.0.path().join("brn2.sqlite3")).unwrap();
        let changes = self.kind != "unchanged";
        let base = self.version - i64::from(changes);
        let selection = self.selection();
        for (key, &expected) in std::iter::once((&self.page, &base)).chain(&selection) {
            let actual = latest(&sql, key);
            if actual != expected {
                let reason = format!("{key} (expected revision {expected}, found {actual})");
                attempt.checks = json!({"expected_revisions":false,"blocked_by":reason});
                println!("{} blocked by {reason}", self.id);
                return false;
            }
        }
        let previous = (base > 0).then(|| db.run(&["read", &self.page], "")["text"].clone());
        let keys: Vec<_> = selection.keys().map(String::as_str).collect();
        let before = fixture::last_save(&sql);
        let mut args = vec!["article", agent.unwrap_or("codex")];
        args.push(&self.page);
        args.extend(&keys);
        let prompt = self.prompt();
        let reply = if agent.is_some() {
            attempt.turn(db, &args, &prompt, &self.id)
        } else {
            let answer = if changes {
                self.body()
            } else {
                "UNCHANGED".to_owned()
            };
            scripted(db, &args, &prompt, &keys, &answer)
        };
        fixture::stamp(&sql, self.month, before, None);
        let writes = fixture::last_save(&sql) - before;
        let opened = reply["opened"].as_array().is_some_and(|items| {
            items.len() == selection.len()
                && selection
                    .iter()
                    .all(|(k, v)| items.contains(&json!({"key":k,"revision":v})))
        });
        let retained = previous
            .is_none_or(|old| db.run(&["read", &self.page, &base.to_string()], "")["text"] == old);
        let (saved, stored) = self.inspect(db);
        let count = writes == i64::from(changes);
        let revision = reply["revision"] == self.version;
        let changed = reply["changed"] == changes;
        attempt.checks = json!({
            "saved":stored, "opened":opened, "history":retained,
            "write_count":count, "revision":revision, "changed":changed
        });
        println!(
            "  {} writes={writes} opened={opened} history={retained}",
            self.id
        );
        saved && retained && opened && count && revision && changed
    }
}
