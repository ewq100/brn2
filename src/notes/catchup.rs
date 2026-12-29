//! The explicit, library-wide catch-up point follows commit order. Wall time
//! labels a save and the local calendar determines which follow-ups are due.
//! No old revision is assigned the time the owner installed this version.
use super::{
    Error, Notes,
    work::{Record, Status},
};
use crate::{Failure, revision, usage};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Period {
    New,
    Today,
    Yesterday,
}

#[derive(Serialize)]
pub struct Review {
    pub id: i64,
    through: i64,
    as_of: String,
    day: String,
    pub local_time: String,
}

#[derive(Serialize)]
pub struct Attention {
    pub by: Option<String>,
    pub waiting_for: Option<String>,
    pub changed_sources: Vec<String>,
}

#[derive(Serialize, Default)]
pub struct Item {
    pub key: String,
    pub revision: i64,
    pub saves: i64,
    pub previous: Option<i64>,
    // Absent when a task needs attention without itself having been edited.
    pub recorded_at: Option<String>,
    pub local_time: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub work_status: Option<Status>,
    pub attention: Option<Attention>,
}

impl Item {
    // If a note was both created and edited within this period, compare
    // its first and last saves. Keep previous unchanged for the full list.
    pub fn comparison_base(&self) -> Option<i64> {
        self.previous.or_else(|| (self.saves > 1).then_some(1))
    }

    pub fn new_note(&self) -> bool {
        self.previous.is_none()
            && self.saves == 1
            && self.attention.is_none()
            && self.work_status.is_none()
    }
}

#[derive(Serialize)]
pub struct Report {
    pub last_check: Option<Review>,
    pub earlier_undated: bool,
    pub day: String,
    pub as_of: String,
    pub mark: Option<String>,
    pub items: Vec<Item>,
}

#[cfg(target_os = "macos")]
impl Report {
    // Discovery is an index. Titles, people, due dates, changed text and
    // the local mark token stay out of the model's initial context.
    pub fn overview(&self, withdrawn: &super::memory::Withdrawn) -> Value {
        let visible = self
            .items
            .iter()
            .filter(|row| !withdrawn.contains(&row.key, row.revision));
        let count = visible.clone().count();
        let items: Vec<_> = visible
            .take(10)
            .map(|row| {
                let mut item = json!({"key":row.key,"revision":row.revision});
                if let Some(at) = &row.local_time {
                    item["saved_local"] = json!(at);
                    item["previous"] = json!(row.previous);
                }
                if let Some(a) = &row.attention {
                    item["attention"] = json!(if !a.changed_sources.is_empty() {
                        "check_evidence"
                    } else if a.waiting_for.is_some() {
                        "follow_up"
                    } else {
                        "due"
                    });
                }
                item
            })
            .collect();
        json!({
            "last_review_local":self.last_check.as_ref().map(|r|&r.local_time),
            "as_of_utc":self.as_of,
            "earlier_undated":self.earlier_undated,
            "count":count,"partial":items.len()<count,"items":items
        })
    }
}

impl Notes {
    // The question screen only needs a dot. Keep note bodies and the list
    // of affected evidence out of its polling path.
    pub fn has_changes(
        &self,
        work: &[Record],
        today: &str,
        captures: &std::collections::BTreeSet<String>,
    ) -> Result<bool, Error> {
        let last = self.last_check()?;
        // Only mute the exact initial saves made by this TUI session.
        // The report and its explicit review point stay library-wide.
        let mut stmt = self
            .0
            .prepare_cached("SELECT key,revision FROM revision_log WHERE id>?1 ORDER BY id DESC")?;
        let mut rows = stmt.query([last.as_ref().map_or(0, |r| r.through)])?;
        while let Some(row) = rows.next()? {
            if row.get::<_, i64>(1)? != 1 || !captures.contains(row.get::<_, String>(0)?.as_str()) {
                return Ok(true);
            }
        }
        Ok(work.iter().any(|r| {
            matches!(r.status, Status::Mine | Status::Waiting)
                && r.work
                    .by
                    .as_deref()
                    .is_some_and(|by| newly_due(by, today, last.as_ref()))
        }))
    }

