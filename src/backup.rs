//! Publish only a complete SQLite snapshot. Recovery never replaces an existing library.
use rusqlite::{Connection, OpenFlags, backup::NO_PROGRESS};
use std::path::Path;

pub fn copy(source: &Path, destination: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let source = Connection::open_with_flags(
        source.join("brn2.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    std::fs::create_dir_all(destination)?;
    let snapshot = tempfile::NamedTempFile::new_in(destination)?;
    source.backup("main", snapshot.path(), NO_PROGRESS)?;
    {
        let db = Connection::open_with_flags(snapshot.path(), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        db.prepare("SELECT key, revision, body FROM revisions LIMIT 0")?;
        let integrity: String = db.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if integrity != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
            return Err("Workspace failed SQLite integrity checks".into());
        }
    }
    snapshot.persist_noclobber(destination.join("brn2.sqlite3"))?;
    Ok(())
}
