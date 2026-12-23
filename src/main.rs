mod backup;
#[cfg(target_os = "macos")]
mod codex;
mod notes;
#[cfg(target_os = "macos")]
mod sandbox;
#[cfg(target_os = "macos")]
mod scope;
mod shell;

use notes::{Edit, Notes};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

const HELP: &str = "BRN 2 • local note experiment

  brn2 --data-dir DIR shell
  brn2 --data-dir DIR resume
  brn2 --data-dir DIR ask codex KEY...  (macOS, sends selected notes via Codex)
  brn2 --data-dir DIR import KEY FILE
  brn2 --data-dir DIR export KEY NEW_FILE [REV]
  brn2 --data-dir DIR backup DEST_DIR
  brn2 --data-dir DIR recover BACKUP_DIR
  brn2 --data-dir DIR search TEXT
  brn2 --data-dir DIR attention
  brn2 --data-dir DIR read KEY [REV]
  brn2 --data-dir DIR sources KEY [REV]
  brn2 --data-dir DIR save KEY BASE [--if-current INPUT REV]...
  brn2 --data-dir DIR restore KEY FROM BASE

Use an existing, disposable directory. BASE is the revision you read, or 0 for
a new note. Save reads UTF-8 text from stdin. Repeat --if-current for each
existing note the text depends on. Read reports stale_inputs if those notes
change. Restore copies the text and inputs of FROM into a new revision.
Read changed notes again before retrying. Search matches literal text in
current note keys and bodies, ignoring case.";

