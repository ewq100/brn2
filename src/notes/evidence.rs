//! Follow recorded inputs, never Markdown links. The same changed original
//! can sit behind several summaries. UNION visits each exact revision once.
use super::{Attention, Error, Input, Notes, input};
use rusqlite::{Connection, OptionalExtension, params};

#[derive(serde::Serialize)]
pub struct Dependent {
    pub key: String,
    pub revision: i64,
    pub used: Vec<i64>,
    pub direct: bool,
}

fn ancestry<'a>(
    db: &'a Connection,
    query: &str,
) -> rusqlite::Result<rusqlite::CachedStatement<'a>> {
    db.prepare_cached(&format!(
        "WITH RECURSIVE tree(k,v) AS (
            SELECT ?1,?2 UNION
            SELECT i.input_key,i.input_revision FROM tree
            JOIN revision_inputs i ON i.key=k AND i.revision=v
         ) {query}"
    ))
}

// A new revision immediately invalidates any evidence derived from its
// own target. Check at save time and before spending a client turn.
pub(super) fn independent(
    db: &Connection,
    key: &str,
    source: &str,
    revision: i64,
) -> Result<(), Error> {
    if ancestry(db, "SELECT 1 FROM tree WHERE k=?3")?.exists(params![source, revision, key])? {
        return Err(Error::Circular(source.to_owned(), key.to_owned()));
    }
    Ok(())
}

impl Notes {
    #[cfg(target_os = "macos")]
    pub fn check_independent(&self, key: &str, source: &str, revision: i64) -> Result<(), Error> {
        independent(&self.0, key, source, revision)
    }

