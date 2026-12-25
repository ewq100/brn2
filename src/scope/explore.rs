//! Optional evidence read. Walk only the revisions already frozen for this
//! turn. A relationship explains why we opened a record, never what to believe.
use super::{Connection, Order, Scope, Value, Versions, json, portions, read, search};
use crate::{mail, references, text};
use std::collections::{BTreeSet, VecDeque};

const NOTES: usize = 4;
const EDGES: usize = 16;
const BYTES: usize = 8192;
const QUERY: usize = 160;

pub fn explore_tool() -> Value {
    json!({"name":"explore","description":"Search for a literal subject or identifier and open up to four linked passages in one call. Use for questions needing an assignment, decision or update. Cite the shown key@revision for each step. Links and replies alone prove no change. Check gaps, excerpts and truncated results with search or read.",
        "inputSchema":{"type":"object","properties":{"query":{"type":"string","minLength":1,"maxLength":QUERY}},
        "required":["query"],"additionalProperties":false}})
}

struct Step {
    key: String,
    via: &'static str,
    from: Option<String>,
    depth: u8,
}

impl Scope {
    pub(super) fn explore(&mut self, db: &Connection, args: &Value) -> Option<Value> {
        let query = args["query"].as_str()?;
        if args.as_object()?.len() != 1 || query.trim().is_empty() || query.chars().count() > QUERY
        {
            return None;
        }
        let query = text::fold(query.trim());
        let hits = search::ranked(
            db,
            std::slice::from_ref(&query),
            Versions::Snapshot,
            Order::Relevance,
            None,
            |k, v| self.revision(k) == Some(v),
        )
        .ok()?;
        let mut truncated = hits.len() > NOTES;
        let mut pending: VecDeque<_> = hits
            .into_iter()
            .take(NOTES)
            .map(|h| Step {
                key: h.key,
                via: "match",
                from: None,
                depth: 0,
            })
            .collect();
        // One revision per key in a frozen selection. Finish the first
        // connection before spending the budget on lower-ranked siblings.
        let mut seen = BTreeSet::new();
        let mut notes = Vec::new();
        let mut size = br#"{"notes":[],"truncated":true}"#.len();
        while let Some(step) = pending.pop_front() {
            if !seen.insert(step.key.clone()) {
                continue;
            }
            if seen.len() > NOTES {
                truncated = true;
                break;
            }
            let note = self.note(db, &step.key)?;
            let body = note["text"].as_str()?;
            let neighbors = self.neighbors(db, &step.key, body)?;
            let mut passage = select(self, note, &query, &step)?;
            if passage["text"]
                .as_str()?
                .split("[…]")
                .all(|s| s.trim().is_empty())
            {
                truncated = true;
                continue;
            }
            passage["via"] = json!(step.via);
            if let Some(from) = &step.from {
                passage["from"] = json!(from);
            }
            size += passage.to_string().len() + 1;
            if size > BYTES {
                truncated = true;
                break;
            }
            truncated |= passage["partial"] == true || neighbors.len() > EDGES;
            notes.push(passage);
            for (key, via) in neighbors.into_iter().take(EDGES).rev() {
                if seen.contains(&key) {
                    continue;
                }
                if step.depth == 2 {
                    truncated |= !pending.iter().any(|next| next.key == key);
                    continue;
                }
                pending.push_front(Step {
                    key,
                    via,
                    from: Some(step.key.clone()),
                    depth: step.depth + 1,
                });
            }
        }
        // Never credit candidate keys, link previews, failed calls or records
        // omitted from the wire response.
        for note in &notes {
            self.record_read(note);
        }
        let mut result = json!({"notes":notes});
        if truncated {
            result["truncated"] = json!(true);
        }
        Some(result)
    }

