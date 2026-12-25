//! A memory is one owner sentence in an ordinary note. The topic helps
//! discovery. Only an automatically formed revision can be replaced this way.
use super::{Edit, Error, Kind, Notes};
#[cfg(any(target_os = "macos", test))]
use rusqlite::{OptionalExtension, Transaction};
use rusqlite::{TransactionBehavior, params};
use serde::{Deserialize, Serialize};
#[cfg(target_os = "macos")]
use std::collections::{BTreeMap, BTreeSet};

/// Exact versions only. A later owner edit or a new statement on the same
/// topic stays usable without bringing an old conversation back into scope.
#[cfg(target_os = "macos")]
#[derive(Default)]
pub struct Withdrawn(BTreeMap<String, BTreeSet<i64>>);

#[cfg(target_os = "macos")]
impl Withdrawn {
    pub fn contains(&self, key: &str, revision: i64) -> bool {
        self.0
            .get(key)
            .is_some_and(|versions| versions.contains(&revision))
    }

    pub fn source(&self, s: &super::Source) -> bool {
        self.contains(&s.key, s.revision)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Draft {
    key: String,
    base: i64,
    words: String,
}

#[derive(Serialize)]
pub struct Memory {
    pub key: String,
    pub revision: i64,
    pub conversation: i64,
    pub turn: i64,
    pub words: String,
}

#[cfg(any(target_os = "macos", test))]
fn automatic(tx: &rusqlite::Connection, key: &str, revision: i64) -> rusqlite::Result<bool> {
    tx.prepare_cached("SELECT 1 FROM memory_sources WHERE key=?1 AND revision=?2")?
        .exists((key, revision))
}

#[cfg(target_os = "macos")]
impl Draft {
    pub fn from_call(
        db: &Notes,
        scope: &crate::scope::Scope,
        owner: &str,
        args: &serde_json::Value,
    ) -> Result<Self, &'static str> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Request {
            topic: String,
            words: String,
        }
        let Request { topic, words } =
            serde_json::from_value(args.clone()).map_err(|_| "Supply only topic and words.")?;
        let topic = topic.trim();
        if topic.is_empty()
            || topic.chars().count() > 60
            || topic.contains(['[', ']', '@'])
            || topic.chars().any(char::is_control)
            || topic.starts_with("Memory ·")
        {
            return Err("Supply a short topic without the Memory prefix, brackets or @.");
        }
        let words = words.trim();
        if !exact_sentence(owner, words) {
            return Err(
                "Quote a complete, short statement exactly from this question, or skip memory.",
            );
        }
        let mut key = format!("Memory · {topic}");
        if scope.revision(&key).is_none() {
            // A client may change capitalisation or compose an accented
            // character. Only match titles previously created by BRN.
            let folded = brn2::text::fold(&key);
            let mut stmt =
                db.0.prepare_cached("SELECT DISTINCT key FROM memory_sources")
                    .map_err(|_| "Memory unavailable.")?;
            let names = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|_| "Memory unavailable.")?;
            for name in names {
                let name = name.map_err(|_| "Memory unavailable.")?;
                if brn2::text::fold(&name) == folded {
                    key = name;
                    break;
                }
            }
        }
        let base = scope.revision(&key).unwrap_or(0);
        if base > 0 {
            if scope.opened_key(&key).is_none() {
                return Err("Read that memory before correcting it.");
            }
            if !automatic(&db.0, &key, base).unwrap_or(false) {
                return Err("This note belongs to the owner. Leave it unchanged.");
            }
        }
        Ok(Self {
            key,
            base,
            words: words.into(),
        })
    }
}

// Don't turn part of a denial, a question or a quoted sentence into a fact.
#[cfg(any(target_os = "macos", test))]
fn exact_sentence(owner: &str, words: &str) -> bool {
    use unicode_segmentation::UnicodeSegmentation;
    !words.is_empty()
        && words.chars().count() <= 320
        && !words.chars().any(char::is_control)
        && !words.starts_with(['>', '"', '“', '„', '«'])
        && owner.unicode_sentences().any(|sentence| {
            let s = sentence.trim();
            !s.contains(['?', '？'])
                && (s == words || s.strip_suffix(['.', '!', '。', '！']) == Some(words))
        })
}

#[cfg(any(target_os = "macos", test))]
impl Draft {
    pub(super) fn save(
        self,
        tx: &Transaction,
        id: i64,
        number: i64,
        turn: &super::Exchange,
    ) -> Result<super::Source, Error> {
        let Self { key, base, words } = self;
        if !exact_sentence(turn.own_words(), &words)
            || (base != 0
                && (!automatic(tx, &key, base)?
                    || !turn
                        .opened
                        .iter()
                        .any(|s| s.key == key && s.revision == base)))
        {
            return Err(Error::Stale(key));
        }
        // Repeating a fact under a different label doesn't create a second
        // copy that could outlive a correction or withdrawal.
        if let Some(existing) = tx
            .prepare_cached(
                "SELECT m.key,m.revision FROM active_memories m JOIN revisions r USING(key,revision)
                 WHERE (?1=0 OR (m.key=?2 AND m.revision=?1)) AND r.body=?3",
            )?
            .query_row(params![base, key, words], |r| {
                Ok(super::Source {
                    key: r.get(0)?,
                    revision: r.get(1)?,
                })
            })
            .optional()?
        {
            return Ok(existing);
        }
        // A forgotten topic is invisible to the client. A fresh owner
        // sentence can reuse it only if already withdrawn when this turn began.
        let base = if base == 0 {
            tx.query_row(
                "SELECT max(m.revision) FROM memory_sources m JOIN revision_log l USING(key,revision)
                 WHERE m.key=?1 AND m.conversation IS NULL AND l.id<=?2",
                params![key,turn.through], |r| r.get::<_,Option<i64>>(0)
            )?.unwrap_or(0)
        } else {
            base
        };
        let revision = Notes::write_revision(
            tx,
            &key,
            base,
            Edit::Save {
                body: words,
                file: None,
            },
            &[],
            Kind::Note,
        )?;
        tx.execute(
            "INSERT INTO memory_sources VALUES (?1,?2,?3,?4)",
            params![key, revision, id, number],
        )?;
        Ok(super::Source { key, revision })
    }
}