    fn last_check(&self) -> Result<Option<Review>, Error> {
        Ok(self
            .0
            .query_row(
                "SELECT id,through,as_of,day,strftime('%Y-%m-%d %H:%M',as_of,'localtime')
             FROM reviews ORDER BY id DESC LIMIT 1",
                [],
                |row| {
                    Ok(Review {
                        id: row.get(0)?,
                        through: row.get(1)?,
                        as_of: row.get(2)?,
                        day: row.get(3)?,
                        local_time: row.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn catch_up(&self, period: Period) -> Result<Report, Error> {
        let tx = self.0.unchecked_transaction()?;
        let tasks = if period == Period::New {
            self.work_list()?
        } else {
            vec![]
        };
        let report = self.changes_in_snapshot(period, tasks, true)?;
        tx.commit()?;
        Ok(report)
    }

    pub fn saves(&self, item: &Item, day: Option<&str>) -> Result<Vec<(i64, String)>, Error> {
        let mut query = self.0.prepare(
            "SELECT revision,strftime('%Y-%m-%d %H:%M:%S',recorded_at,'localtime')
             FROM revision_log WHERE key=?1 AND revision>?2 AND revision<=?3
             AND (?4 IS NULL OR date(recorded_at,'localtime')=?4) ORDER BY revision DESC",
        )?;
        Ok(query
            .query_map(
                params![item.key, item.previous.unwrap_or(0), item.revision, day],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?
            .collect::<Result<_, _>>()?)
    }

    // Also called inside the read transaction that freezes a Library chat.
    pub(super) fn changes_in_snapshot(
        &self,
        period: Period,
        tasks: Vec<Record>,
        previews: bool,
    ) -> Result<Report, Error> {
        let (through, as_of, day): (i64, String, String) = self.0.query_row(
            "SELECT coalesce(max(id),0),strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                    date('now','localtime',?1) FROM revision_log",
            [if period == Period::Yesterday {
                "-1 day"
            } else {
                "+0 days"
            }],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let last_check = self.last_check()?;
        let (base, after) = last_check.as_ref().map_or((0, 0), |r| (r.id, r.through));
        let since = period == Period::New;
        let earlier_undated = self.0.query_row(
            "SELECT (SELECT count(*) FROM revisions) > (SELECT count(*) FROM revision_log)",
            [],
            |r| r.get(0),
        )?;
        // Never order by the clock. The id also freezes the upper bound when
        // another writer saves the same document between opening and marking.
        let filter = if since {
            "id > ?1"
        } else {
            "date(recorded_at,'localtime')=?1"
        };
        let (text, joins) = if previews {
            (
                "substr(r.body,1,1024),substr(p.body,1,1024)",
                "JOIN revisions r ON r.key=l.key AND r.revision=l.revision
              LEFT JOIN revisions p ON p.key=l.key AND p.revision=e.prior",
            )
        } else {
            ("'',NULL", "")
        };
        let mut query = self.0.prepare(&format!(
            "WITH edits AS (
               SELECT key,min(revision)-1 AS prior,max(id) AS last,count(*) AS saves
               FROM revision_log WHERE {filter} GROUP BY key
             )
             SELECT l.key,l.revision,nullif(e.prior,0),l.recorded_at,
                    strftime('%Y-%m-%d %H:%M',l.recorded_at,'localtime'),
                    {text},e.saves
             FROM edits e JOIN revision_log l ON l.id=e.last
             {joins}
             ORDER BY l.id DESC"
        ))?;
        let boundary: &dyn rusqlite::ToSql = if since { &after } else { &day };
        let mut items = query
            .query_map([boundary], |row| {
                let text: String = row.get(5)?;
                let preview = row.get::<_, Option<String>>(6)?.and_then(|before| {
                    let mut old = before.lines();
                    text.lines()
                        .find(|line| Some(*line) != old.next())
                        .map(str::trim)
                        .filter(|line| !line.is_empty())
                        .map(|line| line.chars().take(180).collect())
                });
                Ok(Item {
                    key: row.get(0)?,
                    revision: row.get(1)?,
                    saves: row.get(7)?,
                    previous: row.get(2)?,
                    recorded_at: row.get(3)?,
                    local_time: row.get(4)?,
                    preview,
                    work_status: None,
                    title: text
                        .lines()
                        .map(str::trim)
                        .find(|s| !s.is_empty())
                        .unwrap_or("")
                        .trim_start_matches('#')
                        .trim()
                        .chars()
                        .take(160)
                        .collect(),
                    attention: None,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        if since {
            self.add_attention(&mut items, last_check.as_ref(), &day, tasks)?;
        }
        Ok(Report {
            last_check,
            earlier_undated,
            day,
            mark: since.then(|| format!("{base}/{through}/{as_of}")),
            as_of,
            items,
        })
    }

    fn add_attention(
        &self,
        items: &mut Vec<Item>,
        last: Option<&Review>,
        day: &str,
        tasks: Vec<Record>,
    ) -> Result<(), Error> {
        let saved: BTreeMap<_, _> = items
            .iter()
            .enumerate()
            .map(|(i, row)| (row.key.clone(), i))
            .collect();
        // Walk from new saves to the exact revisions that relied on older
        // evidence. Only current dependents belong in this review.
        let mut affected: BTreeMap<(String, i64), Vec<String>> = BTreeMap::new();
        let mut query = self.0.prepare(
            "WITH RECURSIVE affected(k,v,source) AS (
                SELECT i.key,i.revision,l.key FROM revision_log l
                JOIN revision_inputs i ON i.input_key=l.key AND i.input_revision<l.revision
                WHERE l.id>?1
                UNION
                SELECT i.key,i.revision,a.source FROM affected a
                JOIN revision_inputs i ON i.input_key=a.k AND i.input_revision=a.v
             )
             SELECT k,v,source FROM affected
             WHERE v=(SELECT max(revision) FROM revisions WHERE key=k)
             ORDER BY source",
        )?;
        let mut rows = query.query([last.map_or(0, |r| r.through)])?;
        while let Some(row) = rows.next()? {
            affected
                .entry((row.get(0)?, row.get(1)?))
                .or_default()
                .push(row.get(2)?);
        }
        let mut order = BTreeMap::new();
        for task in tasks {
            let index = saved.get(&task.key);
            if let Some(&i) = index {
                items[i].work_status = Some(task.status);
            }
            let mut changed_sources = affected
                .remove(&(task.key.clone(), task.revision))
                .unwrap_or_default();
            match task.status {
                Status::Review => {
                    if changed_sources.is_empty() && index.is_some() {
                        changed_sources = task.changed_sources;
                    }
                    if changed_sources.is_empty() {
                        continue;
                    }
                }
                Status::Waiting | Status::Mine => {
                    let Some(by) = task.work.by.as_deref() else {
                        continue;
                    };
                    if !newly_due(by, day, if index.is_some() { None } else { last }) {
                        continue;
                    }
                }
                _ => continue,
            }
            order.insert(task.key.clone(), order.len());
            let item = if let Some(&i) = index {
                &mut items[i]
            } else {
                items.push(Item {
                    key: task.key,
                    revision: task.revision,
                    title: task.work.step,
                    work_status: Some(task.status),
                    ..Item::default()
                });
                items.last_mut().unwrap()
            };
            item.attention = Some(Attention {
                by: task.work.by,
                waiting_for: task.work.waiting_for,
                changed_sources,
            });
        }
        for ((key, revision), changed_sources) in affected {
            order.insert(key.clone(), order.len());
            let attention = Some(Attention {
                by: None,
                waiting_for: None,
                changed_sources,
            });
            if let Some(&i) = saved.get(&key) {
                items[i].attention = attention;
            } else {
                items.push(Item {
                    title: key.clone(),
                    key,
                    revision,
                    attention,
                    ..Item::default()
                });
            }
        }
        // Keep save order inside each group. A batch of first-time captures
        // must not push corrections out of the first screen or agent overview.
        items.sort_by_cached_key(|i| {
            (
                i.new_note(),
                order.get(&i.key).copied().unwrap_or(usize::MAX),
            )
        });
        Ok(())
    }

    pub fn mark_reviewed(&mut self, token: &str) -> Result<i64, Failure> {
        let mut parts = token.split('/');
        let base = revision(parts.next().ok_or_else(usage)?)?;
        let through = revision(parts.next().ok_or_else(usage)?)?;
        let as_of = parts.next().ok_or_else(usage)?;
        if parts.next().is_some() {
            return Err(usage());
        }
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(Error::from)?;
        let inserted = tx
            .execute(
                "INSERT INTO reviews (through,as_of,day)
             SELECT ?2,?3,date(?3,'localtime')
             WHERE coalesce((SELECT max(id) FROM reviews),0)=?1
               AND ?2 BETWEEN coalesce((SELECT through FROM reviews ORDER BY id DESC LIMIT 1),0)
                            AND coalesce((SELECT max(id) FROM revision_log),0)
               AND strftime('%Y-%m-%dT%H:%M:%fZ',?3)=?3 AND julianday(?3)<=julianday('now')",
                params![base, through, as_of],
            )
            .map_err(Error::from)?;
        if inserted == 0 {
            return Err(outdated());
        }
        let id = tx.last_insert_rowid();
        tx.commit().map_err(Error::from)?;
        Ok(id)
    }

    pub fn undo_review(&self, id: i64) -> Result<(), Failure> {
        let count = self
            .0
            .execute(
                "DELETE FROM reviews WHERE id=?1 AND id=(SELECT max(id) FROM reviews)",
                [id],
            )
            .map_err(Error::from)?;
        if count == 0 {
            return Err(outdated());
        }
        Ok(())
    }
}

fn newly_due(by: &str, today: &str, last: Option<&Review>) -> bool {
    by <= today && last.is_none_or(|r| by > r.day.as_str())
}

fn outdated() -> Failure {
    (
        3,
        "stale",
        "The review point changed. Reopen Catch up and try again.".into(),
    )
}

pub fn run(db: &mut Notes, args: &[String]) -> Result<Value, Failure> {
    let period = match args {
        [] => Period::New,
        [s] if s == "today" => Period::Today,
        [s] if s == "yesterday" => Period::Yesterday,
        [s, token] if s == "mark" => return Ok(json!({"id":db.mark_reviewed(token)?})),
        [s, id] if s == "undo" => {
            db.undo_review(revision(id)?)?;
            return Ok(json!({"undone":true}));
        }
        _ => return Err(usage()),
    };
    Ok(json!(db.catch_up(period)?))
}
