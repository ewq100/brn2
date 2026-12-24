//! SQLite owns note history. The latest revision is the current note.
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::path::Path;

pub mod catchup;
mod changes;
mod conversations;
mod evidence;
mod links;
mod projects;
pub mod work;
pub use crate::references::{Quote, Source};
pub use changes::{Change, Proposal};
pub use conversations::{Conversation, Exchange};
pub use evidence::Dependent;
pub use projects::{ChatScope, Project};

#[derive(Debug)]
pub enum Error {
    Missing,
    MissingConversation,
    ManagedWork,
    PinsFull,
    CorruptOriginal,
    Stale(String),
    Circular(String, String),
    Storage(rusqlite::Error),
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage(e)
    }
}

pub struct Import {
    pub path: String,
    pub original: Option<Vec<u8>>,
}

// A rescan can skip the evidence graph and previously processed documents.
pub struct FileState {
    pub head: i64,
    pub can_replace: bool,
    pub text: Option<String>,
    pub hash: Option<[u8; 32]>,
    pub processed: bool,
    pub pages: usize,
}

impl Import {
    pub fn hash(&self) -> Option<[u8; 32]> {
        self.original
            .as_ref()
            .map(|data| Sha256::digest(data).into())
    }
}

pub enum Edit {
    Save { body: String, file: Option<Import> },
    Restore(i64),
}

pub struct Note {
    pub revision: i64,
    pub recorded_at: Option<String>,
    pub saved_local: Option<String>,
    pub text: String,
    pub inputs: Vec<Input>,
    pub newer_sources: Vec<Input>,
    pub later_replies: Vec<Source>,
    pub file: Option<String>,
    pub hash: Option<[u8; 32]>,
    pub pdf: Option<Pdf>,
    pub is_article: bool,
    pub comparison: Option<Quote>,
    pub work_status: Option<work::Status>,
    pub provenance: Option<serde_json::Value>,
    pub change: Option<Change>,
}

// Only an actual extraction can grant page access. Markdown, filenames and
// even a matching list of inputs are never interpreted as an attachment link.
#[derive(Clone, Copy, Debug)]
pub struct Pdf {
    pub attachment: Option<usize>,
    pub pages: usize,
    pub automatic: bool,
}

enum Kind<'a> {
    Note,
    Pin,
    Work(&'a work::Work, Option<i64>),
    Passage {
        change: &'a Change,
        conversation: Option<i64>,
        guards: &'a [Source],
        comparison: Option<&'a Quote>,
    },
    #[cfg(target_os = "macos")]
    Article(Vec<(String, u32)>, String),
    Pdf(Pdf),
}

pub struct Input {
    pub key: String,
    pub used: i64,
    pub current: i64,
    pub stale: bool,
    pub pages: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relation {
    Link,
    Backlink,
    Reply,
    InReplyTo,
    Source,
    Updated,
    Quoted,
    Dependent,
}

#[derive(Clone, Debug)]
pub struct Link {
    pub key: String,
    pub revision: i64,
    pub current: i64,
    pub relation: Relation,
}

pub struct Attention {
    pub key: String,
    pub revision: i64,
    pub inputs: Vec<Input>,
    pub review_first: Option<String>,
}

pub struct Notes(Connection);

impl Notes {
    pub fn open(dir: &Path) -> Result<Self, Error> {
        let db = Connection::open(dir.join("brn2.sqlite3"))?;
        Ok(Self(brn2::storage::initialize(db)?))
    }