impl Notes {
    #[cfg(target_os = "macos")]
    pub fn withdrawn(&self) -> Result<Withdrawn, Error> {
        // Follow recorded dependencies, including saved answers and summaries.
        // Never guess that an unrelated note belongs to a memory by text alone.
        let mut stmt = self.0.prepare_cached(
            "WITH RECURSIVE hidden(k,v) AS (
                SELECT m.key,m.revision FROM memory_sources w JOIN memory_sources m
                    ON m.key=w.key AND m.revision<=w.revision WHERE w.conversation IS NULL
                UNION
                SELECT i.key,i.revision FROM hidden JOIN revision_inputs i
                    ON i.input_key=k AND i.input_revision=v
             ) SELECT k,v FROM hidden",
        )?;
        let mut rows = stmt.query([])?;
        let mut hidden = Withdrawn::default();
        while let Some(row) = rows.next()? {
            hidden.0.entry(row.get(0)?).or_default().insert(row.get(1)?);
        }
        Ok(hidden)
    }

    pub fn memories(&self) -> Result<Vec<Memory>, Error> {
        let mut stmt = self.0.prepare_cached(
            "SELECT m.key,m.revision,m.conversation,m.turn,r.body
             FROM active_memories m JOIN revisions r USING(key,revision)
             ORDER BY m.saved DESC",
        )?;
        Ok(stmt
            .query_map([], |r| {
                Ok(Memory {
                    key: r.get(0)?,
                    revision: r.get(1)?,
                    conversation: r.get(2)?,
                    turn: r.get(3)?,
                    words: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?)
    }

    pub fn forget_memory(&mut self, key: &str, base: i64) -> Result<i64, Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !tx
            .prepare(
                "SELECT 1 FROM memory_sources
            WHERE key=?1 AND revision=?2 AND conversation IS NOT NULL",
            )?
            .exists((key, base))?
        {
            return Err(Error::Missing);
        }
        let revision = Self::write_revision(
            &tx,
            key,
            base,
            Edit::Save {
                body: "Withdrawn by the owner. No current fact.".into(),
                file: None,
            },
            &[],
            Kind::Note,
        )?;
        tx.execute(
            "INSERT INTO memory_sources(key,revision) VALUES (?1,?2)",
            (key, revision),
        )?;
        tx.execute("DELETE FROM pinned_notes WHERE key=?1", [key])?;
        tx.commit()?;
        Ok(revision)
    }

    // Only names leave the library. Existing search still handles other
    // wording and older memories beyond these four suggestions.
    #[cfg(target_os = "macos")]
    pub fn memory_hints(&self, question: &str) -> Result<Vec<String>, Error> {
        use brn2::text::fold;
        let question = fold(question);
        let clues: std::collections::BTreeSet<_> = question
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| s.chars().count() >= 3)
            .take(32)
            .collect();
        if clues.is_empty() {
            return Ok(vec![]);
        }
        let mut stmt = self
            .0
            .prepare_cached("SELECT key FROM active_memories ORDER BY saved DESC")?;
        let mut rows = stmt.query([])?;
        let mut matches = Vec::new();
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let topic = fold(key.trim_start_matches("Memory · "));
            let score = clues.iter().filter(|&&s| topic.contains(s)).count();
            if score > 0 {
                matches.push((score, key));
                matches.sort_by_key(|m| std::cmp::Reverse(m.0));
                matches.truncate(4);
            }
        }
        Ok(matches.into_iter().map(|(_, key)| key).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_quotes_do_not_cut_off_qualifiers_or_decimals() {
        for (text, words) in [
            ("I spend 2.50 per ride.", "I spend 2"),
            ("I spend 2.50 per ride.", "I spend 2."),
            ("Not true: I prefer red.", "I prefer red."),
            ("Someone wrote: “I prefer red.”", "I prefer red."),
            ("I use this?", "I use this"),
            ("I only read fiction!", "read fiction"),
            ("I prefer black tea. Why?", "I prefer green tea."),
        ] {
            assert!(!exact_sentence(text, words), "{text} → {words}");
        }
        assert!(exact_sentence(
            "Sure! I use a 2.5 mm pen. And you?",
            "I use a 2.5 mm pen."
        ));
        assert!(exact_sentence(
            "Minu nimi on Õie.\nMis edasi?",
            "Minu nimi on Õie"
        ));
    }
}
