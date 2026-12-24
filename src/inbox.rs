//! Only deliberate imports and the chosen inbox. Leave the capture folder and the helper's receipts alone.
use crate::{Edit, Failure, Notes, email, input_error, notes, pdf, usage};
use sha2::Digest;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub mod watch;

pub fn import(
    db: &mut Notes,
    key: &str,
    file: &Path,
) -> Result<(i64, bool, pdf::Processing), Failure> {
    let mut processing = pdf::Processing::default();
    let (revision, changed) = import_file(
        db,
        key,
        file,
        false,
        &mut processing,
        &AtomicBool::new(false),
    )?;
    Ok((revision, changed, processing))
}

fn import_file(
    db: &mut Notes,
    key: &str,
    file: &Path,
    scanning: bool,
    processing: &mut pdf::Processing,
    cancel: &AtomicBool,
) -> Result<(i64, bool), Failure> {
    let path = file.canonicalize().map_err(input_error)?;
    let source = path.to_str().ok_or_else(usage)?;
    if !path.is_file() {
        return Err((2, "input", "Expected a regular file.".into()));
    }
    let previous = db.file_state(key, source, scanning)?;
    let base = previous.head;
    let extension = path.extension().unwrap_or_default();
    let pdf = extension.eq_ignore_ascii_case("pdf");
    let email = extension.eq_ignore_ascii_case("eml");
    let bytes = std::fs::read(&path).map_err(input_error)?;
    let source = |original| notes::Import {
        path: source.to_owned(),
        original,
    };
    let hash = (email || pdf).then(|| sha2::Sha256::digest(&bytes).into());
    let same = if hash.is_some() {
        previous.hash == hash
    } else {
        previous.text.as_deref().map(str::as_bytes) == Some(&bytes)
    };
    if !previous.can_replace {
        // After a move or a local edit a watcher may recognize the same
        // bytes. It never adopts a different path or replaces the edit.
        if scanning && same {
            return Ok((base, false));
        }
        return Err((
            3,
            "stale",
            "This key has local edits or a different source. Import under another key.".into(),
        ));
    }
    if pdf {
        return pdf::standalone(
            db,
            key,
            base,
            same.then_some(previous.pages),
            source(Some(bytes)),
            processing,
            cancel,
        );
    }
    if same && (!email || (scanning && previous.processed)) {
        return Ok((base, false));
    }
    let (body, original) = if email {
        (email::render(&bytes)?, Some(bytes))
    } else {
        let text = String::from_utf8(bytes)
            .ok()
            .filter(|s| !s.contains('\0'))
            .ok_or_else(|| (2, "input", "Expected a UTF-8 text file.".into()))?;
        (text, None)
    };
    let (rev, changed) = if same && previous.text.as_ref() == Some(&body) {
        (base, false)
    } else {
        let edit = Edit::Save {
            body,
            file: Some(source(original)),
        };
        (db.edit(key, base, edit, &[])?, true)
    };
    // Saving the original comes first. Retrying an interrupted import can
    // complete missing documents without duplicating successful extractions.
    if let Some(hash) = hash {
        let raw = db.original(hash)?;
        let mut result = pdf::process_email(db, key, rev, &raw, cancel)?;
        processing.documents.append(&mut result.documents);
        processing.warnings.append(&mut result.warnings);
    }
    Ok((rev, changed))
}

// The helper appends its stable message digest or Teams capture UUID to the name.
// A subject is neither unique nor a convenient key at the interactive prompt.
fn capture_key(name: &str) -> Option<String> {
    let (stem, extension) = name.rsplit_once('.')?;
    if name.starts_with('.') || stem.trim().is_empty() {
        return None;
    }
    if extension.eq_ignore_ascii_case("pdf") {
        return Some(format!("pdf-{stem}"));
    }
    let email = extension.eq_ignore_ascii_case("eml");
    if let Some((client, rest)) = stem.split_once(" - ")
        && ((client == "Outlook" && email) || (client == "Teams" && extension == "md"))
        && let Some((_, id)) = rest.rsplit_once(" - ")
        && !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    {
        return Some(format!("{}-{id}", client.to_lowercase()));
    }
    email.then(|| format!("email-{stem}"))
}

#[derive(Default)]
pub struct Batch {
    pub imported: Vec<(String, i64)>,
    pub unchanged: usize,
    pub failed: Vec<(String, Failure)>,
    pub processing: pdf::Processing,
}

pub fn sync(db: &mut Notes, dir: &Path) -> Result<Batch, Failure> {
    Ok(capture(db, files(dir)?, &AtomicBool::new(false)))
}

fn files(dir: &Path) -> Result<Vec<(String, PathBuf)>, Failure> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(input_error)? {
        let entry = entry.map_err(input_error)?;
        if entry.file_type().map_err(input_error)?.is_file()
            && let Some(key) = entry.file_name().to_str().and_then(capture_key)
        {
            files.push((key, entry.path()));
        }
    }
    files.sort();
    Ok(files)
}

fn capture(db: &mut Notes, files: Vec<(String, PathBuf)>, cancel: &AtomicBool) -> Batch {
    let mut batch = Batch::default();
    for (key, file) in files {
        if cancel.load(Ordering::Acquire) {
            break;
        }
        match import_file(db, &key, &file, true, &mut batch.processing, cancel) {
            Ok((revision, true)) => batch.imported.push((key, revision)),
            Ok((_, false)) => batch.unchanged += 1,
            Err(error) => batch.failed.push((key, error)),
        }
    }
    batch
}
