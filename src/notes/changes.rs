//! A proposal is inert text. Only the owner's Apply action reaches commit.
//! Offsets are byte positions in one immutable revision, never fuzzy matches.
use super::{Conversation, Edit, Error, Exchange, Kind, Note, Notes, Source};
use crate::Failure;
use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Serialize, Deserialize)]
pub struct Proposal {
    pub key: String,
    pub base: i64,
    pub offset: usize,
    pub before: String,
    pub after: String,
    pub reason: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Change {
    pub key: String,
    pub revision: i64,
    pub reason: String,
    pub app_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_revision: Option<String>,
    pub undo: bool,
    pub writer: Option<Value>,
    pub opened: Vec<Source>,
    offset: usize,
    before_len: usize,
    after_len: usize,
}

fn invalid(message: &str) -> Failure {
    (2, "input", message.to_owned())
}

impl Conversation {
    pub fn undoable(&self) -> Option<&Change> {
        self.last_change
            .as_ref()
            .filter(|c| !c.undo && self.allows(&c.key))
    }

    pub fn allows(&self, key: &str) -> bool {
        self.scope
            .keys()
            .is_none_or(|keys| keys.iter().any(|k| k == key))
    }

    pub fn proposal(&self, turn: usize) -> Result<&Proposal, Failure> {
        self.turns
            .get(turn)
            .and_then(|t| t.proposal.as_ref())
            .ok_or_else(|| invalid("Choose a turn with an edit suggestion."))
    }
}

impl Note {
    pub fn stale(&self) -> bool {
        self.inputs.iter().any(|i| i.stale)
    }

    pub fn editable(&self) -> bool {
        self.pdf.is_none() && self.hash.is_none() && self.work_status.is_none()
    }
}

impl Proposal {
    pub fn range(&self, note: &Note) -> Result<std::ops::Range<usize>, Failure> {
        if !note.editable() {
            if note.work_status.is_some() {
                return Err(Failure::from(super::Error::ManagedWork));
            }
            return Err(invalid(
                "Email and PDF originals are read-only. Edit a note instead.",
            ));
        }
        let end = self
            .offset
            .checked_add(self.before.len())
            .ok_or_else(crate::usage)?;
        if note.revision != self.base || note.text.get(self.offset..end) != Some(&self.before) {
            return Err(invalid("The quoted passage does not match this revision."));
        }
        Ok(self.offset..end)
    }

    pub fn replace(&self, note: &Note) -> Result<String, Failure> {
        let range = self.range(note)?;
        if self.before == self.after {
            return Err(invalid("No change yet. Edit the wording first."));
        }
        if [&self.after, &self.reason].iter().any(|s| {
            s.replace("\r\n", "\n")
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        }) {
            return Err(invalid("Remove control characters before reviewing."));
        }
        let mut text = note.text.clone();
        text.replace_range(range, &self.after);
        if text.trim().is_empty() {
            return Err(invalid("An edit cannot erase the entire document."));
        }
        Ok(text)
    }
}

impl Change {
    pub(super) fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        super::read_json(row, 0)
    }

    pub fn reverse(&self, db: &mut Notes) -> Result<Proposal, Failure> {
        if self.undo {
            return Err(invalid("The last change was already undone."));
        }
        let passage = |db: &mut Notes, revision: i64, size: usize| {
            let note = db.read(&self.key, Some(revision))?;
            note.text
                .get(self.offset..self.offset.saturating_add(size))
                .map(str::to_owned)
                .ok_or_else(|| invalid("Invalid passage in history."))
        };
        Ok(Proposal {
            key: self.key.clone(),
            base: self.revision,
            offset: self.offset,
            before: passage(db, self.revision, self.after_len)?,
            after: passage(db, self.revision - 1, self.before_len)?,
            reason: format!("Restore the text from v{}.", self.revision - 1),
        })
    }
}

