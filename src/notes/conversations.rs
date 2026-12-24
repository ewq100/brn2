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

impl Notes {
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
        let invalid = |e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
        };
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

// One read transaction freezes the library and review point for the turn. Keep input keys,
// import paths, original bytes and article-generation records out of the tools.
#[cfg(target_os = "macos")]
impl Notes {
    pub fn library_evidence(&self, scope: &mut crate::scope::Scope) -> Result<Value, Error> {
        use super::work::Status;
        use serde_json::json;
        let _snapshot = self.0.unchecked_transaction()?;
        let mut stmt = self.0.prepare(
            "SELECT r.key, r.revision, r.body, p.pages,
               EXISTS(SELECT 1 FROM inputs WHERE key=r.key AND revision=r.revision AND stale),
               w.data, json_extract(w.data,'$.by'),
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
        let mut outstanding = vec![];
        let mut waiting = 0;
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let revision: i64 = row.get(1)?;
            let text: String = row.get(2)?;
            let pages: Option<u32> = row.get(3)?;
            let changed: bool = row.get(4)?;
            let mut item = json!({"key":key, "revision":revision});
            if let Some(saved) = row.get::<_, Option<String>>(7)? {
                item["saved_local"] = json!(saved);
            }
            if let Some(status) = super::work::Work::read_status(row.get(5)?, changed)? {
                item["work_status"] = json!(status);
                if !matches!(status, Status::Done | Status::Cancelled) {
                    if status == Status::Waiting {
                        waiting += 1;
                    }
                    outstanding.push((key.clone(), status, row.get::<_, Option<String>>(6)?));
                }
            }
            item["text"] = Value::String(text);
            if let Some(pages) = pages {
                item["pdf"] = json!({"pages":pages});
            }
            if changed {
                item["stale_inputs"] = json!(true);
                if stale.len() < 10 {
                    stale.push(key.clone());
                }
            }
            if recent.len() < 10 || key == "brief" {
                recent.push(key);
            }
            scope.add(item);
        }
        // Use the same priority as My work so an older overdue commitment
        // is not displaced by a batch of new undated tasks.
        outstanding.sort_by(|a, b| {
            a.1.priority(a.2.as_deref())
                .cmp(&b.1.priority(b.2.as_deref()))
        });
        let count = outstanding.len();
        let keys: Vec<_> = outstanding
            .into_iter()
            .take(30)
            .map(|(key, status, _)| (key, status))
            .collect();
        let mut work = json!({"count":count,"keys_and_status":keys});
        if count > keys.len() {
            work["partial"] = json!(true);
            work["waiting"] = json!(waiting);
        }
        let changes = self.changes_in_snapshot(super::catchup::Period::New)?;
        Ok(
            json!({"count":scope.len(),"recent_and_brief":recent,"stale_examples":stale,
            "outstanding_work":work,"since_review":changes.overview()}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn exchange(question: &str) -> Exchange {
        Exchange {
            question: question.into(),
            answer: "Only a discussion".into(),
            agent: "codex".into(),
            model: "sample".into(),
            effort: "low".into(),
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