    pub fn local_timestamp(&self) -> Result<String, Error> {
        Ok(self.0.query_row(
            "SELECT strftime('%Y-%m-%d %H.%M.%S','now','localtime')",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn agent_settings(&self, name: &str) -> Result<Option<(String, String)>, Error> {
        Ok(self
            .0
            .query_row(
                "SELECT model, effort FROM agent_settings WHERE agent=?1",
                [name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    pub fn set_agent(&self, name: &str, model: &str, effort: &str) -> Result<(), Error> {
        self.0.execute(
            "INSERT OR REPLACE INTO agent_settings VALUES (?1,?2,?3)",
            params![name, model, effort],
        )?;
        Ok(())
    }

    pub fn reset_agent(&self, name: &str) -> Result<(), Error> {
        self.0
            .execute("DELETE FROM agent_settings WHERE agent=?1", [name])?;
        Ok(())
    }

    pub fn latest(&self, key: &str) -> Result<i64, Error> {
        self.0
            .prepare_cached("SELECT max(revision) FROM revisions WHERE key=?1")?
            .query_row([key], |r| r.get::<_, Option<i64>>(0))?
            .ok_or(Error::Missing)
    }

    pub fn pins(&self) -> Result<Vec<String>, Error> {
        let mut stmt = self
            .0
            .prepare_cached("SELECT key FROM pinned_notes ORDER BY key")?;
        Ok(stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?)
    }

    pub fn set_pin(&mut self, key: &str, pin: bool) -> Result<(), Error> {
        self.latest(key)?;
        self.change_pins([(key, pin)])
    }

    pub fn change_pins<'a>(
        &mut self,
        changes: impl IntoIterator<Item = (&'a str, bool)>,
    ) -> Result<(), Error> {
        let tx = self.0.transaction()?;
        for (key, pin) in changes {
            if pin {
                Self::add_pin(&tx, key)?;
            } else {
                tx.execute("DELETE FROM pinned_notes WHERE key=?1", [key])?;
            }
        }
        Ok(tx.commit()?)
    }

    // Keep the entire pinned list within a single client read. Rolling
    // back a failed Save & pin must also roll back the new note.
    fn add_pin(tx: &rusqlite::Transaction, key: &str) -> Result<(), Error> {
        tx.execute("INSERT OR IGNORE INTO pinned_notes VALUES (?1)", [key])?;
        let count: i64 = tx.query_row("SELECT count(*) FROM pinned_notes", [], |r| r.get(0))?;
        if count > brn2::scope::READ_LIMIT as i64 {
            return Err(Error::PinsFull);
        }
        Ok(())
    }

    pub fn capture(&mut self, key: &str, body: &str, pin: bool) -> Result<i64, Error> {
        let edit = Edit::Save {
            body: body.to_owned(),
            file: None,
        };
        self.commit(key, 0, edit, &[], if pin { Kind::Pin } else { Kind::Note })
    }

    // A comparison only needs the immutable text at its two endpoints.
    pub fn text_at(&self, key: &str, revision: i64) -> Result<String, Error> {
        self.0
            .prepare_cached("SELECT body FROM revisions WHERE key=?1 AND revision=?2")?
            .query_row((key, revision), |r| r.get(0))
            .optional()?
            .ok_or(Error::Missing)
    }

    pub fn read(&mut self, key: &str, at: Option<i64>) -> Result<Note, Error> {
        // Read the text and check its inputs against the same snapshot.
        let tx = self.0.transaction()?;
        let note = Self::load(&tx, key, at)?;
        tx.commit()?;
        Ok(note)
    }

    fn load(tx: &Connection, key: &str, at: Option<i64>) -> Result<Note, Error> {
        let mut stmt = tx.prepare_cached(
            "SELECT revision, body, path, hash, attachment, pages, automatic,
                    articles.key IS NOT NULL, details, work_records.data,
                    coalesce(l.recorded_at,work_records.recorded_at),
                    strftime('%Y-%m-%d %H:%M',coalesce(l.recorded_at,work_records.recorded_at),'localtime')
             FROM revisions LEFT JOIN imports USING (key,revision)
             LEFT JOIN mail_sources USING (key,revision)
             LEFT JOIN pdf_documents USING (key,revision)
             LEFT JOIN articles USING (key,revision)
             LEFT JOIN article_provenance USING (key,revision)
             LEFT JOIN work_records USING (key,revision)
             LEFT JOIN revision_log l USING(key,revision)
             WHERE key=?1 AND revision=coalesce(?2, (SELECT max(revision) FROM revisions WHERE key=?1))",
        )?;
        let mut rows = stmt.query(params![key, at])?;
        let row = rows.next()?.ok_or(Error::Missing)?;
        let revision = row.get(0)?;
        let pdf = match row.get::<_, Option<u32>>(5)? {
            None => None,
            Some(pages) => Some(Pdf {
                attachment: row.get::<_, Option<u32>>(4)?.map(|n| n as usize),
                pages: pages as usize,
                automatic: row.get(6)?,
            }),
        };
        let provenance: Option<serde_json::Value> = optional_json(row, 8)?;
        let inputs = Self::recorded_inputs(tx, key, revision)?;
        let is_article = row.get(7)?;
        let later_replies = if is_article {
            Self::replies_since(tx, key, revision, None)?
        } else {
            Vec::new()
        };
        let stale = inputs.iter().any(|i| i.stale);
        let work_status = optional_json::<work::Work>(row, 9)?.map(|w| w.status(stale));
        let newer_sources = if stale {
            Self::newer_sources(tx, key, revision)?
        } else {
            Vec::new()
        };
        let comparison = provenance
            .as_ref()
            .and_then(|p| p.get("comparison"))
            .and_then(|q| serde_json::from_value(q.clone()).ok());
        Ok(Note {
            revision,
            comparison,
            recorded_at: row.get(10)?,
            saved_local: row.get(11)?,
            text: row.get(1)?,
            inputs,
            newer_sources,
            later_replies,
            file: row.get(2)?,
            hash: row.get(3)?,
            pdf,
            is_article,
            work_status,
            provenance,
            change: Self::change(tx, key, revision)?,
        })
    }

    // The absence of a completion record includes mail imported by older
    // builds and work interrupted after saving the original. Never replay an
    // owner edit or restore. Standalone PDFs already record success in pages.
    pub fn pending_originals(&self) -> Result<Vec<(String, i64)>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT i.key, i.revision FROM last_import i
             JOIN mail_sources USING (key,revision)
             LEFT JOIN processed_mail done USING (key,revision)
             LEFT JOIN pdf_documents pdf USING (key,revision)
             WHERE done.key IS NULL AND coalesce(pdf.pages,0) = 0
             AND i.revision = (SELECT max(revision) FROM revisions WHERE key=i.key)
             ORDER BY i.key",
        )?;
        Ok(stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    }

    pub fn mark_mail_complete(&self, key: &str, revision: i64) -> Result<(), Error> {
        self.0.execute(
            "INSERT OR IGNORE INTO processed_mail VALUES (?1,?2)",
            params![key, revision],
        )?;
        Ok(())
    }

    pub fn managed_attachments(&self, source: &str) -> Result<Vec<usize>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT attachment FROM pdf_documents p
             JOIN revision_inputs USING (key,revision)
             WHERE input_key = ?1 AND p.automatic = 1 AND p.attachment IS NOT NULL
             AND p.revision = (SELECT max(revision) FROM revisions WHERE key = p.key)",
        )?;
        Ok(stmt
            .query_map([source], |r| Ok(r.get::<_, u32>(0)? as usize))?
            .collect::<Result<_, _>>()?)
    }

    // A watcher compares with the last import even after an annotation
    // or restore. An explicit import compares with what is on screen.
    pub fn file_state(&self, key: &str, path: &str, scanning: bool) -> Result<FileState, Error> {
        let mut stmt = self.0.prepare_cached(
            "WITH head(v) AS (SELECT coalesce(max(revision),0) FROM revisions WHERE key=?1)
             SELECT v, v=0 OR coalesce(i.revision=v AND i.path=?2,0), r.body, m.hash,
                    done.key IS NOT NULL, coalesce(p.pages,0)
             FROM head
             LEFT JOIN last_import l ON l.key=?1
             LEFT JOIN imports i ON i.key=?1 AND i.revision=CASE WHEN ?3 THEN l.revision ELSE v END
             LEFT JOIN mail_sources m ON m.key=i.key AND m.revision=i.revision
             LEFT JOIN processed_mail done ON done.key=i.key AND done.revision=i.revision
             LEFT JOIN pdf_documents p ON p.key=i.key AND p.revision=i.revision
             LEFT JOIN revisions r ON r.key=i.key AND r.revision=i.revision
               AND p.key IS NULL AND (NOT ?3 OR done.key IS NULL)",
        )?;
        Ok(stmt.query_row(params![key, path, scanning], |r| {
            Ok(FileState {
                head: r.get(0)?,
                can_replace: r.get(1)?,
                text: r.get(2)?,
                hash: r.get(3)?,
                processed: r.get(4)?,
                pages: r.get::<_, u32>(5)? as usize,
            })
        })?)
    }

    pub fn original(&self, hash: [u8; 32]) -> Result<Vec<u8>, Error> {
        let data: Vec<u8> =
            self.0
                .query_row("SELECT data FROM originals WHERE hash = ?1", [hash], |r| {
                    r.get(0)
                })?;
        if <[u8; 32]>::from(Sha256::digest(&data)) != hash {
            return Err(Error::CorruptOriginal);
        }
        Ok(data)
    }

    pub fn keys(&self) -> Result<Vec<String>, Error> {
        Ok(self.search("")?.into_iter().map(|(key, _)| key).collect())
    }

    pub fn search(&self, query: &str) -> Result<Vec<(String, i64)>, Error> {
        self.search_by(&[query.to_owned()], crate::search::Order::Relevance, None)
    }

    pub fn search_by(
        &self,
        terms: &[String],
        order: crate::search::Order,
        day: Option<&str>,
    ) -> Result<Vec<(String, i64)>, Error> {
        // A blank Library search lists every note. No text is needed.
        if terms.iter().all(String::is_empty) {
            let mut stmt = self
                .0
                .prepare("SELECT key,revision FROM heads ORDER BY key")?;
            return Ok(stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?);
        }
        let query: Vec<_> = terms.iter().map(|t| crate::text::fold(t)).collect();
        let matches = crate::search::ranked(
            &self.0,
            &query,
            crate::search::Versions::Current,
            order,
            day,
            |_, _| true,
        )?;
        Ok(matches
            .into_iter()
            .map(|hit| (hit.key, hit.revision))
            .collect())
    }

    pub fn past_versions(&self, terms: &[String]) -> Result<Vec<crate::search::Preview>, Error> {
        Ok(crate::search::previews(
            &self.0,
            terms,
            crate::search::Versions::Past,
            |_| true,
        )?)
    }

    pub fn find_in_scope(
        &self,
        terms: &[String],
        scope: &ChatScope,
    ) -> Result<Vec<crate::search::Preview>, Error> {
        let keys = scope.keys().map(|keys| {
            keys.iter()
                .map(String::as_str)
                .collect::<std::collections::BTreeSet<_>>()
        });
        Ok(crate::search::previews(
            &self.0,
            terms,
            crate::search::Versions::Current,
            |key| keys.as_ref().is_none_or(|k| k.contains(key)),
        )?)
    }

    pub fn brief_preview(&self) -> Result<Option<String>, Error> {
        Ok(self.0.prepare_cached(
            "SELECT substr(body,1,1024) FROM revisions WHERE key='brief' ORDER BY revision DESC LIMIT 1",
        )?.query_row([], |r| r.get(0)).optional()?)
    }

    pub fn recent(&self) -> Result<Vec<(String, i64)>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT key, revision FROM revisions r
             WHERE revision = (SELECT max(revision) FROM revisions WHERE key=r.key)
             ORDER BY rowid DESC LIMIT 10",
        )?;
        Ok(stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?)
    }

    #[cfg(target_os = "macos")]
    pub fn save_article(
        &mut self,
        key: &str,
        base: i64,
        body: String,
        inputs: &[(&str, i64)],
        pages: Vec<(String, u32)>,
        provenance: &serde_json::Value,
    ) -> Result<i64, Error> {
        self.commit(
            key,
            base,
            Edit::Save { body, file: None },
            inputs,
            Kind::Article(pages, provenance.to_string()),
        )
    }

    pub fn save_pdf(
        &mut self,
        key: &str,
        base: i64,
        body: String,
        file: Option<Import>,
        inputs: &[(&str, i64)],
        pdf: Pdf,
    ) -> Result<i64, Error> {
        self.commit(key, base, Edit::Save { body, file }, inputs, Kind::Pdf(pdf))
    }

    pub fn edit(
        &mut self,
        key: &str,
        base: i64,
        edit: Edit,
        inputs: &[(&str, i64)],
    ) -> Result<i64, Error> {
        if base > 0 && matches!(edit, Edit::Save { .. }) {
            for &(source, revision) in inputs {
                if key != source {
                    self.check_independent(key, source, revision)?;
                }
            }
        }
        self.commit(key, base, edit, inputs, Kind::Note)
    }

    fn commit(
        &mut self,
        key: &str,
        base: i64,
        edit: Edit,
        inputs: &[(&str, i64)],
        kind: Kind<'_>,
    ) -> Result<i64, Error> {
        // Check the target and its inputs under the same writer lock as the insert.
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let guards = match kind {
            Kind::Passage { guards, .. } => guards,
            _ => &[],
        };
        // New tasks follow the document going forward. Check the version
        // shown in the form without making an open task stale on every edit.
        let link = match kind {
            Kind::Work(work, Some(head)) if work.completion.is_none() => {
                work.document.as_deref().map(|name| (name, head))
            }
            _ => None,
        };
        // A work record and its readable note share a revision. An ordinary
        // note write must never silently discard the delivery history.
        if base > 0
            && tx
                .prepare_cached("SELECT 1 FROM work_records WHERE key=?1 AND revision=?2")?
                .exists(params![key, base])?
                != matches!(kind, Kind::Work(..))
        {
            return Err(Error::ManagedWork);
        }
        for (note, expected) in std::iter::once((key, base))
            .chain(link)
            .chain(inputs.iter().copied())
            .chain(guards.iter().map(|s| (s.key.as_str(), s.revision)))
        {
            let current: i64 = tx.query_row(
                "SELECT coalesce(max(revision), 0) FROM revisions WHERE key = ?1",
                [note],
                |row| row.get(0),
            )?;
            // A receipt may intentionally cover an older document. Guard the
            // version the owner saw, but pin the version actually delivered.
            let observed = match kind {
                Kind::Work(work, Some(head)) if work.document.as_deref() == Some(note) => head,
                _ => expected,
            };
            if observed != current {
                return Err(Error::Stale(note.to_owned()));
            }
            // An unchanged brief can still depend on a superseded PDF. Recheck
            // every selected input inside the write lock, including its ancestry.
            let check_sources = match kind {
                // A manual review can replace outdated inputs. Check the
                // replacement set, which includes every retained dependency.
                Kind::Passage { change, .. } => !change.undo && note != key,
                #[cfg(target_os = "macos")]
                Kind::Article(..) => note != key,
                _ => false,
            };
            if check_sources
                && tx
                    .prepare_cached("SELECT 1 FROM inputs WHERE key=?1 AND revision=?2 AND stale")?
                    .exists(params![note, expected])?
            {
                return Err(Error::Stale(note.to_owned()));
            }
        }
        let next = base
            .checked_add(1)
            .ok_or(rusqlite::Error::IntegralValueOutOfRange(0, base))?;
        match edit {
            Edit::Save { body, file } => {
                tx.execute(
                    "INSERT INTO revisions (key, revision, body) VALUES (?1, ?2, ?3)",
                    params![key, next, body],
                )?;
                for &(input, observed) in inputs {
                    // The target's own base only guards this write.
                    if input != key {
                        tx.execute(
                            "INSERT INTO revision_inputs (key, revision, input_key, input_revision)
                             VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                            params![key, next, input, observed],
                        )?;
                    }
                }
                match &kind {
                    Kind::Note => (),
                    Kind::Pin => Self::add_pin(&tx, key)?,
                    Kind::Work(work, _) => {
                        if base == 0
                            && let Some((id, turn)) = work.suggested_in
                        {
                            let mut saved = tx.prepare_cached(
                                "SELECT 1 FROM work_records WHERE revision=1
                                 AND json_extract(data,'$.suggested_in[0]')=?1
                                 AND json_extract(data,'$.suggested_in[1]')=?2",
                            )?;
                            if saved.exists(params![id, turn as i64])? {
                                return Err(Error::Stale("task suggestion".into()));
                            }
                        }
                        tx.execute(
                            "INSERT INTO work_records (key,revision,data,recorded_at)
                             SELECT key,revision,?3,recorded_at FROM revision_log WHERE key=?1 AND revision=?2",
                            params![key, next, serde_json::to_string(work).unwrap()],
                        )?;
                    }
                    Kind::Passage { comparison, .. } => {
                        // Keep the existing evidence and page links. The original
                        // writing instructions belong only to the earlier article.
                        tx.execute(
                            "INSERT INTO articles SELECT key, ?3 FROM articles WHERE key=?1 AND revision=?2",
                            params![key,base,next],
                        )?;
                        tx.execute(
                            "INSERT INTO inspected_pages SELECT key, ?3, input_key, page
                             FROM inspected_pages WHERE key=?1 AND revision=?2",
                            params![key, base, next],
                        )?;
                        if let Some(quote) = comparison {
                            let details = serde_json::json!({"origin":"passage","previous_revision":base,
                                "app_version":env!("CARGO_PKG_VERSION"),"comparison":quote});
                            tx.execute(
                                "INSERT INTO article_provenance VALUES (?1,?2,?3)",
                                params![key, next, details.to_string()],
                            )?;
                        }
                    }
                    #[cfg(target_os = "macos")]
                    Kind::Article(pages, details) => {
                        tx.execute("INSERT INTO articles VALUES (?1, ?2)", params![key, next])?;
                        tx.execute(
                            "INSERT INTO article_provenance VALUES (?1,?2,?3)",
                            params![key, next, details],
                        )?;
                        for (source, page) in pages {
                            tx.execute(
                                "INSERT INTO inspected_pages VALUES (?1,?2,?3,?4)",
                                params![key, next, source, page],
                            )?;
                        }
                    }
                    Kind::Pdf(pdf) => {
                        tx.execute(
                            "INSERT INTO pdf_documents VALUES (?1,?2,?3,?4,?5)",
                            params![
                                key,
                                next,
                                pdf.attachment.map(|n| n as i64),
                                pdf.pages as i64,
                                pdf.automatic
                            ],
                        )?;
                    }
                }
                if let Some(source) = file {
                    tx.execute(
                        "INSERT INTO imports (key, revision, path) VALUES (?1, ?2, ?3)",
                        params![key, next, source.path],
                    )?;
                    tx.execute(
                        "INSERT INTO last_import VALUES (?1,?2)
                         ON CONFLICT(key) DO UPDATE SET revision=excluded.revision",
                        params![key, next],
                    )?;
                    if let (Some(hash), Some(data)) = (source.hash(), &source.original) {
                        tx.execute(
                            "INSERT INTO originals VALUES (?1, ?2) ON CONFLICT(hash) DO NOTHING",
                            params![hash, data],
                        )?;
                        tx.execute(
                            "INSERT INTO mail_sources VALUES (?1, ?2, ?3)",
                            params![key, next, hash],
                        )?;
                        if matches!(kind, Kind::Note) {
                            brn2::mail::index(&tx, hash, data)?;
                        }
                    }
                }
            }
            Edit::Restore(from) => {
                let copied = tx.execute(
                    "INSERT INTO revisions (key, revision, body)
                     SELECT key, ?3, body FROM revisions WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
                if copied == 0 {
                    return Err(Error::Missing);
                }
                // Copy the saved revision's metadata in foreign-key order.
                // A manual restore opts out of automatic PDF replacement.
                for (table, fields) in [
                    ("articles", "key, ?3"),
                    ("article_provenance", "key, ?3, details"),
                    ("imports", "key, ?3, path"),
                    ("mail_sources", "key, ?3, hash"),
                    ("revision_inputs", "key, ?3, input_key, input_revision"),
                    ("inspected_pages", "key, ?3, input_key, page"),
                    ("pdf_documents", "key, ?3, attachment, pages, 0"),
                ] {
                    tx.execute(
                        &format!("INSERT INTO {table} SELECT {fields} FROM {table} WHERE key=?1 AND revision=?2"),
                        params![key, from, next],
                    )?;
                }
            }
        }
        if let Kind::Passage {
            change,
            conversation,
            ..
        } = kind
        {
            tx.execute(
                "INSERT INTO document_edits (key,revision,conversation,details) VALUES (?1,?2,?3,?4)",
                params![key,next,conversation,serde_json::to_string(change).unwrap()],
            )?;
        }
        tx.commit()?;
        Ok(next)
    }
}

// Decode in place while the SQLite row is borrowed. In particular a
// conversation can contain many megabytes of text and linked evidence.
fn read_json<T: serde::de::DeserializeOwned>(
    row: &rusqlite::Row<'_>,
    column: usize,
) -> rusqlite::Result<T> {
    serde_json::from_slice(row.get_ref(column)?.as_bytes()?).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(column, rusqlite::types::Type::Text, Box::new(e))
    })
}

fn optional_json<T: serde::de::DeserializeOwned>(
    row: &rusqlite::Row<'_>,
    column: usize,
) -> rusqlite::Result<Option<T>> {
    match row.get_ref(column)? {
        rusqlite::types::ValueRef::Null => Ok(None),
        _ => read_json(row, column).map(Some),
    }
}

fn input(row: &rusqlite::Row<'_>) -> rusqlite::Result<Input> {
    Ok(Input {
        key: row.get(0)?,
        used: row.get(1)?,
        current: row.get(2)?,
        stale: row.get(3)?,
        pages: Vec::new(),
    })
}