impl Notes {
    // Exclude originals and PDF extractions using their metadata. Opening
    // a picker should not load every document's contents.
    pub fn editable_keys(&self) -> Result<Vec<String>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT key FROM heads
             LEFT JOIN mail_sources USING (key,revision)
             LEFT JOIN pdf_documents USING (key,revision)
             LEFT JOIN work_records USING (key,revision)
             WHERE mail_sources.key IS NULL AND pdf_documents.key IS NULL AND work_records.key IS NULL ORDER BY key",
        )?;
        Ok(stmt
            .query_map([], |row| row.get(0))?
            .collect::<Result<_, _>>()?)
    }

    pub(super) fn conversation_changes(
        &self,
        id: i64,
        turns: &mut [Exchange],
    ) -> Result<Option<Change>, Error> {
        let mut edits = self
            .0
            .prepare("SELECT details FROM document_edits WHERE conversation=?1 ORDER BY rowid")?;
        let mut last = None;
        for row in edits.query_map([id], Change::from_row)? {
            let change = row?;
            if let Some(writer) = &change.writer
                && let Some(number) = writer["turn"].as_u64()
                && let Some(index) = number.checked_sub(1)
                && let Some(turn) = turns.get_mut(index as usize)
                && let Some(p) = &turn.proposal
                && p.key == change.key
                && p.base.checked_add(1) == Some(change.revision)
            {
                turn.applied = Some(change.revision);
            }
            last = Some(change);
        }
        Ok(last)
    }

    pub(super) fn change(
        tx: &rusqlite::Connection,
        key: &str,
        revision: i64,
    ) -> Result<Option<Change>, Error> {
        Ok(tx
            .query_row(
                "SELECT details FROM document_edits WHERE key=?1 AND revision=?2",
                (key, revision),
                Change::from_row,
            )
            .optional()?)
    }

    pub fn apply_passage(
        &mut self,
        chat: &mut Conversation,
        p: &Proposal,
        turn: Option<usize>,
    ) -> Result<i64, Failure> {
        if !chat.allows(&p.key) {
            return Err(invalid("Outside this conversation's scope."));
        }
        let note = self.read(&p.key, Some(p.base))?;
        let body = p.replace(&note)?;
        let mut guards: &[Source] = &[];
        let writer = if let Some(i) = turn {
            let original = chat.proposal(i)?;
            let author = &chat.turns[i];
            if (
                original.key.as_str(),
                original.base,
                original.offset,
                &original.before,
            ) != (p.key.as_str(), p.base, p.offset, &p.before)
                || !author
                    .opened
                    .iter()
                    .any(|s| s.key == p.key && s.revision == p.base)
                || author.opened.iter().any(|s| !chat.allows(&s.key))
            {
                return Err(invalid("The suggestion does not match its opened sources."));
            }
            guards = &author.opened;
            let mut writer = json!({"agent":author.agent,"model":author.model,"effort":author.effort,
                "edited_by_owner":original.after!=p.after});
            if let Some(record) = &author.generation {
                for field in ["app_version", "build_revision", "instructions_version"] {
                    writer[field] = record[field].clone();
                }
            }
            if !chat.temporary {
                writer["turn"] = json!(i + 1);
                writer["pages"] = json!(author.pages);
            }
            Some(writer)
        } else {
            None
        };
        let change = Change {
            key: p.key.clone(),
            revision: p.base.checked_add(1).ok_or_else(crate::usage)?,
            app_version: env!("CARGO_PKG_VERSION").into(),
            build_revision: Some(env!("BRN_BUILD_REVISION").into()),
            reason: if chat.temporary {
                "Applied from a temporary conversation.".into()
            } else {
                p.reason.clone()
            },
            writer,
            opened: if chat.temporary {
                vec![]
            } else {
                guards.to_vec()
            },
            undo: false,
            offset: p.offset,
            before_len: p.before.len(),
            after_len: p.after.len(),
        };
        let id = chat.id.filter(|_| !chat.temporary);
        let revision = self.save_change(&note, body, &change, id, guards, false)?;
        if let Some(i) = turn {
            chat.turns[i].applied = Some(revision);
        }
        chat.last_change = Some(change);
        Ok(revision)
    }

    // A direct owner edit has no client, conversation or suggested wording.
    // Only a reviewed plain note may adopt the source versions shown on screen.
    pub fn revise(&mut self, key: &str, note: &Note, body: &str) -> Result<i64, Failure> {
        if !note.editable() || body.trim().is_empty() {
            return Err(invalid("Choose an editable note and keep some text."));
        }
        let reviewed = note.stale();
        if reviewed && (note.is_article || note.inputs.iter().any(|i| !i.pages.is_empty())) {
            return Err(invalid("Update the article to review its evidence."));
        }
        let change = Change {
            key: key.to_owned(),
            revision: note.revision.checked_add(1).ok_or_else(crate::usage)?,
            app_version: env!("CARGO_PKG_VERSION").into(),
            build_revision: Some(env!("BRN_BUILD_REVISION").into()),
            reason: if reviewed {
                "Reviewed changed sources."
            } else {
                "Edited in Library."
            }
            .into(),
            writer: None,
            opened: vec![],
            undo: false,
            offset: 0,
            before_len: note.text.len(),
            after_len: body.len(),
        };
        self.save_change(note, body.to_owned(), &change, None, &[], reviewed)
    }

    fn save_change(
        &mut self,
        note: &Note,
        body: String,
        change: &Change,
        conversation: Option<i64>,
        guards: &[Source],
        reviewed: bool,
    ) -> Result<i64, Failure> {
        let inputs: Vec<_> = note
            .inputs
            .iter()
            .map(|i| (i.key.as_str(), if reviewed { i.current } else { i.used }))
            .collect();
        let comparison = note
            .comparison
            .as_ref()
            .filter(|q| !q.historical_citations(&body, &inputs).is_empty());
        Ok(self.commit(
            &change.key,
            note.revision,
            Edit::Save { body, file: None },
            &inputs,
            Kind::Passage {
                change,
                conversation,
                guards,
                comparison,
            },
        )?)
    }

    pub fn undo_library_edit(&mut self, key: &str, base: i64) -> Result<i64, Failure> {
        let from = base - 1;
        let change = Change {
            key: key.to_owned(),
            revision: base.checked_add(1).ok_or_else(crate::usage)?,
            reason: format!("Restored v{from} in Library."),
            app_version: env!("CARGO_PKG_VERSION").into(),
            build_revision: Some(env!("BRN_BUILD_REVISION").into()),
            undo: true,
            offset: 0,
            before_len: self.text_at(key, base)?.len(),
            after_len: self.text_at(key, from)?.len(),
            writer: None,
            opened: vec![],
        };
        Ok(self.commit(
            key,
            base,
            Edit::Restore(from),
            &[],
            Kind::Passage {
                change: &change,
                conversation: None,
                guards: &[],
                comparison: None,
            },
        )?)
    }

    pub fn undo_passage(&mut self, chat: &mut Conversation) -> Result<i64, Failure> {
        let last = chat
            .undoable()
            .ok_or_else(|| invalid("No edit to undo in this conversation."))?;
        let change = Change {
            key: last.key.clone(),
            revision: last.revision.checked_add(1).ok_or_else(crate::usage)?,
            reason: format!("Undo v{}.", last.revision),
            app_version: env!("CARGO_PKG_VERSION").into(),
            build_revision: Some(env!("BRN_BUILD_REVISION").into()),
            undo: true,
            offset: last.offset,
            before_len: last.after_len,
            after_len: last.before_len,
            writer: None,
            opened: vec![],
        };
        let id = chat.id.filter(|_| !chat.temporary);
        let revision = self.commit(
            &last.key,
            last.revision,
            Edit::Restore(last.revision - 1),
            &[],
            Kind::Passage {
                change: &change,
                conversation: id,
                guards: &[],
                comparison: None,
            },
        )?;
        chat.last_change = Some(change);
        Ok(revision)
    }
}
