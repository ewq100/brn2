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
    Work(&'a work::Work, Option<i64>),
    Passage(&'a Change, Option<i64>, &'a [Source]),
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

// Store only membership and stable revision identities. In particular, never
// bind a citation to revisions.rowid, which can change during VACUUM.
fn install_index(db: &mut Connection) -> rusqlite::Result<()> {
    if db.table_exists(None, "terms")? {
        return Ok(());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !tx.table_exists(None, "terms")? {
        tx.execute_batch(
            "CREATE VIRTUAL TABLE terms USING fts5(
                key UNINDEXED, revision UNINDEXED, words, content='',
                contentless_unindexed=1, detail=none, tokenize='trigram'
             );
             INSERT INTO terms SELECT key,revision,key || char(10) || body FROM revisions;
             CREATE TRIGGER index_revision AFTER INSERT ON revisions
             BEGIN
               INSERT INTO terms VALUES (NEW.key,NEW.revision,NEW.key || char(10) || NEW.body);
             END;",
        )?;
    }
    tx.commit()
}

impl Notes {
    pub fn open(dir: &Path) -> Result<Self, Error> {
        let mut db = Connection::open(dir.join("brn2.sqlite3"))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS revisions (
            key TEXT NOT NULL,
            revision INTEGER NOT NULL,
            body TEXT NOT NULL,
            PRIMARY KEY (key, revision)
        ) STRICT;
        CREATE TABLE IF NOT EXISTS revision_log (
            id INTEGER PRIMARY KEY,
            key TEXT NOT NULL, revision INTEGER NOT NULL,
            recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
            UNIQUE (key, revision),
            FOREIGN KEY (key, revision) REFERENCES revisions
        ) STRICT;
        CREATE TRIGGER IF NOT EXISTS log_revision AFTER INSERT ON revisions
        BEGIN
            INSERT INTO revision_log (key,revision) VALUES (NEW.key,NEW.revision);
        END;
        CREATE TABLE IF NOT EXISTS reviews (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            through INTEGER NOT NULL,
            as_of TEXT NOT NULL,
            day TEXT NOT NULL
        ) STRICT;
        CREATE TABLE IF NOT EXISTS work_records (
            key TEXT NOT NULL, revision INTEGER NOT NULL,
            recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
            data TEXT NOT NULL CHECK(json_valid(data)),
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES revisions
        ) STRICT;
        CREATE TABLE IF NOT EXISTS articles (
            key TEXT NOT NULL,
            revision INTEGER NOT NULL,
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES revisions
        ) STRICT;
        CREATE TABLE IF NOT EXISTS article_provenance (
            key TEXT NOT NULL, revision INTEGER NOT NULL,
            details TEXT NOT NULL CHECK(json_valid(details)),
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES articles
        ) STRICT;
        CREATE TABLE IF NOT EXISTS agent_settings (
            agent TEXT PRIMARY KEY, model TEXT NOT NULL, effort TEXT NOT NULL
        ) STRICT;
        CREATE TABLE IF NOT EXISTS projects (
            name TEXT PRIMARY KEY, keys TEXT NOT NULL CHECK(json_type(keys) = 'array')
        ) STRICT;
        CREATE TABLE IF NOT EXISTS conversations (
            id INTEGER PRIMARY KEY,
            updated TEXT NOT NULL DEFAULT (datetime('now')),
            scope TEXT NOT NULL CHECK(json_valid(scope)),
            turns TEXT NOT NULL CHECK(json_type(turns) = 'array')
        ) STRICT;
        CREATE TABLE IF NOT EXISTS document_edits (
            key TEXT NOT NULL, revision INTEGER NOT NULL,
            conversation INTEGER REFERENCES conversations,
            details TEXT NOT NULL CHECK(json_valid(details)),
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES revisions
        ) STRICT;
        CREATE TABLE IF NOT EXISTS revision_inputs (
            key TEXT NOT NULL,
            revision INTEGER NOT NULL,
            input_key TEXT NOT NULL,
            input_revision INTEGER NOT NULL,
            PRIMARY KEY (key, revision, input_key),
            FOREIGN KEY (key, revision) REFERENCES revisions,
            FOREIGN KEY (input_key, input_revision) REFERENCES revisions
        ) STRICT;
        CREATE INDEX IF NOT EXISTS inputs_by_source ON revision_inputs(input_key);
        CREATE TABLE IF NOT EXISTS inspected_pages (
            key TEXT NOT NULL, revision INTEGER NOT NULL,
            input_key TEXT NOT NULL, page INTEGER NOT NULL CHECK(page > 0),
            PRIMARY KEY (key, revision, input_key, page),
            FOREIGN KEY (key, revision, input_key) REFERENCES revision_inputs
        ) STRICT;
        CREATE TABLE IF NOT EXISTS imports (
            key TEXT NOT NULL,
            revision INTEGER NOT NULL,
            path TEXT NOT NULL,
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES revisions
        ) STRICT;
        CREATE TABLE IF NOT EXISTS originals (
            hash BLOB PRIMARY KEY,
            data BLOB NOT NULL
        ) STRICT;
        CREATE TABLE IF NOT EXISTS mail_sources (
            key TEXT NOT NULL,
            revision INTEGER NOT NULL,
            hash BLOB NOT NULL REFERENCES originals,
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES imports
        ) STRICT;
        CREATE TABLE IF NOT EXISTS processed_mail (
            key TEXT NOT NULL, revision INTEGER NOT NULL,
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES mail_sources
        ) STRICT;
        CREATE TABLE IF NOT EXISTS pdf_documents (
            key TEXT NOT NULL, revision INTEGER NOT NULL,
            attachment INTEGER CHECK(attachment > 0),
            pages INTEGER NOT NULL CHECK(pages >= 0),
            automatic INTEGER NOT NULL CHECK(automatic IN (0,1)),
            PRIMARY KEY (key, revision),
            FOREIGN KEY (key, revision) REFERENCES revisions
        ) STRICT;
        CREATE TEMP VIEW heads AS
            SELECT key, max(revision) AS revision, max(rowid) AS last_save
            FROM revisions GROUP BY key;
        -- For a library-wide query start at superseded sources, following
        -- their dependents once. UNION deduplicates shared paths.
        CREATE TEMP VIEW outdated AS
            WITH RECURSIVE changed(k,v) AS (
                SELECT input_key, input_revision FROM revision_inputs i
                WHERE EXISTS(SELECT 1 FROM revisions
                             WHERE key=i.input_key AND revision>i.input_revision)
                UNION
                SELECT i.key, i.revision FROM changed
                JOIN revision_inputs i ON i.input_key=k AND i.input_revision=v
            ) SELECT k,v FROM changed;
        -- For an individual note walk just its own evidence, stopping
        -- at the first discrepancy on each branch.
        CREATE TEMP VIEW inputs AS
            SELECT key, revision, input_key, input_revision AS used,
                   (SELECT max(revision) FROM revisions WHERE key = i.input_key) AS current,
                   EXISTS (
                       WITH RECURSIVE evidence(k,r) AS (
                           SELECT i.input_key, i.input_revision
                           UNION
                           SELECT link.input_key, link.input_revision
                           FROM evidence JOIN revision_inputs link
                               ON link.key = k AND link.revision = r
                       )
                       SELECT 1 FROM evidence JOIN revisions newer
                           ON newer.key = k AND newer.revision > r
                   ) AS stale
            FROM revision_inputs i;",
        )?;
        // The last file we observed can differ from the note the owner restored.
        // Seed workspaces created before this cursor was recorded.
        if !db.table_exists(None, "last_import")? {
            db.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE IF NOT EXISTS last_import (
                    key TEXT PRIMARY KEY, revision INTEGER NOT NULL,
                    FOREIGN KEY (key, revision) REFERENCES imports
                ) STRICT;
                INSERT OR IGNORE INTO last_import SELECT key,max(revision) FROM imports GROUP BY key;
                COMMIT;")?;
        }
        install_index(&mut db)?;
        Ok(Self(db))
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
        let (revision, text, file, hash, pdf, is_article, provenance, work_data,recorded_at,saved_local) = tx
            .query_row(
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
                 WHERE key = ?1 AND (?2 IS NULL OR revision = ?2) ORDER BY revision DESC LIMIT 1",
                params![key, at],
                |row| {
                    let pdf = match row.get::<_, Option<u32>>(5)? {
                        None => None,
                        Some(pages) => Some(Pdf {
                            attachment: row.get::<_, Option<u32>>(4)?.map(|n| n as usize),
                            pages: pages as usize,
                            automatic: row.get(6)?,
                        }),
                    };
                    let provenance = row
                        .get::<_, Option<String>>(8)?
                        .map(|s| serde_json::from_str(&s))
                        .transpose()
                        .map_err(|e| {
                            rusqlite::Error::FromSqlConversionFailure(
                                8,
                                rusqlite::types::Type::Text,
                                Box::new(e),
                            )
                        })?;
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        pdf,
                        row.get(7)?,
                        provenance,
                        row.get(9)?,
                        row.get(10)?,
                        row.get(11)?,
                    ))
                },
            )
            .optional()?
            .ok_or(Error::Missing)?;
        let inputs = Self::recorded_inputs(tx, key, revision)?;
        let stale = inputs.iter().any(|i| i.stale);
        let work_status = work::Work::read_status(work_data, stale)?;
        let newer_sources = if stale {
            Self::newer_sources(tx, key, revision)?
        } else {
            Vec::new()
        };
        let comparison = provenance
            .as_ref()
            .and_then(|p: &serde_json::Value| p.get("comparison"))
            .and_then(|q| serde_json::from_value(q.clone()).ok());
        Ok(Note {
            revision,
            comparison,
            recorded_at,
            saved_local,
            text,
            inputs,
            newer_sources,
            file,
            hash,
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

    pub fn mail_complete(&self, key: &str, revision: i64) -> Result<bool, Error> {
        Ok(self
            .0
            .prepare_cached("SELECT 1 FROM processed_mail WHERE key=?1 AND revision=?2")?
            .exists(params![key, revision])?)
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

    pub fn last_import(&mut self, key: &str) -> Result<Option<Note>, Error> {
        let revision = self
            .0
            .query_row(
                "SELECT revision FROM last_import WHERE key=?1",
                [key],
                |r| r.get(0),
            )
            .optional()?;
        revision.map(|rev| self.read(key, Some(rev))).transpose()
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
        // A blank Library search lists every note. No text is needed.
        if query.is_empty() {
            let mut stmt = self
                .0
                .prepare("SELECT key,revision FROM heads ORDER BY key")?;
            return Ok(stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<Result<_, _>>()?);
        }
        let query = query.to_lowercase();
        let mut matches = Vec::new();
        crate::search::visit(&self.0, &query, true, |key, rev, body| {
            if let Some(rank) = crate::search::rank(key, body, &query) {
                matches.push((rank, key.to_owned(), rev));
            }
        })?;
        matches.sort_unstable();
        Ok(matches
            .into_iter()
            .map(|(_, key, rev)| (key, rev))
            .collect())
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
            Kind::Passage(_, _, guards) => guards,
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
                Kind::Passage(change, ..) => !change.undo,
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
                    Kind::Passage(..) => {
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
                tx.execute(
                    "INSERT INTO articles (key, revision)
                     SELECT key, ?3 FROM articles WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
                tx.execute(
                    "INSERT INTO article_provenance
                     SELECT key, ?3, details FROM article_provenance WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
                tx.execute(
                    "INSERT INTO imports (key, revision, path)
                     SELECT key, ?3, path FROM imports WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
                tx.execute(
                    "INSERT INTO mail_sources (key, revision, hash)
                     SELECT key, ?3, hash FROM mail_sources WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
                tx.execute(
                    "INSERT INTO revision_inputs (key, revision, input_key, input_revision)
                     SELECT key, ?3, input_key, input_revision FROM revision_inputs
                     WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
                tx.execute(
                    "INSERT INTO inspected_pages
                     SELECT key, ?3, input_key, page FROM inspected_pages
                     WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
                // A restore is an owner choice. Keep the image link but stop
                // automatic refresh from silently undoing that choice.
                tx.execute(
                    "INSERT INTO pdf_documents
                     SELECT key, ?3, attachment, pages, 0 FROM pdf_documents
                     WHERE key = ?1 AND revision = ?2",
                    params![key, from, next],
                )?;
            }
        }
        if let Kind::Passage(change, conversation, _) = kind {
            tx.execute(
                "INSERT INTO document_edits (key,revision,conversation,details) VALUES (?1,?2,?3,?4)",
                params![key,next,conversation,serde_json::to_string(change).unwrap()],
            )?;
        }
        tx.commit()?;
        Ok(next)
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
