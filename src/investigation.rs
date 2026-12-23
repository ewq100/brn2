//! Freeze all named evidence before starting a provider. The opened list is
//! built here from successful reads, never from citations in a model answer.
use crate::{Failure, Notes, codex, note_json, scope::Scope, storage, summary, usage};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[path = "kiro.rs"]
mod kiro;

pub fn ask(dir: &Path, agent: &str, keys: &[String], question: &str) -> Result<Value, Failure> {
    ask_cancellable(dir, agent, keys, question, &AtomicBool::new(false))
}

pub fn ask_cancellable(
    dir: &Path,
    agent: &str,
    keys: &[String],
    question: &str,
    cancel: &AtomicBool,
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
    let mut scope = Scope::default();
    let notes = Notes::open(dir)
        .map_err(storage)?
        .snapshot(keys)
        .map_err(storage)?;
    for (key, note) in keys.iter().zip(notes) {
        scope.add(note_json(key, note));
    }
    let prompt = format!("Selected note keys: {}\nQuestion: {question}", json!(keys));
    let mut result = match agent {
        "codex" => codex::turn(dir, &prompt, cancel, |tool, args| {
            Some(scope.call(tool, args))
        })
        .map_err(|e| (5, "agent", format!("Codex: {e}")))?
        .ok_or((5, "agent", "Codex interrupted".into()))?,
        "kiro" => kiro::turn(dir, &prompt, &mut scope, cancel)
            .map_err(|e| (5, "agent", format!("Kiro: {e}")))?,
        _ => unreachable!(),
    };
    result["opened"] = summary(scope.opened.into_iter().collect());
    Ok(result)
}
