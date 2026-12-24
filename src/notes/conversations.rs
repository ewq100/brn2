//! Conversations are local history. They never enter note search, attention,
//! article inputs or agent tools. Only completed question/answer pairs belong here.
use super::{Error, Notes};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    pub key: String,
    pub revision: i64,
}

#[derive(Serialize, Deserialize)]
pub struct Exchange {
    pub question: String,
    pub answer: String,
    pub agent: String,
    pub model: String,
    pub effort: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<Value>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub opened: Vec<Source>,
    #[serde(default)]
    pub pages: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<super::Proposal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<super::work::Draft>,
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub tracked: Option<String>,
    // Derived exclusively from committed document revisions on load.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub applied: Option<i64>,
}

impl Exchange {
    pub fn pending(&self) -> bool {
        (self.proposal.is_some() && self.applied.is_none())
            || (self.task.is_some() && self.tracked.is_none())
    }
}

#[derive(Default)]
pub struct Conversation {
    pub id: Option<i64>,
    // None grants read-only library discovery. An explicit selection stays
    // restricted even after a restart or if another note appears in the inbox.
    pub selection: Option<Vec<String>>,
    pub turns: Vec<Exchange>,
    pub temporary: bool,
    pub last_change: Option<super::Change>,
}

#[derive(Serialize)]
pub struct Match {
    pub id: i64,
    pub turn: usize,
    pub preview: String,
}

fn invalid(e: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
}

impl Notes {
    // Decode one conversation at a time. Search only what the owner typed
    // and the agent answered, never model settings, warnings or linked notes.
    pub fn recall(&self, query: &str) -> Result<Vec<Match>, Error> {
        #[derive(Deserialize)]
        struct Pair {
            question: String,
            answer: String,
        }
        let needle = query.trim().to_lowercase();
        let mut stmt = self
            .0
            .prepare("SELECT id,turns FROM conversations ORDER BY updated DESC,id DESC")?;
        let mut rows = stmt.query([])?;
        let mut matches = Vec::new();
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            let turns: Vec<Pair> =
                serde_json::from_slice(row.get_ref(1)?.as_bytes().map_err(rusqlite::Error::from)?)
                    .map_err(invalid)?;
            for (i, pair) in turns.iter().enumerate().rev() {
                if let Some(preview) = [&pair.question, &pair.answer]
                    .into_iter()
                    .find_map(|s| crate::text::excerpt(s, &needle, 12, 120))
                {
                    matches.push(Match {
                        id,
                        turn: i + 1,
                        preview,
                    });
                }
            }
        }
        Ok(matches)
    }

    pub fn conversations(&self) -> Result<Vec<(i64, String)>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT id, strftime('%m-%d %H:%M', updated, 'localtime') || '  ' ||
               json_extract(turns, '$[0].question') ||
               CASE WHEN json_array_length(turns) > 1
                 THEN '  ·  ' || json_extract(turns, '$[#-1].question') ELSE '' END
             FROM conversations ORDER BY updated DESC, id DESC",
        )?;
        Ok(stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    }

    pub fn conversation(&self, id: i64) -> Result<Conversation, Error> {
        let (scope, turns): (String, String) = self
            .0
            .query_row(
                "SELECT scope, turns FROM conversations WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(Error::MissingConversation)?;
        let mut turns: Vec<Exchange> = serde_json::from_str(&turns).map_err(invalid)?;
        let last_change = self.conversation_changes(id, &mut turns)?;
        if turns.iter().any(|t| t.task.is_some()) {
            let mut query = self.0.prepare(
                "SELECT key,json_extract(data,'$.suggested_in[1]') FROM work_records
                 WHERE revision=1 AND json_extract(data,'$.suggested_in[0]')=?1",
            )?;
            let mut rows = query.query([id])?;
            while let Some(row) = rows.next()? {
                let n = row.get::<_, u32>(1)? as usize;
                if let Some(t) = n.checked_sub(1).and_then(|i| turns.get_mut(i)) {
                    t.tracked = Some(row.get(0)?);
                }
            }
        }
        Ok(Conversation {
            id: Some(id),
            selection: serde_json::from_str(&scope).map_err(invalid)?,
            turns,
            last_change,
            temporary: false,
        })
    }

    // Append only if this is still the conversation the owner read. A second
    // terminal can never replace an exchange or attach it to unseen context.
    #[cfg(any(target_os = "macos", test))]
    pub fn remember(&self, chat: &mut Conversation, turn: Exchange) -> Result<(), Error> {
        use rusqlite::params;

        chat.turns.push(turn);
        if chat.temporary {
            return Ok(());
        }
        let item = serde_json::to_string(chat.turns.last().unwrap()).unwrap();
        let scope = serde_json::to_string(&chat.selection).unwrap();
        if let Some(id) = chat.id {
            let count = self.0.execute(
                "UPDATE conversations SET updated = datetime('now'),
                  turns = json_insert(turns, '$[#]', json(?1))
                 WHERE id = ?2 AND scope = ?3 AND json_array_length(turns) = ?4",
                params![item, id, scope, chat.turns.len() as i64 - 1],
            )?;
            if count == 0 {
                return Err(Error::Stale("conversation".into()));
            }
        } else {
            self.0.execute(
                "INSERT INTO conversations(scope, turns) VALUES(?1, json_array(json(?2)))",
                params![scope, item],
            )?;
            chat.id = Some(self.0.last_insert_rowid());
        }
        Ok(())
    }
}

