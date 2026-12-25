//! Direct mail relationships belong to the immutable original. Never put
//! private message IDs into the note text, the search index or agent output.
use mail_parser::MessageParser;
use rusqlite::{Connection, Result, params};

pub(crate) fn install(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE mail_ids (
            hash BLOB PRIMARY KEY REFERENCES originals,
            message TEXT, parent TEXT
         ) STRICT;
         CREATE INDEX mail_messages ON mail_ids(message);
         CREATE INDEX mail_parents ON mail_ids(parent);
         CREATE INDEX mail_copies ON mail_sources(hash);",
    )?;
    let mut existing = db.prepare(
        "SELECT hash,data FROM originals WHERE hash IN (
            SELECT hash FROM mail_sources LEFT JOIN pdf_documents p USING(key,revision)
            WHERE p.key IS NULL
         )",
    )?;
    let mut rows = existing.query([])?;
    while let Some(row) = rows.next()? {
        index(db, row.get(0)?, row.get_ref(1)?.as_blob()?)?;
    }
    Ok(())
}

pub fn index(db: &Connection, hash: [u8; 32], raw: &[u8]) -> Result<()> {
    let Some(mail) = MessageParser::new().parse_headers(raw) else {
        return Ok(());
    };
    // A reply can have several parents. Leave that case ambiguous. With
    // no In-Reply-To, the last References ID is the immediate predecessor.
    let parent = match mail.in_reply_to() {
        Some(ids) if ids.len() == 1 => ids.first(),
        Some(_) => None,
        None => mail.references().and_then(|ids| ids.last()),
    };
    db.prepare_cached("INSERT OR IGNORE INTO mail_ids VALUES (?1,?2,?3)")?
        .execute(params![hash, mail.message_id(), parent])?;
    Ok(())
}

pub struct Related {
    pub key: String,
    pub revision: i64,
    pub reply: bool,
}

// The reader and the agent choose the visible revisions independently.
// A question may have frozen an older revision before a later import.
pub fn related(db: &Connection, key: &str, revision: i64) -> Result<Vec<Related>> {
    // Most turns open no mail. Avoid preparing both joins for ordinary notes.
    if !db
        .prepare_cached("SELECT 1 FROM mail_sources WHERE key=?1 AND revision=?2")?
        .exists((key, revision))?
    {
        return Ok(Vec::new());
    }
    db.prepare_cached(
        "SELECT reply,reply_revision,1 FROM mail_replies WHERE key=?1 AND revision=?2
         UNION ALL
         SELECT key,revision,0 FROM mail_replies WHERE reply=?1 AND reply_revision=?2
         ORDER BY 1",
    )?
    .query_map(params![key, revision], |r| {
        Ok(Related {
            key: r.get(0)?,
            revision: r.get(1)?,
            reply: r.get(2)?,
        })
    })?
    .collect()
}