    fn neighbors(
        &self,
        db: &Connection,
        key: &str,
        text: &str,
    ) -> Option<Vec<(String, &'static str)>> {
        let revision = self.revision(key)?;
        let mut edges = Vec::new();
        let mut add = |k: &str, via| {
            if key != k && !edges.iter().any(|(known, _)| known == k) {
                edges.push((k.to_owned(), via));
            }
            edges.len() > EDGES
        };
        // Follow recorded sources even if a summary omits its Markdown links.
        // The current selection can supply a replacement, never an old body
        // merely because an old revision was mentioned.
        let mut stmt = db
            .prepare_cached(
                "SELECT input_key,input_revision FROM revision_inputs
             WHERE key=?1 AND revision=?2 ORDER BY input_key",
            )
            .ok()?;
        let mut rows = stmt.query((key, revision)).ok()?;
        while let Some(row) = rows.next().ok()? {
            let k = row.get_ref(0).ok()?.as_str().ok()?;
            let used: i64 = row.get(1).ok()?;
            if let Some(v) = self.revision(k)
                && v >= used
                && add(k, if v > used { "newer_source" } else { "source" })
            {
                return Some(edges);
            }
        }
        let mut messages = mail::related(db, key, revision).ok()?;
        messages.sort_by_key(|m| !m.reply);
        for m in messages {
            if self.revision(&m.key) == Some(m.revision)
                && add(&m.key, if m.reply { "reply" } else { "in_reply_to" })
            {
                return Some(edges);
            }
        }
        for (k, pin) in references::in_text(text) {
            if let Some(v) = self.revision(k)
                && pin.is_none_or(|p| p <= v)
                && add(
                    k,
                    if pin.is_some_and(|p| p < v) {
                        "newer_link"
                    } else {
                        "link"
                    },
                )
            {
                return Some(edges);
            }
        }
        for k in self.backlinks(db, key, revision, EDGES + 1)? {
            if add(&k, "backlink") {
                return Some(edges);
            }
        }
        if self.through.is_some() {
            let mut stmt = db.prepare_cached(
                "SELECT key,revision FROM revision_inputs WHERE input_key=?1 AND input_revision<=?2
                 ORDER BY key,revision").ok()?;
            let mut rows = stmt.query((key, revision)).ok()?;
            while let Some(row) = rows.next().ok()? {
                let k = row.get_ref(0).ok()?.as_str().ok()?;
                if self.revision(k) == Some(row.get(1).ok()?) && add(k, "used_by") {
                    break;
                }
            }
        }
        Some(edges)
    }
}

// Mask unavailable links before page/part selection. Keep the byte offsets
// used by ordinary reads, even when a link straddles a text part boundary.
fn mask_links(scope: &Scope, body: &str) -> Option<String> {
    let mut masked = String::new();
    let mut end = 0;
    for chunk in body.split_inclusive("]]") {
        end += chunk.len();
        if let Some((key, pin)) = references::in_text(chunk).next()
            && scope
                .revision(key)
                .is_none_or(|v| pin.is_some_and(|p| p > v))
        {
            let start = end - chunk.len() + chunk.rfind("[[")?;
            masked.push_str(&body[masked.len()..start]);
            // Even [[x]] is five bytes.
            masked.push_str("[…]");
            masked.extend(std::iter::repeat_n(' ', end - masked.len()));
        }
    }
    if masked.is_empty() {
        return None;
    }
    masked.push_str(&body[masked.len()..]);
    Some(masked)
}

// Use the same page boundaries and overlapping text parts as ordinary reads.
// A backlink's useful line often contains only the other record's identifier.
fn select(scope: &Scope, mut note: Value, query: &str, step: &Step) -> Option<Value> {
    let backlink = step
        .from
        .as_ref()
        .filter(|_| step.via == "backlink")
        .map(|k| text::fold(&format!("[[{k}")));
    let clue = backlink.as_deref().unwrap_or(query);
    let body = note["text"].as_str()?;
    let incomplete = body.contains("Email extraction incomplete.")
        || body.contains("[No text extracted.")
        || note["pdf"]["pages"] == 0;
    let masked = mask_links(scope, body);
    let hidden = masked.is_some();
    if let Some(text) = masked {
        note["text"] = Value::String(text);
    }
    let page = portions(&note).map(|(unit, _, pieces)| {
        let at = pieces
            .iter()
            .position(|s| text::first(s, clue).is_some())
            .or_else(|| {
                pieces
                    .iter()
                    .position(|s| references::in_text(s).any(|(k, _)| scope.revision(k).is_some()))
            })
            .unwrap_or(0);
        (unit, at + 1)
    });
    let mut note = read(note, page)?;
    let raw = note["text"].as_str()?;
    let clipped = raw.chars().nth(600).is_some();
    if clipped {
        let focus = text::first(raw, clue).or_else(|| text::first(raw, "[["));
        note["text"] = Value::String(text::excerpt_at(
            raw,
            focus.map_or(0, |hit| hit.start),
            160,
            440,
        ));
    }
    if clipped || hidden {
        note["partial"] = json!(true);
        note["excerpt"] = json!(true);
    }
    if incomplete || hidden {
        note["incomplete"] = json!(true);
    }
    Some(note)
}
