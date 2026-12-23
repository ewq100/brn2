//! SQLite owns note history. The latest revision is the current note.
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::path::Path;

#[derive(Debug)]
pub enum Error {
    Missing,
    Stale(String),
    Storage(rusqlite::Error),
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage(e)
    }
}

pub enum Edit {
    Save(String),
    Restore(i64),
}

pub struct Notes(Connection);

impl Notes {
    pub fn open(dir: &Path) -> Result<Self, Error> {
        let db = Connection::open(dir.join("brn2.sqlite3"))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS revisions (
            key TEXT NOT NULL,
            revision INTEGER NOT NULL,
            body TEXT NOT NULL,
            PRIMARY KEY (key, revision)
        ) STRICT;",
        )?;
        Ok(Self(db))
    }

    pub fn read(&self, key: &str) -> Result<(i64, String), Error> {
        self.0.query_row(
            "SELECT revision, body FROM revisions WHERE key = ?1 ORDER BY revision DESC LIMIT 1",
            [key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?.ok_or(Error::Missing)
    }

    pub fn search(&self, query: &str) -> Result<Vec<(String, i64)>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT key, revision, body FROM revisions
             JOIN (SELECT key, max(revision) AS revision FROM revisions GROUP BY key)
             USING (key, revision) ORDER BY key",
        )?;
        // SQLite's built-in lower() only handles ASCII.
        let query = query.to_lowercase();
        let mut matches = Vec::new();
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let body: String = row.get(2)?;
            if key.to_lowercase().contains(&query) || body.to_lowercase().contains(&query) {
                matches.push((key, row.get(1)?));
            }
        }
        Ok(matches)
    }

    pub fn edit(
        &mut self,
        key: &str,
        base: i64,
        edit: Edit,
        inputs: &[(&str, i64)],
    ) -> Result<i64, Error> {
        // Check the target and its inputs under the same writer lock as the insert.
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for (note, expected) in std::iter::once((key, base)).chain(inputs.iter().copied()) {
            let current: i64 = tx.query_row(
                "SELECT coalesce(max(revision), 0) FROM revisions WHERE key = ?1",
                [note],
                |row| row.get(0),
            )?;
            if expected != current {
                return Err(Error::Stale(note.to_owned()));
            }
        }
        let text = match edit {
            Edit::Save(body) => body,
            Edit::Restore(revision) => tx
                .query_row(
                    "SELECT body FROM revisions WHERE key = ?1 AND revision = ?2",
                    params![key, revision],
                    |row| row.get(0),
                )
                .optional()?
                .ok_or(Error::Missing)?,
        };
        let next = base
            .checked_add(1)
            .ok_or(rusqlite::Error::IntegralValueOutOfRange(0, base))?;
        tx.execute(
            "INSERT INTO revisions (key, revision, body) VALUES (?1, ?2, ?3)",
            params![key, next, text],
        )?;
        tx.commit()?;
        Ok(next)
    }
}
