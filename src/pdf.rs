//! Extract only a deliberately selected attachment. The original stays in SQLite.
use crate::{Edit, Failure, Notes, email, storage};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn poppler(tool: &str, args: &[&str], data: &[u8]) -> Result<Vec<u8>, Failure> {
    let fail = |e: std::io::Error| {
        (
            2,
            "pdf",
            format!("Cannot run {tool}. Check Poppler on PATH. {e}"),
        )
    };
    // Feed the renderer an anonymous file. Never pass a source-supplied filename.
    let mut input = tempfile::tempfile().map_err(fail)?;
    input.write_all(data).map_err(fail)?;
    std::io::Seek::rewind(&mut input).map_err(fail)?;
    let result = Command::new(tool)
        .args(args)
        .stdin(Stdio::from(input))
        .output()
        .map_err(fail)?;
    if !result.status.success() || result.stdout.is_empty() {
        return Err((
            2,
            "pdf",
            format!("{tool} failed. Check Poppler, PDF permissions and page number."),
        ));
    }
    Ok(result.stdout)
}

pub fn page(data: &[u8], page: usize) -> Result<Vec<u8>, Failure> {
    let n = page.to_string();
    poppler(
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
    )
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

pub fn extract(
    db: &mut Notes,
    source: &str,
    number: usize,
    target: &str,
) -> Result<Value, Failure> {
    let note = db.read(source, None).map_err(storage)?;
    let hash = note
        .hash
        .ok_or((4, "missing", "No original email at this revision.".into()))?;
    let data = email::attachment(&db.original(hash).map_err(storage)?, number)?;
    let output = poppler("pdftotext", &["-layout", "-enc", "UTF-8", "-", "-"], &data)?;
    let text =
        String::from_utf8(output).map_err(|_| (2, "pdf", "Invalid text from pdftotext.".into()))?;
    let (sections, pages, missing) = sections(&text);
    let used = note.revision;
    let body = format!(
        "PDF text from [[{source}@{used}]], attachment {number}.\nCheck marks, figures and table alignment against the original.{sections}"
    );
    let (revision, changed) = match db.read(target, None) {
        Ok(existing)
            if existing.text == body
                && existing
                    .inputs
                    .iter()
                    .any(|i| i.key == source && i.used == used) =>
        {
            (existing.revision, false)
        }
        Ok(_) => return Err((3, "stale", "Choose a new key for the extracted PDF.".into())),
        Err(crate::notes::Error::Missing) => (
            db.edit(
                target,
                0,
                Edit::Save { body, file: None },
                &[(source, used)],
            )
            .map_err(storage)?,
            true,
        ),
        Err(e) => return Err(storage(e)),
    };
    Ok(
        json!({"key":target,"revision":revision,"changed":changed,"pages":pages,"without_text":missing}),
    )
}

#[test]
fn keep_page_numbers_and_table_spacing() {
    let (body, pages, missing) = sections("A   B\n\x0c\x0cC\x0c\x0c");
    assert_eq!(pages, 4);
    assert_eq!(missing, [2, 4]);
    assert!(body.contains("A   B") && body.contains("Page 3\n\nC"));
}
