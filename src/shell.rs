//! Interactive owner commands over the same store as the JSON CLI.
use crate::{Edit, Failure, Notes, input_error, notes};
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

const HELP: &str = "home                 brief, attention and recent notes
read KEY             open a note
search TEXT          find current notes
links KEY            list references and backlinks
sources KEY          show sources used and their current revisions
edit KEY             create or edit in $EDITOR
draft KEY SOURCE     write a new note based on a source
review KEY           see changed evidence and update the draft in $EDITOR
inbox PATH           import Send to BRN captures
import KEY PATH      capture or refresh text, EML or PDF
process KEY          retry PDF extraction from a saved original
undo                 reverse the last revision made in this session
quit                 close BRN";

fn printable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect()
}

fn home(db: &mut Notes) -> Result<(), Failure> {
    println!("\nBRIEF");
    match db.read("brief", None) {
        Ok(note) => println!("{}", printable(&note.text)),
        Err(notes::Error::Missing) => println!("Use edit brief to capture where you left off."),
        Err(e) => return Err(e.into()),
    }
    println!("\nATTENTION");
    let attention = db.attention()?;
    if attention.is_empty() {
        println!("Nothing needs attention.");
    }
    for row in attention {
        let changes: Vec<_> = row
            .inputs
            .iter()
            .map(|i| {
                if i.used == i.current {
                    format!("sources of {} changed", printable(&i.key))
                } else {
                    format!("{} · {} → {}", printable(&i.key), i.used, i.current)
                }
            })
            .collect();
        println!("  {}    {}", printable(&row.key), changes.join(", "));
    }
    println!("\nRECENT");
    for (key, _) in db.recent()? {
        println!("  {}", printable(&key));
    }
    Ok(())
}

pub(super) fn edit(
    db: &mut Notes,
    dir: &Path,
    key: &str,
    review: bool,
    source: Option<&str>,
) -> Result<Option<i64>, Failure> {
    let (base, original, mut inputs) = match db.read(key, None) {
        Ok(note) if source.is_none() => (note.revision, note.text, note.inputs),
        Ok(_) => return Err((3, "stale", "Choose a new key for the draft.".into())),
        Err(notes::Error::Missing) if !review => (0, String::new(), vec![]),
        Err(e) => return Err(e.into()),
    };
    if let Some(key) = source {
        let rev = db.latest(key)?;
        inputs.push(notes::Input {
            key: key.to_owned(),
            used: rev,
            current: rev,
            stale: false,
            pages: Vec::new(),
        });
    }
    if !review && inputs.iter().any(|i| i.stale) {
        return Err((3, "stale", format!("Evidence changed. Use review {key}.")));
    }
    if review || source.is_some() {
        for i in &inputs {
            let evidence = db.read(&i.key, Some(i.current))?;
            for input in evidence.inputs.iter().filter(|input| input.stale) {
                println!(
                    "Review {} before relying on {}.",
                    printable(&input.key),
                    printable(&i.key)
                );
            }
            println!(
                "\n{} · {}\n{}",
                printable(&i.key),
                i.current,
                printable(&evidence.text)
            );
        }
    }

    // Keep an ordinary file until SQLite accepts the edit, including on interruption.
    let mut tmp = tempfile::Builder::new()
        .prefix("brn2-edit-")
        .suffix(".md")
        .tempfile_in(dir)
        .map_err(input_error)?;
    tmp.write_all(original.as_bytes()).map_err(input_error)?;
    let (_, path) = tmp.keep().map_err(|e| input_error(e.error))?;
    let result = (|| {
        let editor = std::env::var_os("EDITOR").unwrap_or_else(|| "vi".into());
        let status = Command::new(editor)
            .arg(&path)
            .status()
            .map_err(input_error)?;
        if !status.success() {
            return Err((2, "editor", "Editor exited without completing.".into()));
        }
        let body = std::fs::read_to_string(&path).map_err(input_error)?;
        if body == original {
            return Ok(None);
        }
        let deps: Vec<_> = inputs.iter().map(|i| (i.key.as_str(), i.current)).collect();
        db.edit(key, base, Edit::Save { body, file: None }, &deps)
            .map(Some)
            .map_err(Failure::from)
    })();
    match result {
        Ok(_) => std::fs::remove_file(path).map_err(input_error)?,
        Err((code, kind, message)) => {
            return Err((
                code,
                kind,
                format!("{message} Working copy kept at {}", path.display()),
            ));
        }
    }
    result
}

