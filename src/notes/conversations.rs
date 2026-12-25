//! Conversations are local history. They never enter note search, attention,
//! article inputs or agent tools. A remembered sentence has its own note.
use super::{Error, Notes};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

use super::{Quote, Relation, Source};

#[derive(Serialize, Deserialize)]
pub struct Exchange {
    pub question: String,
    // UTF-8 byte boundary in the saved question. A quotation can include
    // an earlier model answer even when it carries no source comparison.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote_start: Option<usize>,
    pub answer: String,
    pub agent: String,
    pub model: String,
    pub effort: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<Source>,
    // Local to the running turn. Never replay a tool call when resuming.
    #[serde(default, skip_serializing)]
    pub pending_memory: Option<super::memory::Draft>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub opened: Vec<Source>,
    // Local save order when the library question began. A restricted
    // selection cannot acquire a newly imported message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<i64>,
    // Both endpoints of an intact comparison attached by the owner.
    // Quoted lines never grant read or edit access to either revision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison: Option<Quote>,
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
    pub fn own_words(&self) -> &str {
        self.quote_start
            .and_then(|i| self.question.get(..i))
            .or_else(|| {
                let quote = self.comparison.as_ref()?;
                self.question.strip_suffix(quote.text.trim_end())
            })
            .unwrap_or(&self.question)
            .trim()
    }

    pub fn sources(&self) -> impl Iterator<Item = &Source> {
        self.opened.iter().chain(
            self.comparison
                .iter()
                .flat_map(|q| &q.versions)
                .filter(|s| !self.opened.contains(s)),
        )
    }

    // Parse the answer once even if a broad investigation opened many notes.
    pub fn citations(&self) -> impl Fn(&Source) -> bool + '_ {
        let cited: BTreeSet<_> = crate::references::in_text(&self.answer)
            .filter_map(|(k, r)| Some((k, r?)))
            .collect();
        move |s| cited.contains(&(s.key.as_str(), s.revision))
    }

    // A broad read may include unrelated notes. Prefer the actual citations,
    // falling back to opened evidence for answers with no matching citations.
    pub fn evidence(&self) -> Vec<&Source> {
        let cited = self.citations();
        // A cited historical comparison still depends on the revision
        // actually opened. An arbitrary old version in prose never counts.
        let compared = self
            .comparison
            .as_ref()
            .filter(|q| q.versions.iter().any(&cited))
            .and_then(Quote::key);
        let mut sources: Vec<_> = self
            .opened
            .iter()
            .filter(|s| cited(s) || compared == Some(s.key.as_str()))
            .collect();
        if sources.is_empty() {
            sources.extend(&self.opened);
        }
        sources
    }

    pub fn changed_sources(&self, db: &Notes) -> Result<BTreeMap<String, (i64, Relation)>, Error> {
        let mut changes = BTreeMap::new();
        let evidence = self.evidence();
        for source in &evidence {
            let (now, stale) = db.evidence_status(&source.key, source.revision)?;
            if now != source.revision {
                changes.insert(source.key.clone(), (now, Relation::Updated));
            }
            if let Some(through) = self.through {
                for reply in
                    Notes::replies_since(&db.0, &source.key, source.revision, Some(through))?
                {
                    changes
                        .entry(reply.key)
                        .or_insert((reply.revision, Relation::Reply));
                }
            }
            // An answer may compare an old summary with the corrected original.
            if stale {
                for i in db.changed_inputs(&source.key, source.revision)? {
                    if !evidence
                        .iter()
                        .any(|s| s.key == i.key && s.revision == i.current)
                    {
                        changes.insert(i.key, (i.current, Relation::Updated));
                    }
                }
            }
        }
        Ok(changes)
    }

    pub fn pending(&self) -> bool {
        (self.proposal.is_some() && self.applied.is_none())
            || (self.task.is_some() && self.tracked.is_none())
    }
}

#[derive(Default)]
pub struct Conversation {
    pub id: Option<i64>,
    pub scope: super::ChatScope,
    pub turns: Vec<Exchange>,
    pub temporary: bool,
    pub last_change: Option<super::Change>,
}

#[derive(Deserialize)]
struct Pair {
    question: String,
    answer: String,
}

#[derive(Serialize)]
pub struct Match {
    pub id: i64,
    pub turn: usize,
    pub preview: String,
}