// One read transaction freezes the library and review point. The client can
// follow corrections after a read. File paths and original bytes stay local.
#[cfg(target_os = "macos")]
impl Notes {
    pub fn library_tool(&self, scope: &mut crate::scope::Scope, tool: &str, args: &Value) -> Value {
        let mut result = scope.call_in(Some(&self.0), tool, args);
        // Link a stale answer to the revisions visible when this turn began.
        // Restricted turns never enter here. A hint is not an opened source.
        if let Some(notes) = result.get_mut("notes").and_then(Value::as_array_mut) {
            for note in notes.iter_mut().filter(|n| n["stale"] == true) {
                let key = note["key"].as_str().unwrap();
                let revision = note["revision"].as_i64().unwrap();
                let Ok(changes) = self.changed_inputs(key, revision) else {
                    note["newer_sources_incomplete"] = Value::Bool(true);
                    continue;
                };
                let mut hints = changes.into_iter().filter_map(|mut change| {
                    change.current = scope.revision(&change.key)?;
                    (change.current > change.used).then(|| crate::input_json(&change))
                });
                let items = hints.by_ref().take(crate::scope::READ_LIMIT).collect();
                if hints.next().is_some() {
                    note["newer_sources_incomplete"] = Value::Bool(true);
                }
                note["newer_sources"] = items;
            }
        }
        result
    }

