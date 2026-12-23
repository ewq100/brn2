mod notes;

use notes::{Edit, Notes};
use serde_json::{Value, json};
use std::{env, io, path::Path, process::ExitCode};

const HELP: &str = "BRN 2 • local note experiment

  brn2 --data-dir DIR search TEXT
  brn2 --data-dir DIR read KEY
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

fn run(args: &[String]) -> Result<Value, Failure> {
    let [flag, dir, command, key, rest @ ..] = args else {
        return Err(usage());
    };
    if flag != "--data-dir" || dir.is_empty() || key.trim().is_empty() {
        return Err(usage());
    }
    let open = || Notes::open(Path::new(dir)).map_err(storage);
    let mut inputs = Vec::new();
    let (base, edit) = match (command.as_str(), rest) {
        ("search", []) => {
            let matches: Vec<_> = open()?
                .search(key)
                .map_err(storage)?
                .into_iter()
                .map(|(key, revision)| json!({"key":key, "revision":revision}))
                .collect();
            return Ok(json!({"matches": matches}));
        }
        ("read", []) => {
            let note = open()?.read(key).map_err(storage)?;
            let mut result = json!({"key":key, "revision":note.revision, "text":note.text});
            if !note.stale_inputs.is_empty() {
                result["stale_inputs"] = note.stale_inputs.iter().map(|input| {
                    json!({"key":input.key, "used":input.used, "current":input.current})
                }).collect();
            }
            return Ok(result);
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
            let body = io::read_to_string(io::stdin()).map_err(|e| (2, "input", e.to_string()))?;
            (base, Edit::Save(body))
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