impl Notes {
    // Decode one conversation at a time. Search only what the owner typed
    // and the agent answered, never model settings, warnings or linked notes.
    pub fn recall(
        &self,
        terms: &[String],
        scope: Option<&super::ChatScope>,
    ) -> Result<Vec<Match>, Error> {
        let terms = crate::text::clues(terms);
        let scope = scope.map(|scope| serde_json::to_string(scope).unwrap());
        let Some((needle, clues)) = terms.split_first() else {
            let mut stmt = self.0.prepare(
                "SELECT id, json_array_length(turns),
                   CASE WHEN ?1 IS NOT NULL THEN json_extract(turns, '$[#-1].question')
                     ELSE strftime('%m-%d %H:%M', updated, 'localtime') || '  ' ||
                       json_extract(turns, '$[0].question') ||
                       CASE WHEN json_array_length(turns) > 1
                         THEN '  ·  ' || json_extract(turns, '$[#-1].question') ELSE '' END
                   END
                 FROM conversations WHERE ?1 IS NULL OR scope=?1
                 ORDER BY updated DESC,id DESC",
            )?;
            return Ok(stmt
                .query_map([scope], |r| {
                    Ok(Match {
                        id: r.get(0)?,
                        turn: r.get::<_, u32>(1)? as usize,
                        preview: r.get(2)?,
                    })
                })?
                .collect::<Result<_, _>>()?);
        };
        let compare = crate::text::comparison(terms.iter().any(|q| !q.is_ascii()));
        let mut stmt = self.0.prepare(
            "SELECT id,turns FROM conversations WHERE ?1 IS NULL OR scope=?1
             ORDER BY updated DESC,id DESC",
        )?;
        let mut rows = stmt.query([scope])?;
        let mut matches = Vec::new();
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            let turns: Vec<Pair> = super::read_json(row, 1)?;
            for (i, pair) in turns.iter().enumerate().rev() {
                if let Some(preview) = [&pair.question, &pair.answer]
                    .into_iter()
                    .find_map(|s| crate::text::excerpt(s, needle, 12, 120))
                {
                    if !clues.is_empty() {
                        let q = compare(&pair.question);
                        let a = compare(&pair.answer);
                        if !clues
                            .iter()
                            .all(|term| q.contains(term) || a.contains(term))
                        {
                            continue;
                        }
                    }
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

    // Keep and Recall need a single saved answer. They do not need to
    // reconstruct the edit and task history of the whole conversation.
    pub fn exchange(
        &self,
        id: i64,
        turn: usize,
        scope: Option<&super::ChatScope>,
    ) -> Result<Option<Exchange>, Error> {
        let scope = scope.map(|scope| serde_json::to_string(scope).unwrap());
        self.0
            .query_row(
                "SELECT CASE WHEN ?2 IS NULL OR scope=?2 THEN json_extract(turns,?3) END
                 FROM conversations WHERE id=?1",
                rusqlite::params![id, scope, format!("$[{turn}]")],
                |r| super::optional_json(r, 0),
            )
            .optional()?
            .ok_or(Error::MissingConversation)
    }

    pub fn conversation(&self, id: i64) -> Result<Conversation, Error> {
        let (scope, mut turns): (_, Vec<Exchange>) = self
            .0
            .query_row(
                "SELECT scope, turns FROM conversations WHERE id = ?1",
                [id],
                |r| Ok((super::read_json(r, 0)?, super::read_json(r, 1)?)),
            )
            .optional()?
            .ok_or(Error::MissingConversation)?;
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
            scope,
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
        let number = chat.turns.len() as i64;
        let turn = chat.turns.last_mut().unwrap();
        let pending = turn.pending_memory.take();
        let scope = serde_json::to_string(&chat.scope).unwrap();
        let tx = rusqlite::Transaction::new_unchecked(
            &self.0,
            rusqlite::TransactionBehavior::Immediate,
        )?;
        let id = match chat.id {
            Some(id) => id,
            None => {
                tx.execute(
                    "INSERT INTO conversations(scope, turns) VALUES(?1, '[]')",
                    [&scope],
                )?;
                tx.last_insert_rowid()
            }
        };
        let mut item = serde_json::to_value(&*turn).unwrap();
        let memory = if let Some(draft) = pending
            && chat.scope.keys().is_none()
        {
            match draft.save(&tx, id, number, turn) {
                Ok(source) => {
                    item["memory"] = serde_json::json!(source);
                    Some(source)
                }
                Err(Error::Stale(_)) => {
                    turn.warnings.push("Memory changed or was edited by hand. Your answer was saved without changing the note.".into());
                    item["warnings"] = serde_json::json!(turn.warnings);
                    None
                }
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        let count = tx.execute(
            "UPDATE conversations SET updated = datetime('now'),
              turns = json_insert(turns, '$[#]', json(?1))
             WHERE id = ?2 AND scope = ?3 AND json_array_length(turns) = ?4",
            params![item.to_string(), id, scope, number - 1],
        )?;
        if count == 0 {
            return Err(Error::Stale("conversation".into()));
        }
        tx.commit()?;
        turn.memory = memory;
        chat.id = Some(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exchange(question: &str) -> Exchange {
        Exchange {
            question: question.into(),
            quote_start: None,
            answer: "Only a discussion".into(),
            agent: "codex".into(),
            model: "sample".into(),
            effort: "low".into(),
            generation: None,
            memory: None,
            pending_memory: None,
            through: None,
            opened: vec![],
            comparison: None,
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
        assert!(db.recall(&[], None).unwrap().is_empty());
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
        let title = &reopened.recall(&[], None).unwrap()[0].preview;
        assert!(title.contains("Start") && title.contains("First edit"));
        assert_eq!(saved.turns.len(), 2);
        assert_eq!(saved.turns[1].question, "First edit");
        assert!(reopened.search("discussion").unwrap().is_empty());
        assert!(reopened.recent().unwrap().is_empty());
        assert!(reopened.read("Start", None).is_err());
    }

    #[test]
    fn a_stale_chat_cannot_leave_an_orphan_memory() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        let mut a = Conversation::default();
        db.remember(&mut a, exchange("Start")).unwrap();
        let mut b = db.conversation(a.id.unwrap()).unwrap();
        db.remember(&mut b, exchange("What next?")).unwrap();
        let mut turn = exchange("I use a pencil.");
        turn.pending_memory = Some(
            serde_json::from_value(serde_json::json!({
                "key":"Memory · Tools","base":0,"words":"I use a pencil."
            }))
            .unwrap(),
        );
        assert!(matches!(db.remember(&mut a, turn), Err(Error::Stale(_))));
        let db = Notes::open(home.path()).unwrap();
        assert!(db.memories().unwrap().is_empty());
        assert!(db.latest("Memory · Tools").is_err());
    }
}
