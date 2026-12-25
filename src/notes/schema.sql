CREATE TABLE IF NOT EXISTS revisions (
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

CREATE TABLE IF NOT EXISTS pinned_notes (key TEXT PRIMARY KEY) STRICT;

CREATE TABLE IF NOT EXISTS conversations (
    id INTEGER PRIMARY KEY,
    updated TEXT NOT NULL DEFAULT (datetime('now')),
    scope TEXT NOT NULL CHECK(json_valid(scope)),
    turns TEXT NOT NULL CHECK(json_type(turns) = 'array')
) STRICT;
-- Traverse chats in recency order without sorting the full transcripts.
CREATE INDEX IF NOT EXISTS conversations_by_date ON conversations(updated);

-- Only these exact revisions are eligible for automatic correction.
-- A withdrawal has no originating statement. Its topic can be reused.
CREATE TABLE IF NOT EXISTS memory_sources (
    key TEXT NOT NULL, revision INTEGER NOT NULL,
    conversation INTEGER REFERENCES conversations,
    turn INTEGER CHECK(turn > 0),
    CHECK((conversation IS NULL) = (turn IS NULL)),
    PRIMARY KEY (key, revision),
    FOREIGN KEY (key, revision) REFERENCES revisions
) STRICT;

CREATE TEMP VIEW active_memories AS
    SELECT m.*, m.rowid AS saved FROM memory_sources m
    WHERE m.conversation IS NOT NULL
      AND m.revision=(SELECT max(revision) FROM revisions WHERE key=m.key);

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

-- A relationship between two saved mail revisions. The reader chooses
-- which revisions are visible, including when a chat froze an earlier one.
CREATE TEMP VIEW mail_replies AS
    SELECT m.key, m.revision, r.key AS reply, r.revision AS reply_revision
    FROM mail_sources m JOIN mail_ids original ON original.hash=m.hash
    JOIN mail_ids child ON child.parent=original.message
    JOIN mail_sources r ON r.hash=child.hash
    WHERE m.key<>r.key AND m.hash<>r.hash;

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
    FROM revision_inputs i;