type Failure = (u8, &'static str, String);

fn usage() -> Failure {
    (2, "usage", HELP.to_owned())
}

fn revision(s: &str) -> Result<i64, Failure> {
    s.parse().ok().filter(|&n| n >= 0).ok_or_else(usage)
}

fn storage(err: notes::Error) -> Failure {
    match err {
        notes::Error::Missing => (4, "missing", "Note or revision does not exist.".into()),
        notes::Error::Stale(key) => (3, "stale", format!("Read {key:?} again before editing.")),
        notes::Error::Storage(e) => (1, "storage", e.to_string()),
    }
}

fn input_json(input: &notes::Input) -> Value {
    json!({"key":input.key, "used":input.used, "current":input.current})
}

fn attention(db: &Notes) -> Result<Value, Failure> {
    let list: Vec<_> = db
        .attention()
        .map_err(storage)?
        .into_iter()
        .map(|((key, revision), inputs)| {
            let changes: Vec<_> = inputs.iter().map(input_json).collect();
            json!({"key":key,"revision":revision,"stale_inputs":changes})
        })
        .collect();
    Ok(json!(list))
}

fn note_json(key: &str, note: notes::Note) -> Value {
    let mut result = json!({"key":key, "revision":note.revision, "text":note.text});
    let changed: Vec<_> = note
        .inputs
        .iter()
        .filter(|i| i.current > i.used)
        .map(input_json)
        .collect();
    if !changed.is_empty() {
        result["stale_inputs"] = json!(changed);
    }
    result
}

fn summary(items: Vec<(String, i64)>) -> Value {
    items
        .into_iter()
        .map(|(key, revision)| json!({"key":key, "revision":revision}))
        .collect()
}

fn input_error(e: io::Error) -> Failure {
    (2, "input", e.to_string())
}

fn import(db: &mut Notes, key: &str, file: &Path) -> Result<(i64, bool), Failure> {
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
    let body = std::fs::read_to_string(&path).map_err(input_error)?;
    if body.contains('\0') {
        return Err((2, "input", "Expected a UTF-8 text file.".into()));
    }
    let base = previous.as_ref().map_or(0, |n| n.revision);
    if previous.is_some_and(|n| n.text == body) {
        return Ok((base, false));
    }
    let edit = Edit::Save {
        body,
        file: Some(source.to_owned()),
    };
    let rev = db.edit(key, base, edit, &[]).map_err(storage)?;
    Ok((rev, true))
}

fn run(args: &[String]) -> Result<Value, Failure> {
    let [flag, dir, command, args @ ..] = args else {
        return Err(usage());
    };
    if flag != "--data-dir" || dir.is_empty() {
        return Err(usage());
    }
    let open = || Notes::open(Path::new(dir)).map_err(storage);
    match (command.as_str(), args) {
        #[cfg(target_os = "macos")]
        ("ask", [agent, keys @ ..]) if agent == "codex" && !keys.is_empty() => {
            let question = io::read_to_string(io::stdin()).map_err(input_error)?;
            if question.trim().is_empty() || keys.iter().any(|k| k.trim().is_empty()) {
                return Err(usage());
            }
            let mut scope = scope::Scope::default();
            let notes = open()?.snapshot(keys).map_err(storage)?;
            for (key, note) in keys.iter().zip(notes) {
                scope.add(note_json(key, note));
            }
            let prompt = format!("Selected note keys: {}\nQuestion: {question}", json!(keys));
            let mut result = codex::turn(Path::new(dir), &prompt, |tool, args| {
                Some(scope.call(tool, args))
            })
            .map_err(|e| (5, "agent", format!("Codex: {e}")))?
            .ok_or((5, "agent", "Codex interrupted".into()))?;
            result["opened"] = summary(scope.opened.into_iter().collect());
            return Ok(result);
        }
        ("attention", []) => return Ok(json!({"attention": attention(&open()?)?})),
        ("resume", []) => {
            let mut db = open()?;
            let brief = match db.read("brief", None) {
                Ok(note) => note_json("brief", note),
                Err(notes::Error::Missing) => Value::Null,
                Err(e) => return Err(storage(e)),
            };
            return Ok(
                json!({"brief":brief, "attention": attention(&db)?, "recent":summary(db.recent().map_err(storage)?)}),
            );
        }
        ("backup" | "recover", [other]) if !other.is_empty() => {
            let (src, dest) = if command == "backup" {
                (dir, other)
            } else {
                (other, dir)
            };
            backup::copy(Path::new(src), Path::new(dest))
                .map_err(|e| (1, "storage", e.to_string()))?;
            return Ok(json!({"directory":dest}));
        }
        _ => {}
    }
    let [key, rest @ ..] = args else {
        return Err(usage());
    };
    if key.trim().is_empty() {
        return Err(usage());
    }
    let mut inputs = Vec::new();
    let (base, edit) = match (command.as_str(), rest) {
        ("search", []) => {
            return Ok(json!({"matches":summary(open()?.search(key).map_err(storage)?)}));
        }
        ("import", [file]) => {
            let (revision, changed) = import(&mut open()?, key, Path::new(file))?;
            return Ok(json!({"key":key,"revision":revision,"changed":changed}));
        }
        ("export", [file, rest @ ..]) if rest.len() <= 1 && !file.is_empty() => {
            let at = rest.first().map(|s| revision(s)).transpose()?;
            let note = open()?.read(key, at).map_err(storage)?;
            let dir = Path::new(file)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let io_failure = |e: io::Error| (1, "storage", e.to_string());
            let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(io_failure)?;
            tmp.write_all(note.text.as_bytes()).map_err(io_failure)?;
            tmp.persist_noclobber(file)
                .map_err(|e| io_failure(e.error))?;
            return Ok(json!({"key":key,"revision":note.revision,"file":file}));
        }
        ("read" | "sources", [] | [_]) => {
            let at = rest.first().map(|s| revision(s)).transpose()?;
            let note = open()?.read(key, at).map_err(storage)?;
            if command == "sources" {
                let inputs: Vec<_> = note.inputs.iter().map(input_json).collect();
                return Ok(
                    json!({"key":key, "revision":note.revision, "inputs": inputs, "file":note.file}),
                );
            }
            return Ok(note_json(key, note));
        }
        ("save", [base, conditions @ ..]) => {
            let base = revision(base)?;
            for condition in conditions.chunks(3) {
                let [flag, input, rev] = condition else {
                    return Err(usage());
                };
                let observed = revision(rev)?;
                if flag != "--if-current" || input.trim().is_empty() || observed == 0 {
                    return Err(usage());
                }
                inputs.push((input.as_str(), observed));
            }
            let body = io::read_to_string(io::stdin()).map_err(input_error)?;
            (base, Edit::Save { body, file: None })
        }
        ("restore", [from, base]) => (revision(base)?, Edit::Restore(revision(from)?)),
        _ => return Err(usage()),
    };
    let revision = open()?.edit(key, base, edit, &inputs).map_err(storage)?;
    Ok(json!({"key":key,"revision":revision}))
}

fn main() -> ExitCode {
    let args: Result<Vec<_>, _> = env::args_os().skip(1).map(|s| s.into_string()).collect();
    let result = args.map_err(|_| usage()).and_then(|args| {
        if args == ["--help"] || args.is_empty() {
            println!("{HELP}");
            return Ok(None);
        }
        if let [flag, dir, cmd] = args.as_slice()
            && flag == "--data-dir"
            && !dir.is_empty()
            && cmd == "shell"
        {
            return shell::start(Path::new(dir)).map(|()| None);
        }
        run(&args).map(Some)
    });
    match result {
        Ok(Some(value)) => println!("{value}"),
        Ok(None) => (),
        Err((code, error, message)) => {
            eprintln!("{}", json!({"error":error,"message":message}));
            return ExitCode::from(code);
        }
    }
    ExitCode::SUCCESS
}