    pub fn library_evidence(&self, scope: &mut crate::scope::Scope) -> Result<Value, Error> {
        use serde_json::json;
        let _snapshot = self.0.unchecked_transaction()?;
        let tasks = self.work_list()?;
        let statuses: std::collections::BTreeMap<_, _> = tasks
            .iter()
            .map(|task| (task.key.as_str(), task.status))
            .collect();
        let mut stmt = self.0.prepare(
            "SELECT r.key, r.revision, CASE WHEN p.pages>1 THEN octet_length(r.body) ELSE 0 END, p.pages,
               EXISTS(SELECT 1 FROM inputs WHERE key=r.key AND revision=r.revision AND stale),
               strftime('%Y-%m-%d %H:%M',coalesce(l.recorded_at,w.recorded_at),'localtime')
             FROM revisions r JOIN (SELECT key, max(revision) AS revision FROM revisions GROUP BY key)
             USING(key, revision) LEFT JOIN pdf_documents p USING(key, revision)
             LEFT JOIN work_records w USING(key, revision)
             LEFT JOIN revision_log l USING(key,revision)
             ORDER BY r.rowid DESC",
        )?;
        let mut rows = stmt.query([])?;
        let mut recent = Vec::new();
        let mut stale = Vec::new();
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let revision: i64 = row.get(1)?;
            let size = row.get::<_, u32>(2)? as usize;
            let pages: Option<u32> = row.get(3)?;
            let changed: bool = row.get(4)?;
            let mut item = json!({"key":key, "revision":revision});
            if let Some(saved) = row.get::<_, Option<String>>(5)? {
                item["saved_local"] = json!(saved);
            }
            if let Some(status) = statuses.get(key.as_str()) {
                item["work_status"] = json!(status);
            }
            if let Some(pages) = pages {
                item["pdf"] = json!({"pages":pages});
            }
            if changed {
                item["stale"] = json!(true);
                if stale.len() < 10 {
                    stale.push(key.clone());
                }
            }
            scope.register(key.clone(), item, size);
            if recent.len() < 10 || key == "brief" {
                recent.push(key);
            }
        }
        let work = super::work::overview(&tasks);
        let changes = self.changes_in_snapshot(super::catchup::Period::New, tasks, false)?;
        Ok(
            json!({"count":scope.len(),"recent_and_brief":recent,"stale_examples":stale,
            "outstanding_work":work,"since_review":changes.overview()}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn correction_hints_stop_at_the_turn_boundary() {
        use serde_json::json;
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Port',1,'old'),('Day',1,'old'),('Guide',1,'summary');
           INSERT INTO revision_inputs VALUES ('Guide',1,'Port',1),('Guide',1,'Day',1);
           INSERT INTO revisions VALUES ('Port',2,'first correction');",
        )
        .unwrap();
        let mut scope = crate::scope::Scope::default();
        db.library_evidence(&mut scope).unwrap();
        db.0.execute_batch("INSERT INTO revisions VALUES ('Port',3,'late'),('Day',2,'late')")
            .unwrap();
        let answer = db.library_tool(&mut scope, "read", &json!({"keys":["Guide"]}));
        assert_eq!(
            answer["notes"][0]["newer_sources"],
            json!([{"key":"Port","used":1,"current":2}])
        );
        assert_eq!(scope.opened.len(), 1);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn library_search_read_and_backlinks_keep_the_revisions_seen_before_a_late_edit() {
        use serde_json::json;
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Cedar',1,'22:40'),('Link',1,'See [[Cedar]]');",
        )
        .unwrap();
        let mut scope = crate::scope::Scope::default();
        db.library_evidence(&mut scope).unwrap();
        let second = Notes::open(home.path()).unwrap();
        second
            .0
            .execute_batch(
                "INSERT INTO revisions VALUES ('Cedar',2,'22:55'), ('Link',2,'Newer'),
             ('Unseen',1,'[[Cedar]]');",
            )
            .unwrap();
        let mut ask = |tool, args| db.library_tool(&mut scope, tool, &args);
        assert_eq!(
            ask("search", json!({"query":"22:55"})),
            json!({"matches":[]})
        );
        assert_eq!(
            ask("search", json!({"query":"22:40"}))["matches"],
            json!([{"key":"Cedar","revision":1}])
        );
        assert_eq!(
            ask("read", json!({"keys":["Unseen"]}))["error"],
            "unavailable"
        );
        let response = ask("read", json!({"keys":["Cedar"]}));
        assert_eq!(response["notes"][0]["text"], "22:40");
        assert_eq!(response["notes"][0]["backlinks"], json!(["Link"]));
        assert_eq!(scope.opened.len(), 1);
        assert_eq!(scope.opened["Cedar"], 1);
    }

    fn exchange(question: &str) -> Exchange {
        Exchange {
            question: question.into(),
            answer: "Only a discussion".into(),
            agent: "codex".into(),
            model: "sample".into(),
            effort: "low".into(),
            generation: None,
            opened: vec![],
            warnings: vec![],
            pages: vec![],
            proposal: None,
            applied: None,
            task: None,
            tracked: None,
        }
    }
    #[test]
    fn temporary_and_concurrent_exchanges_do_not_replace_history() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        let mut private = Conversation {
            temporary: true,
            ..Default::default()
        };
        db.remember(&mut private, exchange("In memory")).unwrap();
        assert_eq!(private.turns[0].question, "In memory");
        assert!(db.conversations().unwrap().is_empty());
        let mut left = Conversation::default();
        db.remember(&mut left, exchange("Start")).unwrap();
        let mut right = db.conversation(left.id.unwrap()).unwrap();
        db.remember(&mut left, exchange("First edit")).unwrap();
        assert!(matches!(
            db.remember(&mut right, exchange("Late answer")),
            Err(Error::Stale(_))
        ));
        let mut reopened = Notes::open(home.path()).unwrap();
        let saved = reopened.conversation(left.id.unwrap()).unwrap();
        let title = &reopened.conversations().unwrap()[0].1;
        assert!(title.contains("Start") && title.contains("First edit"));
        assert_eq!(saved.turns.len(), 2);
        assert_eq!(saved.turns[1].question, "First edit");
        assert!(reopened.search("discussion").unwrap().is_empty());
        assert!(reopened.recent().unwrap().is_empty());
        assert!(reopened.read("Start", None).is_err());
    }
}
