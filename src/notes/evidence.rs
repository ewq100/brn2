//! Follow recorded inputs, never Markdown links. The same changed original
//! can sit behind several summaries. UNION visits each exact revision once.
use super::{Attention, Error, Input, Notes, input};
use rusqlite::{Connection, params};

impl Notes {
    pub(super) fn newer_sources(
        db: &Connection,
        key: &str,
        revision: i64,
    ) -> Result<Vec<Input>, Error> {
        let mut stmt = db.prepare_cached(
            "WITH RECURSIVE cited(k,v) AS (
                 SELECT input_key, input_revision FROM revision_inputs
                 WHERE key=?1 AND revision=?2
                 UNION
                 SELECT i.input_key,i.input_revision FROM cited
                 JOIN revision_inputs i ON i.key=k AND i.revision=v
             )
             SELECT k,v,(SELECT max(revision) FROM revisions WHERE key=k) AS head,1
             FROM cited WHERE head>v ORDER BY k,v DESC",
        )?;
        Ok(stmt
            .query_map(params![key, revision], input)?
            .collect::<Result<_, _>>()?)
    }

    pub fn changed_inputs(&self, key: &str, revision: i64) -> Result<Vec<Input>, Error> {
        Self::newer_sources(&self.0, key, revision)
    }

    // Check an opened revision without loading the report again or exposing input names.
    pub fn evidence_status(&self, key: &str, opened: i64) -> Result<(i64, bool), Error> {
        let mut stmt = self.0.prepare_cached(
            "SELECT max(revision), EXISTS(
                 SELECT 1 FROM inputs WHERE key = ?1 AND revision = ?2 AND stale
             ) FROM revisions WHERE key = ?1",
        )?;
        Ok(stmt.query_row(params![key, opened], |row| Ok((row.get(0)?, row.get(1)?)))?)
    }

    pub fn attention(&self) -> Result<Attention, Error> {
        let mut stmt = self.0.prepare(
            "SELECT input_key, used, current, stale, key, revision FROM inputs
             JOIN (SELECT key, max(revision) AS revision FROM revisions GROUP BY key)
             USING (key, revision) WHERE stale ORDER BY input_key",
        )?;
        let mut result = Attention::new();
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            result
                .entry((row.get(4)?, row.get(5)?))
                .or_default()
                .push(input(row)?);
        }
        Ok(result)
    }
}
