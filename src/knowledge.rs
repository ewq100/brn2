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

        // Include the exact checked text. A second read could send a concurrent owner edit.
        let prompt = format!(
            "Write or update a Markdown article. Open every selected source. Distinguish requests, decisions and conflicts. \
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
                revision = db
                    .save_article(&key, base, body.to_owned(), &inputs)
                    .map_err(storage)?;
            }
        }
        result["key"] = json!(key);
        result["revision"] = json!((revision > 0).then_some(revision));
        result["changed"] = json!(revision != base);
        Ok(result)
    }
}
