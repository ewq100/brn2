//! Publish only a complete SQLite snapshot. Recovery never replaces an existing library.
use rusqlite::{Connection, OpenFlags, backup::NO_PROGRESS};
use sha2::{Digest, Sha256};
use std::path::Path;

pub fn copy(
    source: &Path,
    destination: &Path,
    recovering: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let database = destination.join("brn2.sqlite3");
    if database.try_exists()? {
        return Err("Destination already contains a library.".into());
    }
    let source = Connection::open_with_flags(
        source.join("brn2.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    crate::setup::private_dir(destination)?;
    let snapshot = tempfile::NamedTempFile::new_in(destination)?;
    source.backup("main", snapshot.path(), NO_PROGRESS)?;
    {
        let db = Connection::open_with_flags(snapshot.path(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.prepare("SELECT key, revision, body FROM revisions LIMIT 0")?;
        let integrity: String = db.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if integrity != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
            return Err("Workspace failed SQLite integrity checks".into());
        }
        // SQLite checks the structure, not the contents of individual files.
        // Old text-only libraries predate the originals table.
        if db.table_exists(None, "originals")? {
            let mut query = db.prepare("SELECT hash, data FROM originals")?;
            let mut rows = query.query([])?;
            while let Some(row) = rows.next()? {
                let expected = row.get_ref(0)?.as_blob()?;
                let bytes = row.get_ref(1)?.as_blob()?;
                if Sha256::digest(bytes).as_slice() != expected {
                    return Err("Original file failed its checksum.".into());
                }
            }
        }
    }
    if recovering {
        crate::setup::private_dir(&destination.join("Inbox"))?;
    }
    snapshot.persist_noclobber(database)?;
    Ok(())
}
