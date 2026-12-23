//! Explicit imports only. Leave the capture folder and the helper's receipts alone.
use crate::{Edit, Failure, Notes, email, input_error, notes, storage, usage};
use std::path::Path;

pub fn import(db: &mut Notes, key: &str, file: &Path) -> Result<(i64, bool), Failure> {
    let path = file.canonicalize().map_err(input_error)?;
    let source = path.to_str().ok_or_else(usage)?;
    if !path.is_file() {
        return Err((2, "input", "Expected a regular file.".into()));
    }
    let previous = match db.read(key, None) {
        Ok(note) if note.file.as_deref() == Some(source) => Some(note),
        Ok(_) => {
            return Err((
                3,
                "stale",
                "This key has local edits or a different source. Import under another key.".into(),
            ));
        }
        Err(notes::Error::Missing) => None,
        Err(e) => return Err(storage(e)),
    };
    let mut source = notes::Import {
        path: source.to_owned(),
        original: None,
    };
    let body = if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("eml"))
    {
        let bytes = std::fs::read(&path).map_err(input_error)?;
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
    if previous.is_some_and(|n| n.text == body && n.hash == source.hash()) {
        return Ok((base, false));
    }
    let edit = Edit::Save {
        body,
        file: Some(source),
    };
    let rev = db.edit(key, base, edit, &[]).map_err(storage)?;
    Ok((rev, true))
}

// The helper appends its stable message digest or Teams capture UUID to the name.
// A subject is neither unique nor a convenient key at the interactive prompt.
fn capture_key(name: &str) -> Option<String> {
    let (stem, extension) = name.rsplit_once('.')?;
    if name.starts_with('.') || stem.trim().is_empty() {
        return None;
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
    email.then(|| stem.to_owned())
}

#[derive(Default)]
pub struct Batch {
    pub imported: Vec<(String, i64)>,
    pub unchanged: usize,
    pub failed: Vec<(String, Failure)>,
}

pub fn sync(db: &mut Notes, dir: &Path) -> Result<Batch, Failure> {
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
    let mut batch = Batch::default();
    for (key, file) in files {
        match import(db, &key, &file) {
            Ok((revision, true)) => batch.imported.push((key, revision)),
            Ok((_, false)) => batch.unchanged += 1,
            Err(error) => batch.failed.push((key, error)),
        }
    }
    Ok(batch)
}
