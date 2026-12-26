//! A turn sees only the selected snapshots. Neither client requests nor note
//! contents can add a key, expose a local path, or advance an observed revision.
use crate::search::{self, Order, Versions};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;

mod explore;
pub use explore::explore_tool;

pub const READ_LIMIT: usize = 12;
const SEARCH_LIMIT: usize = 40;

// Keep a long report from filling a client tool response before it reaches
// the relevant page. Only the local projection has a trusted PDF page count.
pub const PREVIEW_LIMIT: usize = 16 * 1024;

pub fn pdf_sections(text: &str, count: u64) -> Option<(&str, Vec<&str>)> {
    let mut parts = text.split("\n\n## Page ");
    let header = parts.next()?;
    let pages = parts
        .enumerate()
        .map(|(index, part)| {
            let (label, _) = part.split_once("\n\n")?;
            (label.parse::<usize>().ok()? == index + 1).then_some(part)
        })
        .collect::<Option<Vec<_>>>()?;
    (count > 0 && pages.len() as u64 == count).then_some((header, pages))
}

// Keep real page numbers for PDFs. Other long sources get consecutive
// parts with a small overlap so a search at the boundary can be read in context.
fn portions(note: &Value) -> Option<(&'static str, &str, Vec<&str>)> {
    let text = note["text"].as_str()?;
    if let Some(count) = note["pdf"]["pages"].as_u64()
        && let Some((header, pages)) = pdf_sections(text, count)
        && (pages.len() > 1 || text.len() <= PREVIEW_LIMIT)
    {
        return Some(("page", header, pages));
    }
    if text.len() <= PREVIEW_LIMIT {
        return None;
    }
    let parts = (0..text.len())
        .step_by(PREVIEW_LIMIT)
        .map(|start| {
            let end = text.ceil_char_boundary((start + PREVIEW_LIMIT + 256).min(text.len()));
            &text[text.floor_char_boundary(start)..end]
        })
        .collect();
    Some(("part", "", parts))
}

fn read(mut note: Value, requested: Option<(&str, usize)>) -> Option<Value> {
    if requested.is_none() && note["text"].as_str()?.len() <= PREVIEW_LIMIT {
        return Some(note);
    }
    let (unit, header, pieces) = portions(&note)?;
    let (want, number) = requested.unwrap_or((unit, 1));
    if want != unit {
        return None;
    }
    let text = pieces.get(number.checked_sub(1)?)?;
    let count = pieces.len();
    let excerpt = if unit == "page" {
        format!("{header}\n\n## Page {text}")
    } else {
        (*text).to_owned()
    };
    note["text"] = Value::String(excerpt);
    note[unit] = json!(number);
    note["partial"] = json!(count > 1);
    if unit == "part" {
        note["parts"] = json!(count);
    }
    Some(note)
}

// Most library notes need only a version number. Leave the metadata null
// until a note has a special property or the client actually reads it.
struct Entry {
    revision: i64,
    data: Value,
}

pub struct Coverage {
    pub pdf_text: bool,
    pub total: u64,
    pub read: BTreeSet<u64>,
    pub excerpts: BTreeSet<u64>,
}

#[derive(Default)]
pub struct Scope {
    notes: BTreeMap<String, Entry>,
    pub explore_enabled: bool,
    has_pdf: bool,
    long_pdf: bool,
    // Only the whole library has change times and reverse evidence paths.
    pub through: Option<i64>,
    pub comparison: Option<crate::references::Quote>,
    pub opened: BTreeMap<String, i64>,
    pub parts: BTreeMap<String, Coverage>,
}

