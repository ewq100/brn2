//! State for one provider. Remember IDs and grade evidence here, never in
//! the provider prompt. All questions and withdrawals use the public CLI.
use super::{Case, Library, fixture, grade};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Session {
    history: BTreeMap<String, (String, Vec<Value>)>,
    saved: BTreeMap<String, String>,
    completed: BTreeSet<String>,
}

impl Session {
    pub fn ask(&mut self, agent: &str, db: &Library, case: &Case) -> bool {
        if let Some(id) = case
            .prerequisites()
            .find(|id| !self.completed.contains(*id))
        {
            println!("{} blocked by missing turn or memory for {id}", case.id);
            return false;
        }
        let sql = Connection::open(db.0.path().join("brn2.sqlite3")).unwrap();
        let checkpoint = fixture::last_save(&sql);
        if let Some(previous) = &case.forget {
            let (key, rev) = self.saved[previous].rsplit_once('@').unwrap();
            let current = db.run(&["read", key], "");
            if current["revision"] != rev.parse::<i64>().unwrap() {
                println!("{} cannot withdraw an already changed memory", case.id);
                return false;
            }
            db.run(&["memory", "forget", key, rev], "");
            let active = db.run(&["memory"], "");
            assert!(
                active["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|m| m["key"] != key)
            );
            fixture::stamp(&sql, case.month, checkpoint, None);
        }
        let before = fixture::last_save(&sql);
        let chat_count = || {
            sql.query_row("SELECT count(*) FROM conversations", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
        };
        let chats = chat_count();
        let mut args = vec!["chat", agent];
        let effort = std::env::var("BRN_EVAL_EFFORT").unwrap_or_default();
        if !effort.is_empty() {
            args.extend(["--effort", effort.as_str()]);
        }
        if let Some(previous) = &case.resume {
            args.extend(["resume", &self.history[previous].0]);
        } else if let Some(name) = &case.project {
            args.extend(["project", name]);
        } else if let Some(keys) = &case.only {
            args.push("only");
            args.extend(keys.iter().map(String::as_str));
        } else if case.temporary {
            args.push("temporary");
        }
        let prompt = case.prompt();
        let reply = super::super::live::turn(db, &args, &prompt, &case.id);
        let id = reply["conversation"].as_i64();
        fixture::stamp(&sql, case.month, checkpoint, id);
        let recorded = if case.temporary {
            id.is_none() && chat_count() == chats && reply["answer"].is_string()
        } else if let Some(id) = id {
            let id = id.to_string();
            let saved = db.run(&["chats", &id], "");
            let turns = saved["turns"].as_array().unwrap();
            let (last, prefix) = turns.split_last().unwrap();
            if let Some(previous) = &case.resume {
                assert_eq!(self.history[previous].0, id);
                assert_eq!(self.history[previous].1, prefix);
                assert_eq!(chats, chat_count());
            } else {
                assert!(prefix.is_empty());
                assert_eq!(chats + 1, chat_count());
            }
            assert_eq!(last["question"], prompt);
            for field in ["answer", "opened", "pages", "memory"] {
                assert_eq!(last[field], reply[field], "{} {field}", case.id);
            }
            assert_eq!(saved["project"].as_str(), case.project.as_deref());
            if case.project.is_some() {
                assert_eq!(saved["selection"], json!(["Crew card"]));
            } else {
                assert_eq!(saved["selection"], json!(case.only));
            }
            self.history.insert(case.id.clone(), (id, turns.clone()));
            true
        } else {
            false
        };

        let resolved = case.resolve(&self.saved);
        let mark = grade(&resolved, &reply);
        let writes = fixture::last_save(&sql) - before;
        let memory = match &case.learn {
            Some(words) => writes == 1 && self.check_memory(db, case, words, &reply),
            None => writes == 0 && reply.get("memory").is_none(),
        };
        if recorded && memory {
            self.completed.insert(case.id.clone());
        }
        let bytes = reply["generation"]["brn_input_bytes"].as_u64();
        let size_ok = case.resume.is_some()
            || bytes.is_some_and(|n| n.saturating_sub(prompt.len() as u64) <= 16_384);
        let ok = mark.passed() && recorded && memory && size_ok;
        println!(
            "  {} · passed={ok} · recorded={recorded} · memory={memory} · writes={writes} · input_bytes={bytes:?} · size_ok={size_ok} · opened={} · {mark:?}",
            case.id,
            reply["opened"].as_array().map_or(0, Vec::len)
        );
        if !mark.answer.opened && mark.scope {
            let seen = reply["opened"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| format!("{}@{}", r["key"].as_str().unwrap(), r["revision"]))
                .collect::<BTreeSet<_>>();
            let missing = resolved
                .sources()
                .into_iter()
                .filter(|s| !seen.contains(*s))
                .collect::<Vec<_>>();
            println!("  Missing evidence {missing:?}");
        }
        ok
    }

    fn check_memory(&mut self, db: &Library, case: &Case, words: &str, reply: &Value) -> bool {
        let memory = &reply["memory"];
        let (Some(key), Some(rev)) = (memory["key"].as_str(), memory["revision"].as_i64()) else {
            return false;
        };
        let listing = db.run(&["memory"], "");
        let matches = listing["items"].as_array().unwrap().iter().any(|m| {
            m["key"] == key
                && m["revision"] == rev
                && m["conversation"] == reply["conversation"]
                && m["turn"] == reply["turn"]
                && m["words"]
                    .as_str()
                    .is_some_and(|s| s.trim_end_matches('.') == words.trim_end_matches('.'))
        });
        if !matches {
            return false;
        }
        if let Some(old) = &case.corrects {
            let previous = format!("{key}@{}", rev - 1);
            if self.saved[old] != previous
                || !reply["opened"]
                    .as_array()
                    .is_some_and(|items| items.contains(&json!({"key":key,"revision":rev-1})))
            {
                return false;
            }
        } else if rev != 1 {
            return false;
        }
        self.saved.insert(case.id.clone(), format!("{key}@{rev}"));
        true
    }
}