pub fn start(dir: &Path) -> Result<(), Failure> {
    let mut db = Notes::open(dir)?;
    println!("BRN 2    ·    help for commands");
    home(&mut db)?;
    let mut undo: Option<(String, i64)> = None;
    loop {
        print!("\nbrn › ");
        io::stdout().flush().map_err(input_error)?;
        let mut line = String::new();
        if io::stdin().read_line(&mut line).map_err(input_error)? == 0 {
            break;
        }
        let line = line.trim();
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        let arg = arg.trim();
        if cmd == "quit" {
            break;
        }
        let result = execute(&mut db, dir, cmd, arg, &mut undo);
        if let Err((_, _, message)) = result {
            println!("{}", printable(&message));
        }
    }
    Ok(())
}

fn show_documents(result: crate::pdf::Processing) {
    for doc in result.documents {
        if doc["changed"] == true {
            println!(
                "PDF {} · {} pages",
                printable(doc["key"].as_str().unwrap()),
                doc["pages"]
            );
        }
    }
    for warning in result.warnings {
        println!("Warning: {}", printable(&warning));
    }
}

fn execute(
    db: &mut Notes,
    dir: &Path,
    cmd: &str,
    arg: &str,
    undo: &mut Option<(String, i64)>,
) -> Result<(), Failure> {
    match cmd {
        "home" => home(db)?,
        "help" => println!("{HELP}"),
        "undo" => {
            if let Some((key, base)) = undo.as_ref() {
                db.edit(key, *base, Edit::Restore(base - 1), &[])?;
                println!("Restored {}", printable(key));
                *undo = None;
            } else {
                println!("No previous revision to restore.");
            }
        }
        "" => {}
        _ if arg.is_empty() => println!("{HELP}"),
        "process" => show_documents(crate::pdf::process(db, arg)?),
        "inbox" => {
            let result = crate::inbox::sync(db, Path::new(arg))?;
            for (key, _) in result.imported {
                println!("Saved {}", printable(&key));
            }
            for (key, (_, _, message)) in result.failed {
                println!("Failed {}: {}", printable(&key), printable(&message));
            }
            show_documents(result.processing);
            println!("Unchanged: {}", result.unchanged);
        }
        "search" => {
            let hits = db.search(arg)?;
            if hits.is_empty() {
                println!("No matches.");
            }
            for (key, _) in hits {
                println!("  {}", printable(&key));
            }
        }
        "links" => {
            let links = db.links(arg, None)?;
            if links.is_empty() {
                println!("No links or backlinks.");
            }
            for link in links {
                use crate::notes::Relation::*;
                let direction = match link.relation {
                    Reply => "Reply",
                    InReplyTo => "In reply to",
                    Backlink => "From",
                    _ => "To  ",
                };
                let version = match link.revision {
                    0 => "missing".to_owned(),
                    r if r > link.current => format!("v{r} missing"),
                    r if r < link.current => format!("v{r} (current v{})", link.current),
                    r => format!("v{r}"),
                };
                println!("{direction} {} · {version}", printable(&link.key));
            }
        }
        "read" | "sources" => {
            let note = db.read(arg, None)?;
            if cmd == "read" {
                println!("{}", printable(&note.text));
            } else if let Some(file) = note.file {
                println!("{}", printable(&file));
            }
            for i in note.inputs {
                if !i.pages.is_empty() {
                    println!(
                        "Viewed {} · v{} pages {:?}",
                        printable(&i.key),
                        i.used,
                        i.pages
                    );
                }
                if i.used != i.current {
                    println!(
                        "Changed   {} · {} → {}",
                        printable(&i.key),
                        i.used,
                        i.current
                    );
                } else if i.stale {
                    println!("Review the sources of {}", printable(&i.key));
                } else if cmd == "sources" {
                    println!("{} · {}", printable(&i.key), i.used);
                }
            }
        }
        "edit" | "review" | "draft" | "import" => {
            let (key, extra) = if matches!(cmd, "draft" | "import") {
                let Some((key, value)) = arg.split_once(' ') else {
                    println!("{HELP}");
                    return Ok(());
                };
                (key, Some(value.trim()))
            } else {
                (arg, None)
            };
            let changed = if cmd == "import" {
                let (revision, changed, processing) =
                    crate::inbox::import(db, key, Path::new(extra.unwrap()))?;
                show_documents(processing);
                changed.then_some(revision)
            } else {
                edit(db, dir, key, cmd == "review", extra)?
            };
            if let Some(rev) = changed {
                println!("Saved {}", printable(key));
                *undo = (rev > 1).then(|| (key.to_owned(), rev));
            } else {
                println!("Unchanged.");
            }
        }
        _ => println!("Unknown command. Type help."),
    }
    Ok(())
}
