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
            "SELECT input_key, used, current, stale, key, revision FROM inputs i
             WHERE revision = (SELECT max(revision) FROM revisions WHERE key=i.key)
               AND stale ORDER BY input_key",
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

#[cfg(target_os = "macos")]
use {
    crate::scope::Scope,
    serde_json::{Value, json},
};

#[cfg(target_os = "macos")]
fn metadata(pages: Option<u32>, changed: bool, status: Option<super::work::Status>) -> Value {
    let mut item = Value::Null;
    if let Some(status) = status {
        item["work_status"] = json!(status);
    }
    if let Some(pages) = pages {
        item["pdf"] = json!({"pages":pages});
    }
    if changed {
        item["stale"] = json!(true);
    }
    item
}

// One read transaction freezes the library and review point. The client can
// follow corrections after a read. File paths and original bytes stay local.
#[cfg(target_os = "macos")]
impl Notes {
    pub fn snapshot(&self, keys: &[String]) -> Result<Scope, Error> {
        self.freeze(keys.iter().map(|s| (s.as_str(), None)))
    }

    pub fn pinned(&self, inputs: &[Input]) -> Result<Scope, Error> {
        self.freeze(inputs.iter().map(|i| (i.key.as_str(), Some(i.used))))
    }

    // Freeze keys and evidence state together. The original, immutable text
    // can be as large as a book and only needs loading for an actual read.
    fn freeze<'a>(
        &self,
        keys: impl Iterator<Item = (&'a str, Option<i64>)>,
    ) -> Result<Scope, Error> {
        let _snapshot = self.0.unchecked_transaction()?;
        let mut stmt = self.0.prepare_cached(
            "SELECT r.revision, CASE WHEN p.pages>1 THEN octet_length(r.body) ELSE 0 END,
                    p.pages, EXISTS(SELECT 1 FROM inputs WHERE key=r.key AND revision=r.revision AND stale),
                    w.data
             FROM revisions r LEFT JOIN pdf_documents p USING(key,revision)
             LEFT JOIN work_records w USING(key,revision)
             WHERE r.key=?1 AND r.revision=coalesce(?2, (SELECT max(revision) FROM revisions WHERE key=?1))",
        )?;
        let mut scope = Scope::default();
        for (key, at) in keys {
            let mut rows = stmt.query(params![key, at])?;
            let row = rows.next()?.ok_or(Error::Missing)?;
            let changed = row.get(3)?;
            let status = super::work::Work::read_status(row.get(4)?, changed)?;
            scope.register(
                key.to_owned(),
                row.get(0)?,
                metadata(row.get(2)?, changed, status),
                row.get::<_, u32>(1)? as usize,
            );
        }
        Ok(scope)
    }

    pub fn library_tool(&self, scope: &mut Scope, tool: &str, args: &Value) -> Value {
        let mut result = scope.call_in(Some(&self.0), tool, args);
        // Link a stale answer to the revisions visible when this turn began.
        // Only keys in this scope can supply a hint. It isn't an opened source.
        if let Some(notes) = result.get_mut("notes").and_then(Value::as_array_mut) {
            for note in notes.iter_mut().filter(|n| n["stale"] == true) {
                let key = note["key"].as_str().unwrap();
                let revision = note["revision"].as_i64().unwrap();
                let Ok(changes) = self.changed_inputs(key, revision) else {
                    note["newer_sources_incomplete"] = Value::Bool(true);
                    continue;
                };
                let mut hints = changes.into_iter().filter_map(|mut change| {
                    change.current = scope.revision(&change.key)?;
                    (change.current > change.used).then(|| crate::input_json(&change))
                });
                let items: Vec<_> = hints.by_ref().take(crate::scope::READ_LIMIT).collect();
                if hints.next().is_some() {
                    note["newer_sources_incomplete"] = Value::Bool(true);
                }
                if !items.is_empty() {
                    note["newer_sources"] = Value::Array(items);
                }
            }
        }
        result
    }

    pub fn library_evidence(&self, scope: &mut Scope) -> Result<Value, Error> {
        let _snapshot = self.0.unchecked_transaction()?;
        scope.with_save_times = true;
        let tasks = self.work_list()?;
        let statuses: std::collections::BTreeMap<_, _> = tasks
            .iter()
            .map(|task| (task.key.as_str(), task.status))
            .collect();
        let mut stmt = self.0.prepare(
            "SELECT r.key, r.revision, CASE WHEN p.pages>1 THEN
               (SELECT octet_length(body) FROM revisions WHERE key=r.key AND revision=r.revision)
               ELSE 0 END, p.pages,
               EXISTS(SELECT 1 FROM inputs WHERE key=r.key AND revision=r.revision AND stale)
             FROM heads r LEFT JOIN pdf_documents p USING(key,revision)
             ORDER BY r.last_save DESC",
        )?;
        let mut rows = stmt.query([])?;
        let mut recent = Vec::new();
        let mut stale = Vec::new();
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let revision: i64 = row.get(1)?;
            let size = row.get::<_, u32>(2)? as usize;
            let pages: Option<u32> = row.get(3)?;
            let changed: bool = row.get(4)?;
            let item = metadata(pages, changed, statuses.get(key.as_str()).copied());
            if changed && stale.len() < 10 {
                stale.push(key.clone());
            }
            if recent.len() < 10 || key == "brief" {
                recent.push(key.clone());
            }
            scope.register(key, revision, item, size);
        }
        let work = super::work::overview(&tasks);
        let changes = self.changes_in_snapshot(super::catchup::Period::New, tasks, false)?;
        Ok(
            json!({"count":scope.len(),"recent_and_brief":recent,"stale_examples":stale,
            "outstanding_work":work,"since_review":changes.overview()}),
        )
    }
}
