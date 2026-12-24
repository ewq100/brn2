//! A turn sees only the selected snapshots. Neither client requests nor note
//! contents can add a key, expose a local path, or advance an observed revision.
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const READ_LIMIT: usize = 12;

// Keep a long report from filling a client tool response before it reaches
// the relevant page. Only the local projection has a trusted PDF page count.
pub const PDF_PREVIEW_LIMIT: usize = 16 * 1024;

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

fn read(note: &Value, requested: Option<usize>) -> Option<Value> {
    let long_pdf = note["pdf"]["pages"].as_u64().is_some_and(|p| p > 1)
        && note["text"].as_str()?.len() > PDF_PREVIEW_LIMIT;
    if requested.is_none() && !long_pdf {
        return Some(note.clone());
    }
    let Some((header, pages)) = sections(note) else {
        // A document can itself contain a heading like "## Page 2".
        // Never attribute ambiguous text to a guessed page number.
        return requested.is_none().then(|| note.clone());
    };
    let number = requested.unwrap_or(1);
    let text = pages.get(number.checked_sub(1)?)?;
    let mut visible = note.clone();
    visible["text"] = json!(format!("{header}\n\n## Page {text}"));
    visible["page"] = json!(number);
    visible["partial"] = json!(pages.len() > 1);
    Some(visible)
}

#[derive(Default)]
pub struct Scope {
    notes: BTreeMap<String, Value>,
    pub opened: BTreeMap<String, i64>,
}

impl Scope {
    #[cfg(target_os = "macos")]
    pub fn len(&self) -> usize {
        self.notes.len()
    }

    #[cfg(target_os = "macos")]
    pub fn pdf_access(&self) -> (bool, bool) {
        let mut any = false;
        for n in self.notes.values() {
            let pages = n["pdf"]["pages"].as_u64().unwrap_or(0);
            any |= pages > 0;
            if pages > 1
                && n["text"]
                    .as_str()
                    .is_some_and(|s| s.len() > PDF_PREVIEW_LIMIT)
            {
                return (true, true);
            }
        }
        (any, false)
    }

    pub fn add(&mut self, mut note: Value) {
        let key = note["key"].as_str().unwrap().to_owned();
        let mut visible = json!({"key":key, "revision":note["revision"]});
        visible["text"] = note["text"].take();
        if let Some(saved) = note.get("saved_local") {
            visible["saved_local"] = saved.clone();
        }
        if let Some(status) = note.get("work_status") {
            visible["work_status"] = status.clone();
        }
        if note.get("stale_inputs").is_some() {
            visible["stale"] = json!(true);
        }
        if let Some(pdf) = note.get("pdf") {
            visible["pdf"] = pdf.clone();
        }
        self.notes.insert(key, visible);
    }

    fn open(&self, key: &str, page: Option<usize>) -> Option<Value> {
        let mut note = read(self.notes.get(key)?, page)?;
        let revision = note["revision"].as_i64()?;
        // Derive hints only from this turn's selected text. A backlink
        // neither opens a source nor follows a citation to another revision.
        let mut backlinks = Vec::new();
        for (source, other) in &self.notes {
            if source != key
                && crate::references::in_text(other["text"].as_str()?)
                    .any(|(target, pin)| target == key && pin.unwrap_or(revision) == revision)
            {
                backlinks.push(source);
            }
        }
        if !backlinks.is_empty() {
            note["backlinks"] = json!(backlinks);
        }
        Some(note)
    }

    pub fn call(&mut self, tool: &str, args: &Value) -> Value {
        let denied = json!({"error":"unavailable"});
        match tool {
            "search" => {
                let Some(query) = args["query"].as_str().filter(|s| !s.trim().is_empty()) else {
                    return json!({"error":"Retry search with a nonempty query string. Use one literal word or phrase."});
                };
                let query = query.to_lowercase();
                let hits: Vec<_> = self
                    .notes
                    .iter()
                    .filter(|(k, n)| {
                        k.to_lowercase().contains(&query)
                            || n["text"].as_str().unwrap().to_lowercase().contains(&query)
                    })
                    .map(|(key, n)| {
                        let mut hit = json!({"key":key, "revision":n["revision"]});
                        if let Some((_, pages)) = sections(n) {
                            let matching: Vec<_> = pages
                                .iter()
                                .enumerate()
                                .filter(|(_, s)| s.to_lowercase().contains(&query))
                                .map(|(i, _)| i + 1)
                                .collect();
                            if !matching.is_empty() {
                                hit["pages"] = json!(matching);
                            }
                        }
                        hit
                    })
                    .collect();
                json!({"matches":hits})
            }
            "read" => {
                let Some(keys) = args["keys"].as_array() else {
                    return denied;
                };
                if !(1..=READ_LIMIT).contains(&keys.len()) {
                    return denied;
                }
                let page = match args.get("page") {
                    Some(p) if keys.len() == 1 => {
                        let Some(p) = p.as_u64().and_then(|n| usize::try_from(n).ok()) else {
                            return denied;
                        };
                        Some(p)
                    }
                    Some(_) => return denied,
                    None => None,
                };
                if args.as_object().unwrap().len() != 1 + usize::from(page.is_some()) {
                    return denied;
                }
                let Some(notes) = keys
                    .iter()
                    .map(|k| self.open(k.as_str()?, page))
                    .collect::<Option<Vec<_>>>()
                else {
                    return denied;
                };
                for note in &notes {
                    self.opened.insert(
                        note["key"].as_str().unwrap().to_owned(),
                        note["revision"].as_i64().unwrap(),
                    );
                }
                json!({"notes":notes})
            }
            _ => denied,
        }
    }
}

#[test]
#[cfg(target_os = "macos")]
fn page_tools_follow_the_selected_documents() {
    let mut scope = Scope::default();
    scope.add(json!({"key":"order","revision":1,"text":"bus"}));
    assert_eq!(scope.pdf_access(), (false, false));
    scope.add(json!({"key":"pdf","revision":1,"text":"a".repeat(PDF_PREVIEW_LIMIT + 1),"pdf":{"pages":2}}));
    assert_eq!(scope.len(), 2);
    assert_eq!(scope.pdf_access(), (true, true));
}

#[cfg(target_os = "macos")]
pub fn tools() -> [Value; 2] {
    [
        json!({"name":"search","description":"Find selected notes by one nonempty, case-insensitive substring in key or text. PDF hits include matching page numbers.",
            "inputSchema":{"type":"object","properties":{"query":{"type":"string","minLength":1}},
                "required":["query"],"additionalProperties":false}}),
        json!({"name":"read","description":"Open selected notes by exact key. Backlinks list selected notes referring to this revision. Open relevant ones before relying on them. Long PDFs return a partial first page. For specific PDF text, use search then read with one key and the 1-based page number.",
            "inputSchema":{"type":"object","properties":{"keys":{
                "type":"array","items":{"type":"string"},"minItems":1,"maxItems":READ_LIMIT},
                "page":{"type":"integer","minimum":1}},
                "required":["keys"],"additionalProperties":false}}),
    ]
}