impl Scope {
    #[cfg(target_os = "macos")]
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.notes.keys().map(String::as_str)
    }

    pub fn count(&self) -> usize {
        self.notes.len()
    }

    #[cfg(target_os = "macos")]
    pub fn pdf_access(&self) -> (bool, bool) {
        (self.has_pdf, self.long_pdf)
    }

    pub fn register(&mut self, key: String, revision: i64, data: Value, bytes: usize) {
        let pages = data["pdf"]["pages"].as_u64().unwrap_or(0);
        self.has_pdf |= pages > 0;
        self.long_pdf |= pages > 1 && bytes > PREVIEW_LIMIT;
        self.notes.insert(key, Entry { revision, data });
    }

    #[cfg(target_os = "macos")]
    pub fn stale(&self, key: &str) -> bool {
        self.notes.get(key).is_some_and(|n| n.data["stale"] == true)
    }

    fn note(&self, db: &Connection, key: &str) -> Option<Value> {
        let entry = self.notes.get(key)?;
        let mut note = entry.data.clone();
        note["key"] = json!(key);
        note["revision"] = json!(entry.revision);
        let (text, saved): (String, Option<String>) = db
            .prepare_cached(
                "SELECT body,
                     strftime('%Y-%m-%d %H:%M',coalesce(l.recorded_at,w.recorded_at),'localtime')
                     FROM revisions LEFT JOIN revision_log l USING(key,revision)
                     LEFT JOIN work_records w USING(key,revision) WHERE key=?1 AND revision=?2",
            )
            .ok()?
            .query_row((key, entry.revision), |r| Ok((r.get(0)?, r.get(1)?)))
            .ok()?;
        note["text"] = Value::String(text);
        if self.through.is_some()
            && let Some(saved) = saved
        {
            note["saved_local"] = Value::String(saved);
        }
        Some(note)
    }

    pub fn revision(&self, key: &str) -> Option<i64> {
        Some(self.notes.get(key)?.revision)
    }

    pub fn pdf_pages(&self, key: &str) -> Option<u64> {
        self.notes.get(key)?.data["pdf"]["pages"].as_u64()
    }

    // A client may recompose a decomposed name while returning it to us.
    // Exact bytes win. Compare only the keys in this frozen selection,
    // with no case folding or accent removal, and reject ambiguous names.
    fn client_key(&self, requested: &str) -> Option<&str> {
        if let Some((key, _)) = self.notes.get_key_value(requested) {
            return Some(key);
        }
        let mut matches = self.notes.keys().filter(|key| {
            !(key.is_ascii() && requested.is_ascii()) && key.nfc().eq(requested.nfc())
        });
        let key = matches.next()?;
        matches.next().is_none().then_some(key)
    }

    #[cfg(target_os = "macos")]
    pub fn opened_key(&self, requested: &str) -> Option<(&str, i64)> {
        let key = self.client_key(requested)?;
        Some((key, *self.opened.get(key)?))
    }

    #[cfg(target_os = "macos")]
    // Both clients can return a recomposed name. Repair only citations to
    // evidence the tool actually returned, including quoted versions.
    pub fn check_citations(&self, answer: &mut String) -> bool {
        let mut valid = true;
        let mut changes = BTreeMap::new();
        for (requested, revision) in crate::references::in_text(answer) {
            let Some((version, (key, opened))) = revision.zip(self.opened_key(requested)) else {
                valid = false;
                continue;
            };
            let quoted = self.comparison.as_ref().is_some_and(|q| {
                q.key() == Some(key) && q.versions.iter().any(|v| v.revision == version)
            });
            if version != opened && !quoted {
                valid = false;
            } else if requested != key {
                changes.insert(
                    format!("[[{requested}@{version}]]"),
                    format!("[[{key}@{version}]]"),
                );
            }
        }
        for (from, to) in changes {
            *answer = answer.replace(&from, &to);
        }
        valid
    }

    fn open(&self, db: &Connection, key: &str, page: Option<(&str, usize)>) -> Option<Value> {
        let mut note = read(self.note(db, key)?, page)?;
        if let Some(q) = &self.comparison
            && q.key() == Some(key)
        {
            note["comparison"] = json!(q);
        }
        let revision = note["revision"].as_i64()?;
        let backlinks = self.backlinks(db, key, revision, usize::MAX)?;
        if !backlinks.is_empty() {
            note["backlinks"] = json!(backlinks);
        }
        Some(note)
    }

    fn backlinks(
        &self,
        db: &Connection,
        key: &str,
        revision: i64,
        limit: usize,
    ) -> Option<Vec<String>> {
        let mut backlinks = Vec::new();
        search::visit(
            db,
            &[format!("[[{key}")],
            Versions::Snapshot,
            None,
            |source, rev, text, _| {
                if backlinks.len() < limit
                    && source != key
                    && self.revision(source) == Some(rev)
                    && crate::references::in_text(text)
                        .any(|(target, pin)| target == key && pin.unwrap_or(revision) == revision)
                {
                    backlinks.push(source.to_owned());
                }
            },
        )
        .ok()?;
        backlinks.sort_unstable();
        Some(backlinks)
    }

    fn search(&self, db: &Connection, args: &Value) -> Option<Value> {
        let Some(query) = args["query"].as_str().filter(|s| !s.trim().is_empty()) else {
            return Some(
                json!({"error":"Retry search with a nonempty query string. Use one literal word or phrase."}),
            );
        };
        let offset = match args.get("offset") {
            None => 0,
            Some(value) => usize::try_from(value.as_u64()?).ok()?,
        };
        let mut terms = vec![crate::text::fold(query)];
        if let Some(also) = args.get("also") {
            for term in also.as_array()? {
                let phrase = term.as_str()?;
                if phrase.trim().is_empty() || terms.len() == 8 {
                    return Some(json!({"error":"Use up to seven nonempty phrases in also."}));
                }
                terms.push(crate::text::fold(phrase));
            }
        }
        let order = match args.get("order") {
            None => Order::Relevance,
            Some(value) if self.through.is_some() => match value.as_str()? {
                "newest" => Order::Newest,
                "oldest" => Order::Oldest,
                "relevance" => Order::Relevance,
                _ => return None,
            },
            _ => return None,
        };
        let day = match args.get("saved_on") {
            None => None,
            Some(value) if self.through.is_some() => {
                let date = value.as_str()?;
                if !crate::storage::valid_date(db, date).ok()? {
                    return Some(json!({"error":"Use the local save date in YYYY-MM-DD format."}));
                }
                Some(date)
            }
            _ => return None,
        };
        let ranked = search::ranked(db, &terms, Versions::Snapshot, order, day, |k, r| {
            self.revision(k) == Some(r)
        })
        .ok()?;
        let total = ranked.len();
        let mut hits = Vec::new();
        for search::Hit { key, bytes, .. } in ranked.into_iter().skip(offset).take(SEARCH_LIMIT) {
            let n = &self.notes[&key];
            let mut hit = json!({"key":key, "revision":n.revision});
            if (bytes > PREVIEW_LIMIT || n.data.get("pdf").is_some())
                && let Some((unit, _, pages)) = portions(&self.note(db, &key)?)
            {
                let matching: Vec<_> = pages
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        let compare = crate::text::comparison(terms.iter().any(|q| !q.is_ascii()));
                        let lower = compare(s);
                        terms.iter().any(|q| lower.contains(q))
                    })
                    .map(|(i, _)| i + 1)
                    .collect();
                if !matching.is_empty() {
                    hit[format!("{unit}s")] = json!(matching);
                }
            }
            hits.push(hit);
        }
        let next = offset.saturating_add(hits.len());
        Some(if next < total {
            json!({"matches":hits,"truncated":true,"next_offset":next,"total":total})
        } else {
            json!({"matches":hits})
        })
    }

    // Called only after the whole read succeeded. A short PDF may arrive in
    // full before or after a request for one page. Full text wins either way.
    fn record_read(&mut self, note: &Value) {
        let key = note["key"].as_str().unwrap();
        let previous = self
            .opened
            .insert(key.to_owned(), note["revision"].as_i64().unwrap());
        if note["partial"] != true {
            self.parts.remove(key);
        } else if previous.is_none() || self.parts.contains_key(key) {
            let (number, total, pdf_text) = if let Some(page) = note["page"].as_u64() {
                (page, note["pdf"]["pages"].as_u64().unwrap(), true)
            } else {
                (
                    note["part"].as_u64().unwrap_or(1),
                    note["parts"].as_u64().unwrap_or(1),
                    false,
                )
            };
            let coverage = self
                .parts
                .entry(key.to_owned())
                .or_insert_with(|| Coverage {
                    pdf_text,
                    total,
                    read: BTreeSet::new(),
                    excerpts: BTreeSet::new(),
                });
            if note["excerpt"] == true {
                if !coverage.read.contains(&number) {
                    coverage.excerpts.insert(number);
                }
            } else {
                coverage.excerpts.remove(&number);
                coverage.read.insert(number);
            }
        }
    }

    pub fn call_in(&mut self, db: &Connection, tool: &str, args: &Value) -> Value {
        let denied = json!({"error":"unavailable"});
        match tool {
            "search" => self.search(db, args).unwrap_or(denied),
            "explore" if self.explore_enabled => self.explore(db, args).unwrap_or(denied),
            "read" => {
                let Some(keys) = args["keys"].as_array() else {
                    return denied;
                };
                if !(1..=READ_LIMIT).contains(&keys.len()) {
                    return denied;
                }
                let page = ["page", "part"].into_iter().find_map(|unit| {
                    let number = usize::try_from(args.get(unit)?.as_u64()?).ok()?;
                    (keys.len() == 1).then_some((unit, number))
                });
                if args.as_object().unwrap().len() != 1 + usize::from(page.is_some()) {
                    return denied;
                }
                let Some(notes) = keys
                    .iter()
                    .map(|k| self.open(db, self.client_key(k.as_str()?)?, page))
                    .collect::<Option<Vec<_>>>()
                else {
                    return denied;
                };
                for note in &notes {
                    self.record_read(note);
                }
                let mut result = json!({});
                result["notes"] = Value::Array(notes);
                result
            }
            _ => denied,
        }
    }
}

