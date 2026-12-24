//! Freeze all named evidence before starting a provider. The opened list is
//! built here from successful reads, never from citations in a model answer.
use crate::{Failure, Notes, codex, note_json, pdf, scope, storage, summary, usage};
use base64::Engine;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[path = "kiro.rs"]
mod kiro;

pub fn ask(dir: &Path, agent: &str, keys: &[String], question: &str) -> Result<Value, Failure> {
    ask_cancellable(dir, agent, keys, question, &AtomicBool::new(false), None)
}

pub fn ask_cancellable(
    dir: &Path,
    agent: &str,
    keys: &[String],
    question: &str,
    cancel: &AtomicBool,
    selected: Option<Vec<crate::notes::Note>>,
) -> Result<Value, Failure> {
    if cancel.load(Ordering::Acquire) {
        return Err((5, "agent", "Investigation cancelled.".into()));
    }
    if !matches!(agent, "codex" | "kiro")
        || keys.is_empty()
        || question.trim().is_empty()
        || keys.iter().any(|k| k.trim().is_empty())
    {
        return Err(usage());
    }
    let mut scope = scope::Scope::default();
    let mut db = Notes::open(dir).map_err(storage)?;
    // A terminal request already captured the revisions shown in its composer.
    let notes = match selected {
        Some(notes) => notes,
        None => db.snapshot(keys).map_err(storage)?,
    };
    let binary = if agent == "kiro" { "kiro-cli" } else { "codex" };
    if crate::setup::executable(binary).is_none() {
        return Err((
            5,
            "agent",
            format!(
                "Cannot find {binary} on PATH. Install the CLI or check your PATH with brn2 doctor."
            ),
        ));
    }
    let mut tools = scope::tools().to_vec();
    let mut prompt = String::new();
    if keys.len() > scope::READ_LIMIT {
        prompt.push_str("For focused questions start with search to locate the subject. Follow relevant [[key]] references and backlinks one hop at a time, reading only the evidence needed. A link alone is not evidence.\n");
    }
    let has_pdf = notes.iter().any(|n| n.pdf.is_some_and(|p| p.pages > 0));
    if notes
        .iter()
        .any(|n| n.pdf.is_some_and(|p| p.pages > 1) && n.text.len() > scope::PDF_PREVIEW_LIMIT)
    {
        prompt.push_str("For specific PDF terms or identifiers use search to locate matching pages, then read the relevant page text using one key and page. A partial read is not the whole report.\n");
    }
    let images = has_pdf && crate::setup::executable("pdftoppm").is_some();
    if images {
        tools.push(json!({"name":"page",
            "description":"Inspect one image from a PDF note you have read. Use the PDF note key and 1-based page number. Only request pages needed for unresolved evidence, such as a scan or checkbox.",
            "inputSchema":{"type":"object","properties":{
                "key":{"type":"string"},"page":{"type":"integer","minimum":1}},
                "required":["key","page"],"additionalProperties":false}}));
        prompt.push_str("Read the extracted text first. The page tool can render any page of an opened PDF, including text pages. Use it for unresolved details such as check marks, ambiguous rows or unexpected values. Only report an image as unavailable if the tool fails. Cite the PDF note key@revision and page number. For Markdown links put page numbers outside [[key@revision]].\n");
    } else if has_pdf {
        prompt.push_str("PDF page images are unavailable. Use only extracted text and explicitly mark any unverified visual details as unknown.\n");
    }
    for (key, note) in keys.iter().zip(notes) {
        scope.add(note_json(key, note));
    }
    prompt.push_str(&format!(
        "Selected note keys: {}\nQuestion: {question}",
        json!(keys)
    ));
    let mut pages = Vec::new();
    let mut call = |tool: &str, args: &Value| {
        if images && tool == "page" {
            return page(&mut db, &scope, &mut pages, args, cancel);
        }
        scope.call(tool, args)
    };
    let mut result = match agent {
        "codex" => codex::turn(dir, &prompt, cancel, tools, |tool, args| {
            Some(call(tool, args))
        })
        .map_err(|e| (5, "agent", format!("Codex: {e}")))?
        .ok_or((5, "agent", "Codex interrupted".into()))?,
        "kiro" => kiro::turn(dir, &prompt, cancel, &tools, &mut call)
            .map_err(|e| (5, "agent", format!("Kiro: {e}")))?,
        _ => unreachable!(),
    };
    let mut warnings = Vec::new();
    if has_pdf && !images {
        warnings.push(
            "PDF text only. Install Poppler with pdftoppm on PATH to inspect page images."
                .to_owned(),
        );
    }
    for (key, &opened) in &scope.opened {
        match db.evidence_status(key, opened) {
            Ok((current, _)) if current != opened => warnings.push(format!(
                "Opened {key}@{opened}. The current revision is {key}@{current}."
            )),
            Ok((_, true)) => warnings.push(format!(
                "The evidence for {key}@{opened} is stale. Review its sources."
            )),
            Ok((_, false)) => {}
            Err(_) => warnings.push(format!(
                "Could not verify whether {key}@{opened} is current."
            )),
        }
    }
    if !warnings.is_empty() {
        result["warnings"] = json!(warnings);
    }
    result["opened"] = summary(scope.opened.into_iter().collect());
    if !pages.is_empty() {
        result["pages"] = Value::Array(pages);
    }
    Ok(result)
}

// Neither a path, an attachment index nor a revision comes from the model.
// Reloading the immutable revision avoids keeping every selected PDF in memory.
fn page(
    db: &mut Notes,
    scope: &scope::Scope,
    pages: &mut Vec<Value>,
    args: &Value,
    cancel: &AtomicBool,
) -> Value {
    let denied = json!({"error":"unavailable"});
    let (Some(key), Some(number)) = (args["key"].as_str(), args["page"].as_u64()) else {
        return denied;
    };
    if args.as_object().is_none_or(|o| o.len() != 2) || !(1..=i32::MAX as u64).contains(&number) {
        return denied;
    }
    let Some(&revision) = scope.opened.get(key) else {
        return denied;
    };
    let Ok(note) = db.read(key, Some(revision)) else {
        return denied;
    };
    let Some(doc) = note.pdf.filter(|d| d.pages >= number as usize) else {
        return denied;
    };
    let Ok(png) = pdf::render(db, &note, number as usize, cancel) else {
        return json!({"error":"Could not render this PDF page. Report its visual evidence as unavailable."});
    };
    let mut seen = json!({"key":key,"revision":revision,"page":number});
    if let Some(attachment) = doc.attachment {
        let input = &note.inputs[0];
        seen["attachment"] = json!(attachment);
        seen["email"] = json!({"key":input.key,"revision":input.used});
    }
    if !pages.contains(&seen) {
        pages.push(seen);
    }
    json!({"png":base64::engine::general_purpose::STANDARD.encode(png)})
}
