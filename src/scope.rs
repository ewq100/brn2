//! A turn sees only the selected snapshots. Neither client requests nor note
//! contents can add a key, expose a local path, or advance an observed revision.
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const READ_LIMIT: usize = 12;
const SEARCH_LIMIT: usize = 40;

// Keep a long report from filling a client tool response before it reaches
// the relevant page. Only the local projection has a trusted PDF page count.
pub const PREVIEW_LIMIT: usize = 16 * 1024;

fn sections(note: &Value) -> Option<(&str, Vec<&str>)> {
    let count = note["pdf"]["pages"].as_u64()?;
    let mut parts = note["text"].as_str()?.split("\n\n## Page ");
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
    if let Some((header, pages)) = sections(note)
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

#[derive(Default)]
pub struct Scope {
    notes: BTreeMap<String, Entry>,
    has_pdf: bool,
    long_pdf: bool,
    // Only the whole library has change times and reverse evidence paths.
    pub full_library: bool,
    pub comparison: Option<crate::references::Quote>,
    pub opened: BTreeMap<String, i64>,
    pub parts: BTreeMap<String, (u64, std::collections::BTreeSet<u64>)>,
}

impl Scope {
    #[cfg(target_os = "macos")]
    pub fn len(&self) -> usize {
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

    #[cfg(test)]
    pub fn add(&mut self, mut note: Value) {
        let key = note["key"].as_str().unwrap().to_owned();
        let revision = note["revision"].as_i64().unwrap();
        let mut visible = Value::Null;
        for field in ["text", "saved_local", "work_status", "pdf"] {
            if let Some(value) = note.get_mut(field) {
                visible[field] = value.take();
            }
        }
        if note.get("stale_inputs").is_some() {
            visible["stale"] = json!(true);
        }
        let bytes = visible["text"].as_str().map_or(0, str::len);
        self.register(key, revision, visible, bytes);
    }

    // The test fixtures can also provide text in memory.
    fn note(&self, db: Option<&Connection>, key: &str) -> Option<Value> {
        let entry = self.notes.get(key)?;
        let mut note = entry.data.clone();
        note["key"] = json!(key);
        note["revision"] = json!(entry.revision);
        if let Some(db) = db {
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
            if self.full_library
                && let Some(saved) = saved
            {
                note["saved_local"] = Value::String(saved);
            }
        }
        Some(note)
    }

    pub fn revision(&self, key: &str) -> Option<i64> {
        Some(self.notes.get(key)?.revision)
    }

    fn candidates(
        &self,
        db: Option<&Connection>,
        terms: &[String],
        mut visit: impl FnMut(&str, &str),
    ) -> rusqlite::Result<()> {
        if let Some(db) = db {
            return crate::search::visit(db, terms, false, |key, rev, body| {
                if self.revision(key) == Some(rev) {
                    visit(key, body);
                }
            });
        }
        for (k, n) in &self.notes {
            visit(k, n.data["text"].as_str().unwrap());
        }
        Ok(())
    }

    fn open(
        &self,
        db: Option<&Connection>,
        key: &str,
        page: Option<(&str, usize)>,
    ) -> Option<Value> {
        let mut note = read(self.note(db, key)?, page)?;
        if let Some(q) = &self.comparison
            && q.key() == Some(key)
        {
            note["comparison"] = json!(q);
        }
        let revision = note["revision"].as_i64()?;
        let mut backlinks = Vec::new();
        self.candidates(db, &[format!("[[{key}")], |source, text| {
            if source != key
                && crate::references::in_text(text)
                    .any(|(target, pin)| target == key && pin.unwrap_or(revision) == revision)
            {
                backlinks.push(source.to_owned());
            }
        })
        .ok()?;
        if !backlinks.is_empty() {
            backlinks.sort_unstable();
            note["backlinks"] = json!(backlinks);
        }
        Some(note)
    }

    fn search(&self, db: Option<&Connection>, args: &Value) -> Option<Value> {
        let Some(query) = args["query"].as_str().filter(|s| !s.trim().is_empty()) else {
            return Some(
                json!({"error":"Retry search with a nonempty query string. Use one literal word or phrase."}),
            );
        };
        let offset = match args.get("offset") {
            None => 0,
            Some(value) => usize::try_from(value.as_u64()?).ok()?,
        };
        let mut terms = vec![query.to_lowercase()];
        if let Some(also) = args.get("also") {
            for term in also.as_array()? {
                let phrase = term.as_str()?;
                if phrase.trim().is_empty() || terms.len() == 8 {
                    return Some(json!({"error":"Use up to seven nonempty phrases in also."}));
                }
                terms.push(phrase.to_lowercase());
            }
        }
        let mut ranked = Vec::new();
        self.candidates(db, &terms, |key, body| {
            if let Some(rank) = crate::search::rank(key, body, &terms) {
                ranked.push((rank, key.to_owned(), body.len()));
            }
        })
        .ok()?;
        ranked.sort_unstable();
        let total = ranked.len();
        let mut hits = Vec::new();
        for (_, key, bytes) in ranked.into_iter().skip(offset).take(SEARCH_LIMIT) {
            let n = &self.notes[&key];
            let mut hit = json!({"key":key, "revision":n.revision});
            if (bytes > PREVIEW_LIMIT || n.data.get("pdf").is_some())
                && let Some((unit, _, pages)) = portions(&self.note(db, &key)?)
            {
                let matching: Vec<_> = pages
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        let lower = s.to_lowercase();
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

    #[cfg(test)]
    pub fn call(&mut self, tool: &str, args: &Value) -> Value {
        self.call_in(None, tool, args)
    }

    pub fn call_in(&mut self, db: Option<&Connection>, tool: &str, args: &Value) -> Value {
        let denied = json!({"error":"unavailable"});
        match tool {
            "search" => self.search(db, args).unwrap_or(denied),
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
                    .map(|k| self.open(db, k.as_str()?, page))
                    .collect::<Option<Vec<_>>>()
                else {
                    return denied;
                };
                for note in &notes {
                    let key = note["key"].as_str().unwrap();
                    self.opened
                        .insert(key.to_owned(), note["revision"].as_i64().unwrap());
                    if let (Some(n), Some(total)) = (note["part"].as_u64(), note["parts"].as_u64())
                    {
                        self.parts
                            .entry(key.to_owned())
                            .or_insert_with(|| (total, Default::default()))
                            .1
                            .insert(n);
                    }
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
    scope.add(json!({"key":"order","revision":1,"text":"bus","stale_inputs":[{"key":"hidden"}]}));
    assert!(scope.stale("order"));
    assert_eq!(scope.pdf_access(), (false, false));
    scope.add(
        json!({"key":"pdf","revision":1,"text":"a".repeat(PREVIEW_LIMIT + 1),"pdf":{"pages":2}}),
    );
    assert_eq!(scope.len(), 2);
    assert_eq!(scope.pdf_access(), (true, true));
    assert!(!scope.stale("pdf"));
}

#[cfg(target_os = "macos")]
pub fn tools() -> [Value; 2] {
    [
        json!({"name":"search","description":"Find notes containing query and every phrase in also, anywhere in the same key or text. Case-insensitive literal substrings. Use also for separate clues such as a sender and a project. Names and headings first. For more, repeat with offset set to next_offset. Pages or parts match at least one clue. Open relevant notes with read.",
            "inputSchema":{"type":"object","properties":{"query":{"type":"string","minLength":1},"also":{"type":"array","maxItems":7,"items":{"type":"string","minLength":1}},"offset":{"type":"integer","minimum":0}},
                "required":["query"],"additionalProperties":false}}),
        json!({"name":"read","description":"Open selected notes by exact key. Backlinks list selected notes referring to this revision. Open relevant ones before relying on them. Long sources return just the first page or part. Use search, then read one key with a matching 1-based page (PDF) or part (text). Adjacent text parts overlap slightly. Check relevant parts before answering and flag any coverage gaps.",
            "inputSchema":{"type":"object","properties":{"keys":{
                "type":"array","items":{"type":"string"},"minItems":1,"maxItems":READ_LIMIT},
                "page":{"type":"integer","minimum":1},"part":{"type":"integer","minimum":1}},
                "required":["keys"],"additionalProperties":false}}),
    ]
}
