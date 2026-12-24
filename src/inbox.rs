//! Only deliberate imports and the chosen inbox. Leave the capture folder and the helper's receipts alone.
use crate::{Edit, Failure, Notes, email, input_error, notes, pdf, storage, usage};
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
    let previous = match db.read(key, None) {
        Ok(note) => Some(note),
        Err(notes::Error::Missing) => None,
        Err(e) => return Err(storage(e)),
    };
    let conflict = (
        3,
        "stale",
        "This key has local edits or a different source. Import under another key.".into(),
    );
    if scanning && let Some(note) = &previous {
        let last = db
            .last_import(key)
            .map_err(storage)?
            .ok_or_else(|| conflict.clone())?;
        if last.revision != note.revision || last.file.as_deref() != Some(source) {
            // Copies can move with a recovered library. Compare the last import
            // without replacing annotations, reversing Undo or changing the path.
            let bytes = std::fs::read(&path).map_err(input_error)?;
            let unchanged = match last.hash {
                Some(hash) => <[u8; 32]>::from(sha2::Sha256::digest(&bytes)) == hash,
                None => bytes == last.text.as_bytes(),
            };
            return if unchanged {
                Ok((note.revision, false))
            } else {
                Err(conflict)
            };
        }
    }
    if previous
        .as_ref()
        .is_some_and(|n| n.file.as_deref() != Some(source))
    {
        return Err(conflict);
    }
    let mut source = notes::Import {
        path: source.to_owned(),
        original: None,
    };
    let extension = path.extension().unwrap_or_default();
    if extension.eq_ignore_ascii_case("pdf") {
        source.original = Some(std::fs::read(&path).map_err(input_error)?);
        return pdf::standalone(db, key, previous.as_ref(), source, processing, cancel);
    }
    let is_email = extension.eq_ignore_ascii_case("eml");
    let body = if is_email {
        let bytes = std::fs::read(&path).map_err(input_error)?;
        if scanning
            && let Some(note) = &previous
            && note.hash == Some(sha2::Sha256::digest(&bytes).into())
            && db.mail_complete(key, note.revision).map_err(storage)?
        {
            return Ok((note.revision, false));
        }
        let text = email::render(&bytes)?;
        source.original = Some(bytes);
        text
    } else {
        let text = std::fs::read_to_string(&path).map_err(input_error)?;
        if text.contains('\0') {
            return Err((2, "input", "Expected a UTF-8 text file.".into()));
        }
        text
    };
    let base = previous.as_ref().map_or(0, |n| n.revision);
    let hash = source.hash();
    let (rev, changed) = if previous.is_some_and(|n| n.text == body && n.hash == hash) {
        (base, false)
    } else {
        let edit = Edit::Save {
            body,
            file: Some(source),
        };
        (db.edit(key, base, edit, &[]).map_err(storage)?, true)
    };
    // Saving the original comes first. Retrying an interrupted import can
    // complete missing documents without duplicating successful extractions.
    if let Some(hash) = hash {
        let raw = db.original(hash).map_err(storage)?;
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