    // Visit the saved edges, including any inspected pages on parallel
    // paths to the same revision. A later correction must stay out of scope.
    pub fn evidence_chain(&self, key: &str, revision: i64) -> Result<Vec<Input>, Error> {
        let mut stmt = ancestry(
            &self.0,
            "SELECT DISTINCT i.input_key,i.input_revision,
                    (SELECT max(revision) FROM revisions WHERE key=i.input_key),
                    p.page
             FROM tree JOIN revision_inputs i ON i.key=k AND i.revision=v
             LEFT JOIN inspected_pages p USING(key,revision,input_key)
             ORDER BY 1,2,4",
        )?;
        let mut rows = stmt.query(params![key, revision])?;
        let mut chain: Vec<Input> = vec![];
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let used = row.get(1)?;
            let current = row.get(2)?;
            if chain.last().is_none_or(|i| i.key != key || i.used != used) {
                chain.push(Input {
                    key,
                    used,
                    current,
                    stale: used != current,
                    pages: vec![],
                });
            }
            if let Some(page) = row.get(3)? {
                chain.last_mut().unwrap().pages.push(page);
            }
        }
        Ok(chain)
    }

    pub fn used_by(&self, key: &str) -> Result<(i64, Vec<Dependent>), Error> {
        let _snapshot = self.0.unchecked_transaction()?;
        let revision = self.latest(key)?;
        Ok((
            revision,
            self.dependents(key, revision, |_, _, latest| latest)?,
        ))
    }

    // Follow exact versions through old summaries. Check visibility only at
    // the end, because a current article can still cite an old summary.
    fn dependents(
        &self,
        source: &str,
        head: i64,
        visible: impl Fn(&str, i64, bool) -> bool,
    ) -> Result<Vec<Dependent>, Error> {
        let mut stmt = self.0.prepare_cached(
            "WITH RECURSIVE uses(k,v,used,direct) AS (
                SELECT key,revision,input_revision,1 FROM revision_inputs WHERE input_key=?1
                UNION
                SELECT i.key,i.revision,u.used,0 FROM uses u
                JOIN revision_inputs i ON i.input_key=u.k AND i.input_revision=u.v
             )
             SELECT k,v,used,max(direct),v=(SELECT max(revision) FROM revisions WHERE key=k)
             FROM uses WHERE k<>?1 GROUP BY k,v,used ORDER BY k,v,used",
        )?;
        let mut rows = stmt.query([source])?;
        let mut items: Vec<Dependent> = Vec::new();
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let revision = row.get(1)?;
            if !visible(&key, revision, row.get(4)?) {
                continue;
            }
            let direct = row.get(3)?;
            let used = row.get(2)?;
            if let Some(last) = items.last_mut()
                && last.key == key
                && last.revision == revision
            {
                last.used.push(used);
                last.direct |= direct;
            } else {
                items.push(Dependent {
                    key,
                    revision,
                    used: vec![used],
                    direct,
                });
            }
        }
        items.sort_by_key(|item| (item.used[0] == head, !item.direct));
        Ok(items)
    }

    pub(super) fn recorded_inputs(
        db: &Connection,
        key: &str,
        revision: i64,
    ) -> Result<Vec<Input>, Error> {
        let mut inputs: Vec<Input> = db
            .prepare_cached(
                "SELECT input_key, used, current, stale FROM inputs
                 WHERE key = ?1 AND revision = ?2 ORDER BY input_key",
            )?
            .query_map(params![key, revision], input)?
            .collect::<Result<_, _>>()?;
        if !inputs.is_empty() {
            let mut stmt = db.prepare_cached(
                "SELECT input_key,page FROM inspected_pages
                 WHERE key=?1 AND revision=?2 ORDER BY input_key,page",
            )?;
            let mut rows = stmt.query(params![key, revision])?;
            while let Some(row) = rows.next()? {
                let source: String = row.get(0)?;
                if let Ok(index) = inputs.binary_search_by(|i| i.key.cmp(&source)) {
                    inputs[index].pages.push(row.get(1)?);
                }
            }
        }
        Ok(inputs)
    }

    pub(super) fn newer_sources(
        db: &Connection,
        key: &str,
        revision: i64,
    ) -> Result<Vec<Input>, Error> {
        let mut stmt = ancestry(
            db,
            "SELECT k,v,(SELECT max(revision) FROM revisions WHERE key=k) AS head,1
             FROM tree WHERE (k,v)<>(?1,?2) AND head>v ORDER BY k,v DESC",
        )?;
        Ok(stmt
            .query_map(params![key, revision], input)?
            .collect::<Result<_, _>>()?)
    }

    pub fn changed_inputs(&self, key: &str, revision: i64) -> Result<Vec<Input>, Error> {
        Self::newer_sources(&self.0, key, revision)
    }

    // Editing the wording or restoring an article doesn't bring its
    // evidence up to date. Older articles have only the original save.
    pub(super) fn article_through(
        db: &Connection,
        key: &str,
        revision: i64,
    ) -> rusqlite::Result<Option<i64>> {
        db.prepare_cached(
            "SELECT coalesce(json_extract(p.details,'$.evidence_through'),l.id,0)
             FROM articles a LEFT JOIN article_provenance p USING(key,revision)
             LEFT JOIN revision_log l ON l.key=a.key AND
                l.revision=coalesce(json_extract(p.details,'$.written_revision'),a.revision)
             WHERE a.key=?1 AND a.revision=?2",
        )?
        .query_row((key, revision), |r| r.get(0))
        .optional()
    }

    // Unlike a revision, a reply is a separate note. A later one may
    // be worth reading without making a single claim in the answer false.
    pub(super) fn replies_since(
        db: &Connection,
        key: &str,
        revision: i64,
        through: Option<i64>,
    ) -> Result<Vec<super::Source>, Error> {
        let through = match through {
            Some(id) => Some(id),
            None => Self::article_through(db, key, revision)?,
        };
        Self::reply_thread(db, key, revision, through, None)
    }

    // Walk through earlier acknowledgements even if only the final reply
    // arrived after the article or question. UNION also stops malformed
    // message-ID cycles. Freeze every hop for a running Library question.
    fn reply_thread(
        db: &Connection,
        key: &str,
        revision: i64,
        after: Option<i64>,
        as_of: Option<i64>,
    ) -> Result<Vec<super::Source>, Error> {
        let mut stmt = ancestry(
            db,
            ", thread(k,v) AS (
                SELECT k,v FROM tree
                UNION
                SELECT m.reply,m.reply_revision
                FROM thread t JOIN mail_replies m ON m.key=t.k AND m.revision=t.v
                WHERE m.reply_revision=(
                    SELECT max(r.revision) FROM revisions r LEFT JOIN revision_log l USING(key,revision)
                    WHERE r.key=m.reply AND (?4 IS NULL OR l.id IS NULL OR l.id<=?4)
                )
             )
             SELECT k,v FROM thread t LEFT JOIN revision_log l ON l.key=k AND l.revision=v
             WHERE (k,v) NOT IN tree AND CASE WHEN ?4 IS NULL THEN
               l.id>?3
             ELSE NOT EXISTS (
               SELECT 1 FROM mail_replies m JOIN thread c ON m.reply=c.k AND m.reply_revision=c.v
               WHERE m.key=t.k AND m.revision=t.v
             ) END
             ORDER BY l.id DESC,k",
        )?;
        Ok(stmt
            .query_map(params![key, revision, after, as_of], |r| {
                Ok(super::Source {
                    key: r.get(0)?,
                    revision: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    #[cfg(target_os = "macos")]
    pub fn later_reply_count(&self, key: &str, revision: i64) -> Result<usize, Error> {
        Ok(Self::replies_since(&self.0, key, revision, None)?.len())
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

    pub fn attention(&self) -> Result<Vec<Attention>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT input_key, input_revision,
                    (SELECT max(revision) FROM revisions WHERE key=i.input_key),
                    1, key, revision FROM revision_inputs i
             WHERE revision = (SELECT max(revision) FROM revisions WHERE key=i.key)
               AND (input_key,input_revision) IN outdated ORDER BY key,input_key",
        )?;
        let mut result: Vec<Attention> = Vec::new();
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let key: String = row.get(4)?;
            if result.last().is_none_or(|item| item.key != key) {
                result.push(Attention {
                    key,
                    revision: row.get(5)?,
                    inputs: vec![],
                    review_first: None,
                });
            }
            result.last_mut().unwrap().inputs.push(input(row)?);
        }
        // A superseded input may already have a usable replacement. Only
        // block on the ones whose current version itself needs review.
        let pending: std::collections::HashSet<_> = result.iter().map(|r| r.key.clone()).collect();
        for item in &mut result {
            item.review_first = item
                .inputs
                .iter()
                .find(|i| pending.contains(&i.key))
                .map(|i| i.key.clone());
        }
        result.sort_by_key(|r| r.review_first.is_some());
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

#[cfg(target_os = "macos")]
fn hints<T: serde::Serialize>(
    note: &mut Value,
    field: &str,
    result: Result<impl Iterator<Item = T>, Error>,
) {
    let incomplete = if let Ok(mut rows) = result {
        let items: Vec<_> = rows.by_ref().take(crate::scope::READ_LIMIT).collect();
        if !items.is_empty() {
            note[field] = json!(items);
        }
        rows.next().is_some()
    } else {
        true
    };
    if incomplete {
        note[format!("{field}_incomplete")] = Value::Bool(true);
    }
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
        let withdrawn = self.withdrawn()?;
        for (key, at) in keys {
            let mut rows = stmt.query(params![key, at])?;
            let row = rows.next()?.ok_or(Error::Missing)?;
            if withdrawn.contains(key, row.get(0)?) {
                return Err(Error::Withdrawn);
            }
            let changed = row.get(3)?;
            let status =
                super::optional_json::<super::work::Work>(row, 4)?.map(|w| w.status(changed));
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
        let mut result = scope.call_in(&self.0, tool, args);
        // Explore has its own bounded relationships and excerpt accounting.
        if tool != "read" {
            return result;
        }
        // Link a stale answer to the revisions visible when this turn began.
        // Only keys in this scope can supply a hint. It isn't an opened source.
        let Some(notes) = result.get_mut("notes").and_then(Value::as_array_mut) else {
            return result;
        };
        for note in notes {
            let (key, revision) = scope.opened_key(note["key"].as_str().unwrap()).unwrap();
            let sources = Self::recorded_inputs(&self.0, key, revision).map(|rows| {
                rows.into_iter().filter_map(|mut source| {
                    source.current = scope.revision(&source.key)?;
                    source.stale = scope.stale(&source.key);
                    (source.used <= source.current).then(|| crate::input_json(&source))
                })
            });
            hints(note, "sources", sources);
            if note["stale"] == true {
                let changes = self.changed_inputs(key, revision).map(|rows| {
                    rows.into_iter().filter_map(|mut change| {
                        change.current = scope.revision(&change.key)?;
                        (change.current > change.used).then(|| crate::input_json(&change))
                    })
                });
                hints(note, "newer_sources", changes);
            }
            self.mail_hints(scope, key, revision, note);
            if scope.through.is_some() {
                let uses = self.dependents(key, revision, |k, v, _| scope.revision(k) == Some(v));
                hints(note, "used_by", uses.map(Vec::into_iter));
            }
        }
        result
    }

    fn mail_hints(&self, scope: &Scope, key: &str, revision: i64, note: &mut Value) {
        let Ok(messages) = brn2::mail::related(&self.0, key, revision) else {
            note["replies_incomplete"] = json!(true);
            return;
        };
        let visible = |key: &str, rev| scope.revision(key) == Some(rev);
        for (reply, field) in [(true, "replies"), (false, "in_reply_to")] {
            let linked = messages
                .iter()
                .filter(|m| m.reply == reply && visible(&m.key, m.revision));
            hints(
                note,
                field,
                Ok(linked.map(|m| json!({"key":m.key,"revision":m.revision}))),
            );
        }
        if let Some(through) = scope.through
            && (note.get("sources").is_some() || note.get("replies").is_some())
        {
            let ends = Self::reply_thread(&self.0, key, revision, None, Some(through));
            hints(
                note,
                "thread_ends",
                ends.map(|items| items.into_iter().filter(|m| visible(&m.key, m.revision))),
            );
        }
    }

    pub fn last_save(&self) -> Result<i64, Error> {
        Ok(self
            .0
            .query_row("SELECT coalesce(max(id),0) FROM revision_log", [], |r| {
                r.get(0)
            })?)
    }

    pub fn library_evidence(&self, scope: &mut Scope, question: &str) -> Result<Value, Error> {
        let _snapshot = self.0.unchecked_transaction()?;
        scope.through = Some(self.last_save()?);
        let withdrawn = self.withdrawn()?;
        let mut tasks = self.work_list()?;
        tasks.retain(|t| !withdrawn.contains(&t.key, t.revision));
        let statuses: std::collections::BTreeMap<_, _> = tasks
            .iter()
            .map(|task| (task.key.as_str(), task.status))
            .collect();
        let mut stmt = self.0.prepare(
            "SELECT r.key, r.revision, CASE WHEN p.pages>1 THEN
               (SELECT octet_length(body) FROM revisions WHERE key=r.key AND revision=r.revision)
               ELSE 0 END, p.pages, (r.key,r.revision) IN outdated
             FROM heads r LEFT JOIN pdf_documents p USING(key,revision)
             ORDER BY r.last_save DESC",
        )?;
        let mut rows = stmt.query([])?;
        let mut recent = Vec::new();
        let mut stale = Vec::new();
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let revision: i64 = row.get(1)?;
            if withdrawn.contains(&key, revision) {
                continue;
            }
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
        let mut overview = json!({"count":scope.count(),"recent_and_brief":recent,"stale_examples":stale,
            "outstanding_work":work,"since_review":changes.overview(&withdrawn)});
        let mut pins = self.pins()?;
        pins.retain(|key| scope.revision(key).is_some());
        if !pins.is_empty() {
            overview["pinned_notes"] = pins.into();
        }
        let hints = self.memory_hints(question)?;
        if !hints.is_empty() {
            overview["memory_topics"] = hints.into();
        }
        Ok(overview)
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn whole_library_and_single_note_checks_agree_across_an_updated_diamond() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Port',1,'old'),('A',1,'a'),('B',1,'b'),
                 ('Guide',1,'g'),('Print',1,'p'),('Other',1,'x');
             INSERT INTO revision_inputs VALUES ('A',1,'Port',1),('B',1,'Port',1),
                 ('Guide',1,'A',1),('Guide',1,'B',1),('Print',1,'Guide',1),
                 ('Print',1,'Other',1);",
        )
        .unwrap();
        let check = |expected: &[&str]| {
            let mut scope = Scope::default();
            db.library_evidence(&mut scope, "").unwrap();
            let attention = db.attention().unwrap();
            for key in ["Port", "A", "B", "Guide", "Print", "Other"] {
                let revision = db.latest(key).unwrap();
                let changed = expected.contains(&key);
                assert_eq!(
                    db.evidence_status(key, revision).unwrap().1,
                    changed,
                    "{key}"
                );
                assert_eq!(scope.stale(key), changed, "{key}");
                assert_eq!(
                    attention
                        .iter()
                        .any(|r| r.key == key && r.revision == revision),
                    changed,
                    "{key}"
                );
            }
        };
        check(&[]);
        db.0.execute_batch("INSERT INTO revisions VALUES ('Port',2,'new')")
            .unwrap();
        check(&["A", "B", "Guide", "Print"]);
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('A',2,'a2'),('B',2,'b2');
             INSERT INTO revision_inputs VALUES ('A',2,'Port',2),('B',2,'Port',2);",
        )
        .unwrap();
        check(&["Guide", "Print"]);
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Guide',2,'g2');
             INSERT INTO revision_inputs VALUES ('Guide',2,'B',2),('Guide',2,'A',2);",
        )
        .unwrap();
        check(&["Print"]);
        let list = db.attention().unwrap();
        assert_eq!(list[0].key, "Print");
        let sources = &list[0].inputs;
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].key, "Guide");
    }

    #[test]
    fn source_hints_follow_selected_evidence_even_without_markdown() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Announcement',1,'see the notice'),('Scan',1,'gate B'),
                ('Private',1,'not for this question');
             INSERT INTO revision_inputs VALUES ('Announcement',1,'Scan',1),('Announcement',1,'Private',1);
             INSERT INTO inspected_pages VALUES ('Announcement',1,'Scan',4);"
        ).unwrap();
        let mut selected = db
            .snapshot(&["Announcement".into(), "Scan".into()])
            .unwrap();
        db.0.execute_batch("INSERT INTO revisions VALUES ('Scan',2,'late change')")
            .unwrap();
        let answer = db.library_tool(&mut selected, "read", &json!({"keys":["Announcement"]}));
        assert_eq!(
            answer["notes"][0]["sources"],
            json!([
                {"key":"Scan","used":1,"current":1,"pages":[4]}
            ])
        );
        let encoded = answer.to_string();
        for hidden in [
            "Private",
            "gate B",
            "late change",
            "stale",
            "sources_incomplete",
        ] {
            assert!(!encoded.contains(hidden), "{encoded}");
        }
        assert_eq!(selected.opened.len(), 1);
    }

    #[test]
    fn a_source_points_to_current_dependents_only_in_the_frozen_library() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Port',1,'old'),('Summary',1,'one'),('Guide',1,'two');
             INSERT INTO revision_inputs VALUES ('Summary',1,'Port',1),('Guide',1,'Summary',1);
             INSERT INTO revisions VALUES ('Port',2,'correction');",
        )
        .unwrap();
        let mut scope = crate::scope::Scope::default();
        db.library_evidence(&mut scope, "").unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Guide',2,'different'),('Later',1,'new');
             INSERT INTO revision_inputs VALUES ('Later',1,'Port',2);",
        )
        .unwrap();
        let read = json!({"keys":["Port"]});
        let answer = db.library_tool(&mut scope, "read", &read);
        assert_eq!(
            answer["notes"][0]["used_by"],
            json!([
                {"key":"Summary","revision":1,"used":[1],"direct":true},
                {"key":"Guide","revision":1,"used":[1],"direct":false}
            ])
        );
        assert_eq!(scope.opened.len(), 1);
        let mut selected = db.snapshot(&["Port".into()]).unwrap();
        let single = db.library_tool(&mut selected, "read", &read);
        assert!(single["notes"][0].get("used_by").is_none());
        assert!(!single.to_string().contains("Summary"));
    }

    #[test]
    fn correction_hints_stop_at_the_turn_boundary() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Port',1,'old'),('Day',1,'old'),('Guide',1,'summary');
           INSERT INTO revision_inputs VALUES ('Guide',1,'Port',1),('Guide',1,'Day',1);
           INSERT INTO revisions VALUES ('Port',2,'first correction');",
        )
        .unwrap();
        let mut scope = crate::scope::Scope::default();
        db.library_evidence(&mut scope, "").unwrap();
        db.0.execute_batch("INSERT INTO revisions VALUES ('Port',3,'late'),('Day',2,'late')")
            .unwrap();
        let answer = db.library_tool(&mut scope, "read", &json!({"keys":["Guide"]}));
        assert_eq!(
            answer["notes"][0]["newer_sources"],
            json!([{"key":"Port","used":1,"current":2}])
        );
        assert_eq!(scope.opened.len(), 1);
    }

    #[test]
    fn equivalent_names_cannot_cross_the_selection_or_resolve_an_ambiguous_request() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        let a = "A\u{30a}";
        let b = "Å";
        db.0.execute(
            "INSERT INTO revisions VALUES (?1,1,'first'),(?2,1,'second')",
            (a, b),
        )
        .unwrap();
        let mut both = db.snapshot(&[a.into(), b.into()]).unwrap();
        let read =
            |s: &mut crate::scope::Scope, k: &str| db.library_tool(s, "read", &json!({"keys":[k]}));
        assert!(read(&mut both, "Å").get("error").is_some());
        assert!(both.opened.is_empty());
        assert_eq!(read(&mut both, b)["notes"][0]["text"], "second");
        let mut one = db.snapshot(&[a.into()]).unwrap();
        assert!(read(&mut one, "å").get("error").is_some());
        assert!(read(&mut one, "A").get("error").is_some());
        let opened = read(&mut one, b);
        assert_eq!(opened["notes"][0]["text"], "first");
        assert_eq!(opened["notes"][0]["key"], a);
        assert_eq!(one.opened.keys().collect::<Vec<_>>(), [a]);
    }

    #[test]
    fn save_order_and_day_filter_respect_the_question_snapshot_and_scope() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch("INSERT INTO revisions VALUES ('Dock',1,'x'),('B',1,'Dock'),('Z',1,'Dock');
             UPDATE revision_log SET recorded_at=datetime('2025-03-19 23:59','utc') WHERE key='B';
             UPDATE revision_log SET recorded_at=datetime('2025-03-20 00:01','utc') WHERE key!='B';").unwrap();
        let mut scope = crate::scope::Scope::default();
        db.library_evidence(&mut scope, "").unwrap();
        db.0.execute_batch("INSERT INTO revisions VALUES ('B',2,'Dock'),('A',1,'Dock');")
            .unwrap();
        let newest = json!({"query":"Dock","order":"newest"});
        let saved = json!({"query":"Dock","saved_on":"2025-03-19"});
        let top = db.library_tool(&mut scope, "search", &newest);
        assert_eq!(top["matches"][0]["key"], "Z");
        assert_eq!(top["matches"][1]["revision"], 1);
        assert_eq!(top["matches"].as_array().unwrap().len(), 3);
        let day = db.library_tool(&mut scope, "search", &saved);
        assert_eq!(day["matches"], json!([{"key":"B","revision":1}]));
        assert!(scope.opened.is_empty());
        let mut restricted = db.snapshot(&["B".into(), "Z".into()]).unwrap();
        for ask in [newest, saved] {
            assert!(
                db.library_tool(&mut restricted, "search", &ask)
                    .get("error")
                    .is_some()
            );
        }
    }

    #[test]
    fn library_search_read_and_backlinks_keep_the_revisions_seen_before_a_late_edit() {
        let home = tempfile::tempdir().unwrap();
        let db = Notes::open(home.path()).unwrap();
        db.0.execute_batch(
            "INSERT INTO revisions VALUES ('Cedar',1,'22:40'),('Link',1,'See [[Cedar]]');
             UPDATE revision_log SET recorded_at='2024-01-03T12:00:00.000Z' WHERE key='Cedar';",
        )
        .unwrap();
        let mut scope = crate::scope::Scope::default();
        db.library_evidence(&mut scope, "").unwrap();
        let second = Notes::open(home.path()).unwrap();
        second
            .0
            .execute_batch(
                "INSERT INTO revisions VALUES ('Cedar',2,'22:55'), ('Link',2,'Newer'),
             ('Unseen',1,'[[Cedar]]');",
            )
            .unwrap();
        let mut ask = |tool, args| db.library_tool(&mut scope, tool, &args);
        assert_eq!(
            ask("search", json!({"query":"22:55"})),
            json!({"matches":[]})
        );
        assert_eq!(
            ask("search", json!({"query":"22:40"}))["matches"],
            json!([{"key":"Cedar","revision":1}])
        );
        assert_eq!(
            ask("read", json!({"keys":["Unseen"]}))["error"],
            "unavailable"
        );
        let response = ask("read", json!({"keys":["Cedar"]}));
        assert_eq!(response["notes"][0]["text"], "22:40");
        assert!(
            response["notes"][0]["saved_local"]
                .as_str()
                .unwrap()
                .starts_with("2024-01-")
        );
        assert!(response["notes"][0].get("stale").is_none());
        assert_eq!(response["notes"][0]["backlinks"], json!(["Link"]));
        assert_eq!(scope.opened.len(), 1);
        assert_eq!(scope.opened["Cedar"], 1);
    }
}
