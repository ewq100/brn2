//! Text is a searchable projection. Only a recorded PDF revision can render a
//! page, always from its own original or its pinned email input.
use crate::notes::{Error, Import, Note, Pdf};
use crate::{Failure, Notes, email, storage};
use serde_json::{Value, json};
use std::io::{Read, Seek, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn problem(message: impl Into<String>) -> Failure {
    (2, "pdf", message.into())
}

// Anonymous input/output files keep paths supplied by a message out of the
// command and bound memory use even for a broken or unexpectedly large PDF.
fn poppler(
    tool: &str,
    args: &[&str],
    data: &[u8],
    cancel: &AtomicBool,
) -> Result<Vec<u8>, Failure> {
    let fail =
        |e: std::io::Error| problem(format!("Cannot run {tool}. Check Poppler on PATH. {e}"));
    let mut input = tempfile::tempfile().map_err(fail)?;
    input.write_all(data).map_err(fail)?;
    input.rewind().map_err(fail)?;
    let mut output = tempfile::tempfile().map_err(fail)?;
    let mut child = Command::new(tool)
        .args(args)
        .stdin(Stdio::from(input))
        .stdout(Stdio::from(output.try_clone().map_err(fail)?))
        .stderr(Stdio::null())
        .spawn()
        .map_err(fail)?;
    let started = Instant::now();
    const LIMIT: u64 = 16 * 1024 * 1024;
    loop {
        if let Some(status) = child.try_wait().map_err(fail)? {
            if !status.success() {
                return Err(problem(format!(
                    "{tool} failed. Check PDF permissions and page number."
                )));
            }
            break;
        }
        if cancel.load(Ordering::Acquire)
            || started.elapsed() > Duration::from_secs(30)
            || output.metadata().map_err(fail)?.len() > LIMIT
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(problem(format!(
                "{tool} cancelled or exceeded 30 seconds or 16 MiB of output."
            )));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let len = output.metadata().map_err(fail)?.len();
    if len == 0 || len > LIMIT {
        return Err(problem(format!(
            "{tool} returned no output or exceeded 16 MiB."
        )));
    }
    output.rewind().map_err(fail)?;
    let mut data = Vec::with_capacity(len as usize);
    output.read_to_end(&mut data).map_err(fail)?;
    Ok(data)
}

pub fn page(data: &[u8], page: usize, cancel: &AtomicBool) -> Result<Vec<u8>, Failure> {
    let n = page.to_string();
    let png = poppler(
        "pdftoppm",
        &[
            "-png",
            "-singlefile",
            "-scale-to",
            "1800",
            "-f",
            &n,
            "-l",
            &n,
            "-",
        ],
        data,
        cancel,
    )?;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(problem("pdftoppm returned an invalid PNG."));
    }
    Ok(png)
}

pub fn render(
    db: &mut Notes,
    note: &Note,
    number: usize,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, Failure> {
    if !note.pdf.is_some_and(|d| (1..=d.pages).contains(&number)) {
        return Err(problem("Choose a page of a processed PDF note."));
    }
    page(&document(db, note)?, number, cancel)
}

pub fn document(db: &mut Notes, note: &Note) -> Result<Vec<u8>, Failure> {
    let pdf = note.pdf.ok_or_else(|| problem("Choose a PDF note."))?;
    if let Some(index) = pdf.attachment {
        if pdf.pages == 0 {
            return Err(problem(
                "This attachment is no longer available. Choose an earlier revision.",
            ));
        }
        let [input] = note.inputs.as_slice() else {
            return Err(problem("Missing email link."));
        };
        let email = db.read(&input.key, Some(input.used)).map_err(storage)?;
        email::attachment(&original(db, &email)?, index)
    } else {
        original(db, note)
    }
}

fn original(db: &Notes, note: &Note) -> Result<Vec<u8>, Failure> {
    let hash = note
        .hash
        .ok_or((4, "missing", "No original at this revision.".into()))?;
    db.original(hash).map_err(storage)
}
fn sections(text: &str) -> (String, usize, Vec<usize>) {
    let mut body = String::new();
    let mut missing = Vec::new();
    let mut pages = 0;
    for page in text.split_terminator('\x0c') {
        pages += 1;
        body.push_str(&format!("\n\n## Page {pages}\n\n"));
        if page.trim().is_empty() {
            missing.push(pages);
            body.push_str("[No text extracted. Inspect the original page.]");
        } else {
            body.push_str(page.trim_end());
        }
    }
    (body, pages, missing)
}

fn text(data: &[u8], cancel: &AtomicBool) -> Result<(String, usize, Vec<usize>), Failure> {
    if !data[..data.len().min(1024)]
        .windows(5)
        .any(|s| s == b"%PDF-")
    {
        return Err(problem("Expected a PDF header. Check the original file."));
    }
    let output = poppler(
        "pdftotext",
        &["-layout", "-enc", "UTF-8", "-", "-"],
        data,
        cancel,
    )?;
    let text = std::str::from_utf8(&output).map_err(|_| problem("Invalid text from pdftotext."))?;
    Ok(sections(text))
}

const CHECK: &str = "Check marks, figures and table alignment against the original.";

#[derive(Default)]
pub struct Processing {
    pub documents: Vec<Value>,
    pub warnings: Vec<String>,
}

impl Processing {
    pub fn report(self, mut result: Value) -> Value {
        if !self.documents.is_empty() {
            result["documents"] = Value::Array(self.documents);
        }
        if !self.warnings.is_empty() {
            result["warnings"] = json!(self.warnings);
        }
        result
    }
}

// Store the file even when Poppler is missing, so process can retry offline.
pub fn standalone(
    db: &mut Notes,
    key: &str,
    previous: Option<&Note>,
    file: Import,
    result: &mut Processing,
    cancel: &AtomicBool,
) -> Result<(i64, bool), Failure> {
    let bytes = file
        .original
        .as_deref()
        .ok_or_else(|| problem("Missing PDF."))?;
    let base = previous.map_or(0, |n| n.revision);
    let same = previous.is_some_and(|n| n.hash == file.hash());
    if same
        && let Some(doc) = previous.and_then(|n| n.pdf)
        && doc.pages > 0
    {
        result
            .documents
            .push(json!({"key":key,"revision":base,"changed":false,"pages":doc.pages}));
        return Ok((base, false));
    }
    let (body, pages, missing) = match text(bytes, cancel) {
        Ok((body, pages, missing)) => (format!("PDF text. {CHECK}{body}"), pages, missing),
        Err((_, _, message)) => {
            result
                .warnings
                .push(format!("{key}: {message} Retry with process."));
            if same {
                return Ok((base, false));
            }
            (
                "PDF text unavailable. The original is saved. Retry with process.".into(),
                0,
                vec![],
            )
        }
    };
    let pdf = Pdf {
        attachment: None,
        pages,
        automatic: false,
    };
    let rev = db
        .save_pdf(key, base, body, Some(file), &[], pdf)
        .map_err(storage)?;
    result.documents.push(
        json!({"key":key,"revision":rev,"changed":true,"pages":pages,"without_text":missing}),
    );
    Ok((rev, true))
}

pub fn process(db: &mut Notes, key: &str) -> Result<Processing, Failure> {
    let note = db.read(key, None).map_err(storage)?;
    retry(db, key, note, &AtomicBool::new(false))
}

pub fn unfinished(db: &mut Notes, cancel: &AtomicBool) -> Result<Processing, Failure> {
    let mut batch = Processing::default();
    for (key, revision) in db.pending_originals().map_err(storage)? {
        if cancel.load(Ordering::Acquire) {
            break;
        }
        let note = db.read(&key, None).map_err(storage)?;
        if note.revision != revision {
            continue;
        }
        match retry(db, &key, note, cancel) {
            Ok(result) => {
                batch.documents.extend(result.documents);
                batch.warnings.extend(result.warnings);
            }
            Err((_, _, message)) => batch.warnings.push(format!("{key}: {message}")),
        }
    }
    Ok(batch)
}

fn retry(
    db: &mut Notes,
    key: &str,
    note: Note,
    cancel: &AtomicBool,
) -> Result<Processing, Failure> {
    let raw = original(db, &note)?;
    let mut result = Processing::default();
    if note.pdf.is_some() {
        let file = Import {
            path: note
                .file
                .clone()
                .ok_or_else(|| problem("Missing PDF import."))?,
            original: Some(raw),
        };
        standalone(db, key, Some(&note), file, &mut result, cancel)?;
        return Ok(result);
    }
    process_email(db, key, note.revision, &raw, cancel)
}

pub fn process_email(
    db: &mut Notes,
    key: &str,
    revision: i64,
    raw: &[u8],
    cancel: &AtomicBool,
) -> Result<Processing, Failure> {
    let mut result = Processing::default();
    let mut pending = db.managed_attachments(key).map_err(storage)?;
    let mut complete = true;
    for number in email::pdf_numbers(raw)? {
        let target = format!("{key}-pdf-{number}");
        let part = Attachment {
            source: key,
            used: revision,
            number,
            raw,
        };
        if cancel.load(Ordering::Acquire) {
            return Err(problem("Processing stopped."));
        }
        match part.save(db, &target, true, cancel) {
            Ok(document) => {
                result.documents.push(document);
                pending.retain(|n| *n != number);
            }
            Err(err) if cancel.load(Ordering::Acquire) => return Err(err),
            Err((_, kind, message)) => {
                // Retrying cannot resolve a deliberate local edit. Report it
                // once and leave the choice of a new key to the owner.
                complete &= kind == "stale";
                result.warnings.push(format!("{target}: {message}"));
            }
        }
    }
    // A changed message may remove or break a PDF. Retire its old projection
    // so search and articles cannot keep relying on it as current evidence.
    for number in pending {
        let target = format!("{key}-pdf-{number}");
        let previous = db.read(&target, None).map_err(storage)?;
        if previous
            .pdf
            .is_some_and(|d| d.automatic && d.attachment == Some(number))
            && previous
                .inputs
                .iter()
                .any(|i| i.key == key && i.used != revision)
        {
            let body = format!(
                "Attachment {number} is absent or unreadable in [[{key}@{revision}]]. See the earlier revision for the previous PDF."
            );
            let pdf = Pdf {
                attachment: Some(number),
                pages: 0,
                automatic: true,
            };
            let revision = db
                .save_pdf(
                    &target,
                    previous.revision,
                    body,
                    None,
                    &[(key, revision)],
                    pdf,
                )
                .map_err(storage)?;
            result
                .documents
                .push(json!({"key":target,"revision":revision,"changed":true,"pages":0}));
        }
    }
    if complete {
        db.mark_mail_complete(key, revision).map_err(storage)?;
    }
    Ok(result)
}

struct Attachment<'a> {
    source: &'a str,
    used: i64,
    number: usize,
    raw: &'a [u8],
}

impl Attachment<'_> {
    fn save(
        &self,
        db: &mut Notes,
        target: &str,
        automatic: bool,
        cancel: &AtomicBool,
    ) -> Result<Value, Failure> {
        let Self {
            source,
            used,
            number,
            raw,
        } = *self;
        let base = match db.read(target, None) {
            Err(Error::Missing) => 0,
            Err(e) => return Err(storage(e)),
            Ok(note) => {
                let conflict = || {
                    (3,"stale","PDF target contains a different note or owner edits. Use extract with a new key.".into())
                };
                let Some(pdf) = note.pdf.filter(|p| p.attachment == Some(number)) else {
                    return Err(conflict());
                };
                let Some(input) = note.inputs.iter().find(|i| i.key == source) else {
                    return Err(conflict());
                };
                if input.used == used && pdf.pages > 0 {
                    return Ok(
                        json!({"key":target,"revision":note.revision,"pages":pdf.pages,"changed":false}),
                    );
                }
                if !automatic || !pdf.automatic {
                    return Err(conflict());
                }
                note.revision
            }
        };
        let data = email::attachment(raw, number)?;
        let (sections, pages, missing) = text(&data, cancel)?;
        let body =
            format!("PDF text from [[{source}@{used}]], attachment {number}.\n{CHECK}{sections}");
        let pdf = Pdf {
            attachment: Some(number),
            pages,
            automatic,
        };
        let revision = db
            .save_pdf(target, base, body, None, &[(source, used)], pdf)
            .map_err(storage)?;
        Ok(
            json!({"key":target,"revision":revision,"changed":true,"pages":pages,"without_text":missing}),
        )
    }
}

pub fn extract(
    db: &mut Notes,
    source: &str,
    number: usize,
    target: &str,
) -> Result<Value, Failure> {
    let note = db.read(source, None).map_err(storage)?;
    let raw = original(db, &note)?;
    Attachment {
        source,
        used: note.revision,
        number,
        raw: &raw,
    }
    .save(db, target, false, &AtomicBool::new(false))
}
#[test]
fn keep_page_numbers_and_table_spacing() {
    let (body, pages, missing) = sections("A   B\n\x0c\x0cC\x0c\x0c");
    assert_eq!(pages, 4);
    assert_eq!(missing, [2, 4]);
    assert!(body.contains("A   B") && body.contains("Page 3\n\nC"));
}