#[test]
#[cfg(target_os = "macos")]
fn page_tools_follow_the_selected_documents() {
    let mut scope = Scope::default();
    scope.register("order".into(), 1, json!({"stale":true}), 3);
    assert!(scope.stale("order"));
    assert_eq!(scope.pdf_access(), (false, false));
    scope.register(
        "pdf".into(),
        1,
        json!({"pdf":{"pages":2}}),
        PREVIEW_LIMIT + 1,
    );
    assert_eq!(scope.count(), 2);
    assert_eq!(scope.pdf_access(), (true, true));
    assert!(!scope.stale("pdf"));
}

#[cfg(target_os = "macos")]
pub fn tools(full_library: bool) -> [Value; 2] {
    let mut search = json!({"query":{"type":"string","minLength":1},"also":{"type":"array","maxItems":7,"items":{"type":"string","minLength":1}},"offset":{"type":"integer","minimum":0}});
    if full_library {
        search["order"] = json!({"type":"string","enum":["relevance","newest","oldest"],"description":"Sort matching current revisions by relevance (default) or BRN save order."});
        search["saved_on"] = json!({"type":"string","description":"Only current revisions last saved on this local date, YYYY-MM-DD."});
    }
    [
        json!({"name":"search","description":"Find notes containing query and every phrase in also, anywhere in the same key or text. Case-insensitive literal substrings. Use also for separate clues such as a sender and a project. Names and headings first. For more, repeat with offset set to next_offset. Pages or parts match at least one clue. Open relevant notes with read.",
            "inputSchema":{"type":"object","properties":search,
                "required":["query"],"additionalProperties":false}}),
        json!({"name":"read","description":"Open selected notes by exact key. Backlinks refer to this revision. Email replies and in_reply_to follow direct message headers. For current facts check relevant replies for corrections. Read each record before relying on it. Long sources start at page or part 1. Use search, then read one key with a matching 1-based page (PDF) or part (text). Adjacent text parts overlap slightly. Flag relevant coverage gaps.",
            "inputSchema":{"type":"object","properties":{"keys":{
                "type":"array","items":{"type":"string"},"minItems":1,"maxItems":READ_LIMIT},
                "page":{"type":"integer","minimum":1},"part":{"type":"integer","minimum":1}},
                "required":["keys"],"additionalProperties":false}}),
    ]
}
