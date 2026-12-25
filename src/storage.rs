//! Initialize an owner library or a disposable SQLite evaluation fixture.
use rusqlite::{Connection, Result, TransactionBehavior};

pub fn initialize(mut db: Connection) -> Result<Connection> {
    // Reserve the writer only on first setup or upgrade. A normal open
    // still needs the connection-local views and can run alongside edits.
    let install = db.query_row(
        "SELECT count(*) < 6 FROM sqlite_schema WHERE name IN
         ('terms','pinned_notes','last_import','mail_ids','conversations_by_date','memory_sources')",
        [],
        |r| r.get::<_, bool>(0),
    )?;
    let tx = db.transaction_with_behavior(if install {
        TransactionBehavior::Immediate
    } else {
        TransactionBehavior::Deferred
    })?;
    tx.execute_batch(include_str!("notes/schema.sql"))?;
    if install {
        // Another process may have just finished the upgrade.
        if !tx.table_exists(None, "mail_ids")? {
            crate::mail::install(&tx)?;
        }
        if !tx.table_exists(None, "last_import")? {
            // A restore can differ from the last version seen in the inbox.
            tx.execute_batch(
                "CREATE TABLE last_import (
                    key TEXT PRIMARY KEY, revision INTEGER NOT NULL,
                    FOREIGN KEY (key, revision) REFERENCES imports
                 ) STRICT;
                 INSERT INTO last_import SELECT key,max(revision) FROM imports GROUP BY key;",
            )?;
        }
        if !tx.table_exists(None, "terms")? {
            // Bind to stable revision identities. VACUUM can change rowids.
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
    }
    tx.commit()?;
    Ok(db)
}

pub fn valid_date(db: &Connection, date: &str) -> Result<bool> {
    db.query_row(
        "SELECT length(?1)=10 AND date(?1,'+0 days') IS ?1 AND ?1>='0001-01-01'",
        [date],
        |r| r.get(0),
    )
}
