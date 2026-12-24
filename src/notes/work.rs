//! A commitment is a readable, versioned note. Its structured fields are
//! written with the text. An old receipt stays true of the version it names.
pub use super::conversations::Source;
use super::{Edit, Error, Kind, Notes};
use crate::{Failure, revision, storage, usage};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt::Write;

// Clients can only propose an open item. Completion and evidence always
// come from the owner.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    pub step: String,
    pub waiting_for: Option<String>,
    pub by: Option<String>,
    pub document: Option<String>,
}

impl Draft {
    pub fn to_work(&self, chat: Option<i64>, turn: usize) -> Work {
        Work {
            step: self.step.clone(),
            waiting_for: self.waiting_for.clone(),
            by: self.by.clone(),
            document: self.document.clone(),
            suggested_in: chat.map(|id| (id, turn + 1)),
            ..Default::default()
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Work {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested_in: Option<(i64, usize)>,
    pub step: String,
    pub waiting_for: Option<String>,
    pub by: Option<String>,
    pub document: Option<String>,
    pub completion: Option<Completion>,
    pub cancelled: bool,
    pub reason: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Completion {
    pub on: String,
    pub version: Option<i64>,
    pub evidence: Option<Source>,
    pub note: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Mine,
    Waiting,
    Review,
    Done,
    Cancelled,
}

impl Status {
    pub(super) fn priority(self, by: Option<&str>) -> (u8, Option<&str>) {
        match self {
            Self::Review => (0, by),
            Self::Mine | Self::Waiting if by.is_some() => (1, by),
            Self::Mine | Self::Waiting => (2, None),
            Self::Done | Self::Cancelled => (3, None),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Record {
    pub key: String,
    pub revision: i64,
    pub recorded_at: String,
    #[serde(flatten)]
    pub work: Work,
    pub status: Status,
    pub document_revision: Option<i64>,
    pub changed_sources: Vec<String>,
}

impl Record {
    pub fn outstanding(&self) -> bool {
        !matches!(self.status, Status::Done | Status::Cancelled)
    }
}

fn invalid(message: &str) -> Failure {
    (2, "input", message.into())
}

impl Work {
    pub(super) fn read_status(
        data: Option<String>,
        changed: bool,
    ) -> Result<Option<Status>, Error> {
        data.map(|s| {
            serde_json::from_str::<Self>(&s)
                .map(|w| w.status(changed))
                .map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        0,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                    .into()
                })
        })
        .transpose()
    }

    fn status(&self, changed: bool) -> Status {
        if self.cancelled {
            Status::Cancelled
        } else if self.completion.is_some() {
            if changed {
                Status::Review
            } else {
                Status::Done
            }
        } else if self.waiting_for.is_some() {
            Status::Waiting
        } else {
            Status::Mine
        }
    }

    fn markdown(&self) -> String {
        let mut text = format!("# {}\n\n", self.step);
        let state = if self.cancelled {
            "Cancelled"
        } else if self.completion.is_some() {
            "Completion recorded for the evidence below. Check for newer versions."
        } else {
            "Open"
        };
        let _ = writeln!(text, "Commitment · {state}");
        let closed = self.cancelled || self.completion.is_some();
        match (&self.waiting_for, closed) {
            (Some(person), true) => {
                let _ = writeln!(text, "Previously waiting on {person}.");
            }
            (None, true) => text.push_str("Previously assigned to the library owner.\n"),
            (Some(person), false) => {
                let _ = writeln!(text, "Waiting on {person} for the next step.");
            }
            (None, false) => text.push_str("Next step belongs to the library owner.\n"),
        }
        if let Some(date) = &self.by {
            let when = if self.waiting_for.is_some() {
                "Follow up"
            } else {
                "Due"
            };
            let prefix = if closed { "Original date · " } else { "" };
            let _ = writeln!(text, "{prefix}{when} on {date}.");
        }
        if let Some(key) = &self.document {
            match self.completion.as_ref().and_then(|c| c.version) {
                Some(version) => {
                    let _ = writeln!(
                        text,
                        "Document covered by this record: [[{key}@{version}]]."
                    );
                }
                None => {
                    let _ = writeln!(text, "Related document: [[{key}]].");
                }
            }
        }
        if let Some(done) = &self.completion {
            let _ = writeln!(text, "\nCompletion date: {}.", done.on);
            if let Some(source) = &done.evidence {
                let _ = writeln!(
                    text,
                    "Evidence selected by the owner: [[{}@{}]].",
                    source.key, source.revision
                );
            }
            if let Some(note) = &done.note {
                let _ = writeln!(text, "Owner's account: {note}");
            }
        }
        if let Some(reason) = &self.reason {
            let _ = writeln!(text, "\n{reason}");
        }
        text
    }
}

impl Notes {
    // Keep the revision beside the displayed title. A new import can arrive
    // between seeing a subject line in the picker and choosing that row.
    pub fn note_previews(&self, excluding: Option<&str>) -> Result<Vec<(Source, String)>, Error> {
        let mut query = self.0.prepare(
            "SELECT r.key, r.revision, substr(r.body,1,320) FROM revisions r
             JOIN (SELECT key, max(revision) AS revision FROM revisions GROUP BY key)
             USING(key,revision) LEFT JOIN work_records w USING(key,revision)
             WHERE w.key IS NULL AND r.key IS NOT ?1 ORDER BY r.rowid DESC",
        )?;
        Ok(query
            .query_map([excluding], |row| {
                Ok((
                    Source {
                        key: row.get(0)?,
                        revision: row.get(1)?,
                    },
                    row.get(2)?,
                ))
            })?
            .collect::<Result<_, _>>()?)
    }

    // data_version notices commits by other connections. total_changes
    // covers this one, and midnight changes the due-date labels.
    pub fn work_clock(&self) -> Result<(i64, u64, String), Error> {
        let version = self
            .0
            .query_row("PRAGMA data_version", [], |row| row.get(0))?;
        Ok((version, self.0.total_changes(), self.local_date(0)?))
    }

    // The list shows which link needs attention. When the owner opens
    // Compare, also find the original revisions behind a stale summary.
    pub fn superseded_evidence(&self, record: &Record) -> Result<Vec<Source>, Error> {
        let mut stmt = self.0.prepare_cached(
            "WITH RECURSIVE cited(k,v) AS (
                 SELECT input_key, input_revision FROM revision_inputs
                 WHERE key=?1 AND revision=?2
                 UNION
                 SELECT i.input_key,i.input_revision FROM cited
                 JOIN revision_inputs i ON i.key=k AND i.revision=v
             )
             SELECT k,v FROM cited
             WHERE EXISTS(SELECT 1 FROM revisions WHERE key=k AND revision>v)
             ORDER BY k,v DESC",
        )?;
        Ok(stmt
            .query_map(params![record.key, record.revision], |row| {
                Ok(Source {
                    key: row.get(0)?,
                    revision: row.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    pub fn next_work_key(&self) -> Result<String, Error> {
        let keys = self.keys()?;
        let mut n: i64 = self.0.query_row(
            "SELECT count(*)+1 FROM work_records WHERE revision=1",
            [],
            |row| row.get(0),
        )?;
        while keys.binary_search(&format!("Work-{n}")).is_ok() {
            n += 1;
        }
        Ok(format!("Work-{n}"))
    }

    pub fn local_date(&self, days: i32) -> Result<String, Error> {
        Ok(self
            .0
            .query_row("SELECT date('now','localtime',?1||' days')", [days], |r| {
                r.get(0)
            })?)
    }

    pub fn check_date(&self, date: &str) -> Result<(), Failure> {
        let valid: bool = self
            .0
            .query_row(
                "SELECT length(?1)=10 AND date(?1,'+0 days') IS ?1 AND ?1>='0001-01-01'",
                [date],
                |r| r.get(0),
            )
            .map_err(|e| storage(e.into()))?;
        if valid {
            Ok(())
        } else {
            Err(invalid("Use a real date in YYYY-MM-DD format."))
        }
    }

    // One snapshot includes the current document and any changed inputs,
    // including corrections further back in the chain of evidence.
    fn records(&self, key: Option<&str>, history: bool) -> Result<Vec<Record>, Error> {
        let mut stmt = self.0.prepare(
            "SELECT w.key, w.revision, w.recorded_at, w.data,
                    (SELECT max(revision) FROM revisions WHERE key=json_extract(w.data,'$.document')),
                    (SELECT json_group_array(input_key) FROM inputs
                     WHERE key=w.key AND revision=w.revision AND stale)
             FROM work_records w
             WHERE (?1 IS NULL OR w.key=?1) AND
             (?2 OR w.revision=(SELECT max(revision) FROM revisions WHERE key=w.key))
             ORDER BY w.rowid DESC"
        )?;
        let mut rows = stmt.query(params![key, history])?;
        let mut records = vec![];
        while let Some(row) = rows.next()? {
            let parse = |e| {
                rusqlite::Error::FromSqlConversionFailure(
                    3,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            };
            let work: Work = serde_json::from_str(&row.get::<_, String>(3)?).map_err(parse)?;
            let changed_sources: Vec<String> =
                serde_json::from_str(&row.get::<_, String>(5)?).map_err(parse)?;
            records.push(Record {
                key: row.get(0)?,
                revision: row.get(1)?,
                recorded_at: row.get(2)?,
                status: work.status(!changed_sources.is_empty()),
                work,
                document_revision: row.get(4)?,
                changed_sources,
            });
        }
        Ok(records)
    }

    pub fn work_list(&self) -> Result<Vec<Record>, Error> {
        let mut rows = self.records(None, false)?;
        rows.sort_by(|a, b| {
            a.status
                .priority(a.work.by.as_deref())
                .cmp(&b.status.priority(b.work.by.as_deref()))
        });
        Ok(rows)
    }

    pub fn work_record(&self, key: &str) -> Result<Record, Error> {
        self.records(Some(key), false)?.pop().ok_or(Error::Missing)
    }

    pub fn work_history(&self, key: &str) -> Result<Vec<Record>, Error> {
        let records = self.records(Some(key), true)?;
        if records.is_empty() {
            Err(Error::Missing)
        } else {
            Ok(records)
        }
    }

    pub fn record_work(
        &mut self,
        key: &str,
        base: i64,
        work: &Work,
        observed: Option<i64>,
    ) -> Result<Record, Failure> {
        if key.trim().is_empty()
            || key.contains("[[")
            || key.contains("]]")
            || key.chars().any(char::is_control)
            || key == "brief"
        {
            return Err(invalid("Choose a short, unused name for this item."));
        }
        if work.step.trim().is_empty() || work.step.chars().any(char::is_control) {
            return Err(invalid("Describe the next step in one line."));
        }
        if let Some(name) = &work.waiting_for
            && (name.trim().is_empty() || name.chars().any(char::is_control))
        {
            return Err(invalid("Name the person you are waiting on."));
        }
        if let Some(date) = &work.by {
            self.check_date(date)?;
        }
        let mut inputs = vec![];
        let proof = work.completion.as_ref();
        if let Some(document) = &work.document {
            if key == document || document.contains("]]") {
                return Err(invalid("Choose a separate document."));
            }
            let version = proof.and_then(|c| c.version);
            if proof.is_some() && version.is_none() {
                return Err(invalid(
                    "Choose the exact document version covered by this record.",
                ));
            }
            let note = self.read(document, version).map_err(storage)?;
            if note.work_status.is_some() {
                return Err(invalid("Choose a note or an imported document."));
            }
            if let Some(v) = version {
                inputs.push((document.as_str(), v));
            }
        } else if proof.is_some_and(|c| c.version.is_some()) {
            return Err(invalid("Link a document before choosing a version."));
        }
        if let Some(done) = proof {
            self.check_date(&done.on)?;
            if done.on > self.local_date(0).map_err(storage)? {
                return Err(invalid("Completion cannot be in the future."));
            }
            if done.evidence.is_none() && done.note.as_ref().is_none_or(|n| n.trim().is_empty()) {
                return Err(invalid("Add a receipt or describe what happened."));
            }
            if let Some(source) = &done.evidence {
                if source.key == key
                    || Some(&source.key) == work.document.as_ref()
                    || source.key.contains("]]")
                {
                    return Err(invalid("Choose a separate receipt or confirmation."));
                }
                if self
                    .evidence_status(&source.key, source.revision)
                    .map_err(storage)?
                    .0
                    != source.revision
                {
                    return Err(storage(Error::Stale(source.key.clone())));
                }
                let evidence = self
                    .read(&source.key, Some(source.revision))
                    .map_err(storage)?;
                if evidence.work_status.is_some() {
                    return Err(invalid("Use a receipt or confirmation as evidence."));
                }
                if let Some(document) = &work.document {
                    let versions: Vec<_> = crate::references::in_text(&evidence.text)
                        .filter(|(k, _)| k == document)
                        .filter_map(|(_, v)| v)
                        .collect();
                    if !versions.is_empty() && !versions.contains(&done.version.unwrap()) {
                        return Err(invalid("Receipt names a different version."));
                    }
                }
                inputs.push((source.key.as_str(), source.revision));
            }
        }
        let revision = self
            .commit(
                key,
                base,
                Edit::Save {
                    body: work.markdown(),
                    file: None,
                },
                &inputs,
                Kind::Work(work, observed),
            )
            .map_err(storage)?;
        self.work_history(key)
            .map_err(storage)?
            .into_iter()
            .find(|r| r.revision == revision)
            .ok_or_else(|| storage(Error::Missing))
    }
}

// Give the client the same order as My work. People, bodies and dates
// belong in explicit reads, including when there are more than 30 tasks.
#[cfg(target_os = "macos")]
pub(super) fn overview(items: &[Record]) -> Value {
    let open = items.iter().filter(|r| r.outstanding());
    let keys: Vec<_> = open.clone().take(30).map(|r| (&r.key, r.status)).collect();
    let count = open.clone().count();
    let mut work = json!({"count":count,"keys_and_status":keys});
    if count > keys.len() {
        work["partial"] = json!(true);
        work["waiting"] = json!(open.filter(|r| r.status == Status::Waiting).count());
    }
    work
}

pub fn summary(items: &[Record]) -> Value {
    json!({"outstanding":items.iter().filter(|r|r.outstanding()).count(),"items":items})
}

fn fields(step: &str, mut args: &[String]) -> Result<Work, Failure> {
    let mut work = Work {
        step: step.trim().into(),
        ..Default::default()
    };
    while let [flag, value, rest @ ..] = args {
        let field = match flag.as_str() {
            "--waiting" => &mut work.waiting_for,
            "--by" => &mut work.by,
            "--document" => &mut work.document,
            _ => return Err(usage()),
        };
        if field.replace(value.trim().to_owned()).is_some() {
            return Err(usage());
        }
        args = rest;
    }
    if !args.is_empty() {
        return Err(usage());
    }
    Ok(work)
}

pub fn run(db: &mut Notes, args: &[String]) -> Result<Value, Failure> {
    let (cmd, args) = args
        .split_first()
        .map_or(("list", &[][..]), |(c, a)| (c.as_str(), a));
    let item = match (cmd, args) {
        ("list", []) => return Ok(summary(&db.work_list().map_err(storage)?)),
        ("show", [key]) => db.work_record(key).map_err(storage)?,
        ("history", [key]) => return Ok(json!({"items":db.work_history(key).map_err(storage)?})),
        ("add", [key, step, rest @ ..]) => db.record_work(key, 0, &fields(step, rest)?, None)?,
        ("edit" | "reopen" | "cancel" | "done", [key, base, rest @ ..]) => {
            let base = revision(base)?;
            let current = db.work_record(key).map_err(storage)?;
            if current.revision != base {
                return Err(storage(Error::Stale(key.clone())));
            }
            let mut work = current.work;
            match cmd {
                "edit" => {
                    if work.completion.is_some() || work.cancelled {
                        return Err(invalid("Reopen the item to edit its next step."));
                    }
                    let (step, options) = rest.split_first().ok_or_else(usage)?;
                    let suggested_in = work.suggested_in;
                    work = fields(step, options)?;
                    work.suggested_in = suggested_in;
                }
                "reopen" | "cancel" if rest.len() <= 1 => {
                    if cmd == "reopen" && work.completion.is_none() && !work.cancelled {
                        return Err(invalid("This task is already open."));
                    }
                    if cmd == "cancel" && matches!(current.status, Status::Done | Status::Cancelled)
                    {
                        return Err(invalid("This task is already closed."));
                    }
                    work.completion = None;
                    work.cancelled = cmd == "cancel";
                    work.reason = rest.first().cloned();
                }
                "done" if !work.cancelled => {
                    let mut done = Completion {
                        on: db.local_date(0).map_err(storage)?,
                        ..Default::default()
                    };
                    let mut options = rest;
                    while let [flag, value, tail @ ..] = options {
                        options = tail;
                        match flag.as_str() {
                            "--note" if done.note.is_none() => {
                                done.note = Some(value.trim().into())
                            }
                            "--on" => done.on = value.clone(),
                            "--version" if done.version.is_none() => {
                                done.version = Some(revision(value)?)
                            }
                            "--evidence" if done.evidence.is_none() => {
                                let (rev, tail) = options.split_first().ok_or_else(usage)?;
                                done.evidence = Some(Source {
                                    key: value.clone(),
                                    revision: revision(rev)?,
                                });
                                options = tail;
                            }
                            _ => return Err(usage()),
                        }
                    }
                    if !options.is_empty() {
                        return Err(usage());
                    }
                    work.completion = Some(done);
                    work.reason = None;
                }
                _ => return Err(usage()),
            }
            let observed = if cmd == "done" {
                current.document_revision
            } else {
                None
            };
            db.record_work(key, base, &work, observed)?
        }
        _ => return Err(usage()),
    };
    Ok(json!(item))
}
