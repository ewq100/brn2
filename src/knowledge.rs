//! Generate one article. Only BRN can pick the target, base revision and dependencies.
use crate::{Failure, Notes, investigation, notes, storage, usage};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

fn invalid(message: &str) -> Failure {
    (5, "agent", format!("{message} No article saved."))
}

fn validate(body: &str, inputs: &[(&str, i64)]) -> Result<(), Failure> {
    if !body.starts_with("# ")
        || !body
            .split_once('\n')
            .is_some_and(|(_, text)| !text.trim().is_empty())
        || body.contains('\0')
    {
        return Err(invalid(
            "Expected a Markdown article starting with a title.",
        ));
    }
    let expected: BTreeSet<_> = inputs.iter().map(|(k, r)| format!("{k}@{r}")).collect();
    let mut cited = BTreeSet::new();
    for tail in body.split("[[").skip(1) {
        let (reference, _) = tail
            .split_once("]]")
            .ok_or_else(|| invalid("Incomplete citation."))?;
        cited.insert(reference.to_owned());
    }
    if expected != cited {
        return Err(invalid("Citations must match the opened source revisions."));
    }
    Ok(())
}

pub fn article(
    dir: &Path,
    agent: &str,
    key: &str,
    sources: &[String],
    instruction: &str,
) -> Result<Value, Failure> {
    let mut db = Notes::open(dir).map_err(storage)?;
    let article = Article::prepare(&mut db, key, sources, instruction)?;
    let result = investigation::ask(dir, agent, sources, &article.prompt)?;
    article.save(&mut db, result)
}

// A terminal turn only performs reads in the worker thread. The UI applies the
// result after checking for Stop, with the same guarded save as the CLI.
pub struct Article {
    key: String,
    base: i64,
    previous: String,
    sources: Vec<String>,
    pub prompt: String,
}

impl Article {
    pub fn prepare(
        db: &mut Notes,
        key: &str,
        sources: &[String],
        instruction: &str,
    ) -> Result<Self, Failure> {
        if key.trim().is_empty()
            || instruction.trim().is_empty()
            || sources.is_empty()
            || sources.iter().any(|k| {
                k == key
                    || k.trim().is_empty()
                    || k.contains("[[")
                    || k.contains("]]")
                    || k.contains(['\n', '\r'])
            })
        {
            return Err(usage());
        }
        let (base, previous) = match db.read(key, None) {
            Ok(note) => {
                if !db.is_article(key, note.revision).map_err(storage)? {
                    return Err((
                        3,
                        "stale",
                        "This note has owner edits or imported text. Choose a new key.".into(),
                    ));
                }
                if note.inputs.iter().any(|i| !sources.contains(&i.key)) {
                    return Err((
                        2,
                        "input",
                        "Select every prior source. See Sources for the list.".into(),
                    ));
                }
                (note.revision, note.text)
            }
            Err(notes::Error::Missing) => (0, String::new()),
            Err(e) => return Err(storage(e)),
        };

        // Avoid spending a turn on a source that already needs review.
        for (source, note) in sources.iter().zip(db.snapshot(sources).map_err(storage)?) {
            if note.inputs.iter().any(|i| i.stale) {
                return Err((
                    3,
                    "stale",
                    format!("Update the sources of {source:?} before writing an article."),
                ));
            }
        }
        // Include the exact checked text. A second read could send a concurrent owner edit.
        let prompt = format!(
            "Write or update a Markdown article. Open every selected source. Distinguish requests, decisions and current conflicts. \
            Give the current facts. Omit superseded values, prior suggestions and change history unless the owner explicitly asks for them. \
            Cite each source next to its claims using exactly [[key@revision]]. Include page numbers outside those brackets when available. \
            Return only Markdown. Begin with a descriptive H1 heading. Omit code fences. If no useful change is supported, return exactly UNCHANGED.\n\
            Previous article (context only): {}\nOwner request: {instruction}",
            json!(previous)
        );
        Ok(Self {
            key: key.to_owned(),
            base,
            previous,
            sources: sources.to_vec(),
            prompt,
        })
    }

    pub fn save(self, db: &mut Notes, mut result: Value) -> Result<Value, Failure> {
        let Self {
            key,
            base,
            previous,
            sources,
            ..
        } = self;
        let body = result["answer"].as_str().unwrap_or_default().trim();
        let mut revision = base;
        if body != "UNCHANGED" {
            // Only the local investigation log can establish what the model saw.
            let mut inputs = Vec::new();
            for source in &sources {
                let observed = result["opened"]
                    .as_array()
                    .and_then(|items| items.iter().find(|i| i["key"] == *source))
                    .and_then(|i| i["revision"].as_i64())
                    .ok_or_else(|| invalid("Some selected sources were not opened."))?;
                inputs.push((source.as_str(), observed));
            }
            validate(body, &inputs)?;
            if previous != body {
                let mut pages = Vec::new();
                for p in result["pages"].as_array().into_iter().flatten() {
                    let Some((source, _)) = inputs
                        .iter()
                        .find(|(k, r)| p["key"] == *k && p["revision"] == *r)
                    else {
                        return Err(invalid("Page source was not opened."));
                    };
                    let page = p["page"]
                        .as_u64()
                        .and_then(|n| u32::try_from(n).ok())
                        .filter(|n| *n > 0)
                        .ok_or_else(|| invalid("Invalid page reference."))?;
                    pages.push((source.to_string(), page));
                }
                revision = db
                    .save_article(&key, base, body.to_owned(), &inputs, pages)
                    .map_err(storage)?;
            }
        }
        result["key"] = json!(key);
        result["revision"] = json!((revision > 0).then_some(revision));
        result["changed"] = json!(revision != base);
        Ok(result)
    }
}

#[test]
fn article_keeps_only_the_pages_seen_by_the_tool_after_restore() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    db.save_pdf(
        "report",
        0,
        "Gate on scanned page".into(),
        None,
        &[],
        notes::Pdf {
            attachment: None,
            pages: 3,
            automatic: false,
        },
    )
    .unwrap();
    let draft = Article::prepare(&mut db, "brief", &["report".into()], "Find the gate").unwrap();
    draft
        .save(
            &mut db,
            json!({
                "answer":"# Delivery\nGate 7 [[report@1]], page 2. See text on page 1.",
                "opened":[{"key":"report","revision":1}],
                "pages":[{"key":"report","revision":1,"page":2}]
            }),
        )
        .unwrap();
    db.edit(
        "brief",
        1,
        crate::Edit::Save {
            body: "Correction".into(),
            file: None,
        },
        &[],
    )
    .unwrap();
    db.edit("brief", 2, crate::Edit::Restore(1), &[]).unwrap();
    db.edit(
        "report",
        1,
        crate::Edit::Save {
            body: "Superseded".into(),
            file: None,
        },
        &[],
    )
    .unwrap();
    drop(db);
    let mut db = Notes::open(dir.path()).unwrap();
    let restored = db.read("brief", None).unwrap();
    let input = &restored.inputs[0];
    assert_eq!((input.used, input.current), (1, 2));
    assert_eq!(crate::input_json(input)["pages"], json!([2]));
}
