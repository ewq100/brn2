mod agent;
mod backup;
#[cfg(target_os = "macos")]
mod conversation;
mod email;
mod inbox;
#[cfg(target_os = "macos")]
mod investigation;
#[cfg(target_os = "macos")]
mod kiro;
#[cfg(target_os = "macos")]
mod knowledge;
mod notes;
mod pdf;
mod setup;
mod shell;
mod tui;

#[cfg(target_os = "macos")]
use brn2::{codex, sandbox, scope};
use brn2::{references, search, text};
use notes::{Edit, Notes};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, IsTerminal, Write},
    path::Path,
    process::ExitCode,
};

const HELP: &str = "BRN 2 • personal knowledge in your terminal

Run brn2 to open your library. Use brn2 --data-dir DIR COMMAND for a separate one.
  brn2 init      create your library and Inbox
  brn2 doctor    check locations, agent CLIs and PDF tools without signing in
  brn2 --version
  brn2 tui [CAPTURE_DIR]
  brn2 shell
  brn2 resume
  brn2 changes [today | yesterday]
  brn2 changes mark TOKEN  (use the mark from a changes report)
  brn2 changes undo REVIEW_ID
  brn2 work [list | show KEY | history KEY]
  brn2 work add KEY STEP [--waiting NAME] [--by YYYY-MM-DD] [--document KEY]
  brn2 work edit KEY BASE STEP [same options as add]
  brn2 work done KEY BASE [--on DATE] [--version REV] [--evidence KEY REV] [--note TEXT]
  brn2 work reopen|cancel KEY BASE [REASON]
  brn2 agent [AGENT [--model ID] [--effort LEVEL] | AGENT --reset]
  brn2 project list | save NAME KEY... | forget NAME
  brn2 pin [KEY] | unpin KEY  (suggest notes for Library questions)
  brn2 memory [forget KEY BASE]  (list automatic memories or withdraw one, keeping history)
  brn2 chat AGENT [OPTIONS] [temporary | only KEY... | project NAME | resume ID]  (macOS, saved locally unless temporary)
  brn2 chats [ID]  (list or read saved conversations)
  brn2 chats search TEXT [ALSO...]  (match one saved question and its answer)
  brn2 keep ID TURN NAME  (save a cited answer as a new article, locally)
  brn2 apply ID TURN  (accept one reviewed edit or open task, turns start at 1)
  brn2 ask AGENT [OPTIONS] KEY...  (macOS, question from stdin)
  brn2 article AGENT [OPTIONS] KEY SOURCE...  (macOS, instructions from stdin)
  brn2 fact-check AGENT [OPTIONS] KEY [REV] [--trace]  (macOS, read only)
  brn2 inbox [CAPTURE_DIR]
  brn2 import KEY FILE  (text, EML or PDF)
  brn2 process [KEY]  (retry unfinished documents or one stored original)
  brn2 export KEY NEW_FILE [REV]
  brn2 original KEY NEW_FILE [REV]
  brn2 attachment KEY NUMBER NEW_FILE [REV]
  brn2 extract KEY NUMBER NEW_KEY
  brn2 page KEY NUMBER PAGE NEW_PNG [REV]
  brn2 render PDF_KEY PAGE NEW_PNG [REV]
  brn2 backup DEST_DIR
  brn2 recover BACKUP_DIR
  brn2 search [--past | --newest | --oldest | --on YYYY-MM-DD] TEXT [ALSO...]
  brn2 attention
  brn2 read KEY [REV]
  brn2 sources KEY [REV]
  brn2 links KEY [REV]  (follow references and list backlinks)
  brn2 used-by KEY  (current records relying on this source, including through summaries)
  brn2 save KEY BASE [--if-current INPUT REV]...
  brn2 restore KEY FROM BASE

Agents: codex or kiro. Override one turn with --model ID or --effort LEVEL.
Use -- before a key that looks like an option. PDF commands require Poppler on PATH.
BASE is the revision you read, or 0 for
a new note. Save reads UTF-8 text from stdin. Repeat --if-current for each
existing note the text depends on. Read reports stale_inputs if those notes
change. Restore copies the text and inputs of FROM into a new revision.
Read changed notes again before retrying. Search matches all the supplied
phrases in a current note's key or text, ignoring case. Use --past to
search earlier versions only.";

type Failure = (u8, &'static str, String);

fn usage() -> Failure {
    (2, "usage", HELP.to_owned())
}

fn revision(s: &str) -> Result<i64, Failure> {
    s.parse().ok().filter(|&n| n >= 0).ok_or_else(usage)
}

fn positive(number: &str) -> Result<usize, Failure> {
    number
        .parse()
        .ok()
        .filter(|n| *n > 0 && *n <= i32::MAX as usize)
        .ok_or_else(usage)
}

impl From<notes::Error> for Failure {
    fn from(err: notes::Error) -> Self {
        match err {
            notes::Error::ManagedWork => {
                (2, "input", "Use My work to change a tracked item.".into())
            }
            notes::Error::PinsFull => (
                2,
                "input",
                format!(
                    "All {} pins in use. Unpin a note or save without pinning.",
                    brn2::scope::READ_LIMIT
                ),
            ),
            notes::Error::CorruptOriginal => {
                (1, "storage", "Original file failed its checksum.".into())
            }
            notes::Error::Missing => (4, "missing", "Note or revision does not exist.".into()),
            #[cfg(target_os = "macos")]
            notes::Error::Withdrawn => (4, "withdrawn", "A selected revision uses a forgotten memory. Review it locally or choose other notes.".into()),
            notes::Error::MissingConversation => {
                (4, "missing", "Conversation does not exist.".into())
            }
            notes::Error::Stale(key) => (3, "stale", format!("Read {key:?} again before editing.")),
            notes::Error::Circular(source, target) => (
                2,
                "input",
                format!(
                    "{source:?} depends on {target:?}. Remove {source:?} from the selection or use an independent source."
                ),
            ),
            notes::Error::Storage(e) => (1, "storage", e.to_string()),
        }
    }
}

fn input_json(input: &notes::Input) -> Value {
    let mut result = json!({"key":input.key, "used":input.used, "current":input.current});
    if !input.pages.is_empty() {
        result["pages"] = json!(input.pages);
    }
    if input.stale && input.used == input.current {
        result["stale_source"] = json!(true);
    }
    result
}

fn attention(db: &Notes) -> Result<Value, Failure> {
    let mut result = json!({});
    result["attention"] = db
        .attention()?
        .into_iter()
        .map(|row| {
            let mut item = json!({"key":row.key,"revision":row.revision});
            item["stale_inputs"] = row.inputs.iter().map(input_json).collect();
            if let Some(first) = row.review_first {
                item["review_first"] = Value::String(first);
            }
            item
        })
        .collect();
    Ok(result)
}

fn note_json(key: &str, note: notes::Note) -> Value {
    let mut result = json!({"key":key, "revision":note.revision});
    result["text"] = Value::String(note.text);
    if let Some(status) = note.work_status {
        result["work_status"] = json!(status);
    }
    if let Some(pdf) = note.pdf {
        result["pdf"] = json!({"attachment":pdf.attachment,"pages":pdf.pages});
    }
    let changed: Vec<_> = note
        .inputs
        .iter()
        .filter(|i| i.stale)
        .map(input_json)
        .collect();
    if !changed.is_empty() {
        result["stale_inputs"] = Value::Array(changed);
    }
    result
}

fn summary(items: impl IntoIterator<Item = (String, i64)>) -> Value {
    items
        .into_iter()
        .map(|(key, revision)| json!({"key":key, "revision":revision}))
        .collect()
}

fn input_error(e: io::Error) -> Failure {
    (2, "input", e.to_string())
}

fn run(dir: &Path, command: &str, args: &[String]) -> Result<Value, Failure> {
    let open = || Notes::open(dir);
    match (command, args) {
        ("memory", []) => return Ok(json!({"items":open()?.memories()?})),
        ("memory", [op, key, base]) if op == "forget" => {
            let revision = open()?.forget_memory(key, revision(base)?)?;
            return Ok(json!({"key":key, "revision":revision, "history_kept":true}));
        }
        ("pin", []) | ("pin" | "unpin", [_]) => {
            let mut db = open()?;
            if let [key] = args {
                db.set_pin(key, command == "pin")?;
            }
            return Ok(json!({"pins":db.pins()?}));
        }
        ("project", [op]) if op == "list" => {
            return Ok(json!({"projects":open()?.projects()?}));
        }
        ("project", [op, name, keys @ ..]) if op == "save" => {
            return Ok(json!(open()?.save_project(name, keys.to_vec())?));
        }
        ("project", [op, name]) if op == "forget" => {
            open()?.forget_project(name)?;
            return Ok(json!({"forgot":name}));
        }
        ("chats", []) => {
            let chats = open()?
                .recall(&[], None)?
                .into_iter()
                .map(|hit| json!({"id":hit.id,"title":hit.preview}))
                .collect::<Vec<_>>();
            return Ok(json!({"conversations":chats}));
        }
        #[cfg(target_os = "macos")]
        ("keep", [id, turn, name]) => {
            let mut db = open()?;
            let exchange = db
                .exchange(revision(id)?, positive(turn)? - 1, None)?
                .ok_or((4, "missing", "Answer does not exist.".into()))?;
            return knowledge::keep(&mut db, name, &exchange, &exchange.answer);
        }
        ("apply", [id, turn]) => {
            let mut db = open()?;
            let mut chat = db.conversation(revision(id)?)?;
            let index = positive(turn)? - 1;
            if let Some(draft) = chat.turns.get(index).and_then(|t| t.task.as_ref()) {
                let work = draft.to_work(chat.id, index);
                let key = db.next_work_key()?;
                let observed = work.document.as_ref().and_then(|name| {
                    chat.turns[index]
                        .opened
                        .iter()
                        .find(|s| &s.key == name)
                        .map(|s| s.revision)
                });
                return Ok(json!(db.record_work(&key, 0, &work, observed)?));
            }
            let proposal = chat.proposal(index)?.clone();
            let revision = db.apply_passage(&mut chat, &proposal, Some(index))?;
            return Ok(json!({"key":proposal.key,"revision":revision}));
        }
        #[cfg(target_os = "macos")]
        ("chat", _) => return conversation::run(dir, args),
        ("agent", _) => return agent::Agent::configure(&open()?, args),
        #[cfg(target_os = "macos")]
        ("ask" | "article" | "fact-check", _) => {
            let (agent, keys) = agent::Agent::parse(&open()?, args)?;
            let [key, sources @ ..] = keys else {
                return Err(usage());
            };
            if command == "fact-check" {
                let trace = sources.last().is_some_and(|s| s == "--trace");
                let sources = &sources[..sources.len() - usize::from(trace)];
                let at = match sources {
                    [] => None,
                    [rev] => Some(revision(rev)?),
                    _ => return Err(usage()),
                };
                return knowledge::fact_check(dir, &agent, key, at, trace, &Default::default());
            }
            if command == "article" && sources.is_empty() {
                return Err(usage());
            }
            let question = io::read_to_string(io::stdin()).map_err(input_error)?;
            return if command == "ask" {
                investigation::run(
                    dir,
                    &agent,
                    investigation::Request::Current(keys),
                    &question,
                    &Default::default(),
                )
            } else {
                knowledge::article(dir, &agent, key, sources, &question)
            };
        }
        ("process", []) => {
            return Ok(
                pdf::unfinished(&mut open()?, &std::sync::atomic::AtomicBool::new(false))?
                    .report(json!({})),
            );
        }
        ("changes", _) => return notes::catchup::run(&mut open()?, args),
        ("work", _) => return notes::work::run(&mut open()?, args),
        ("attention", []) => return attention(&open()?),
        ("resume", []) => {
            let mut db = open()?;
            let brief = match db.read("brief", None) {
                Ok(note) => note_json("brief", note),
                Err(notes::Error::Missing) => Value::Null,
                Err(e) => return Err(e.into()),
            };
            let mut result = attention(&db)?;
            result["brief"] = brief;
            result["recent"] = summary(db.recent()?);
            let work = db.work_list()?;
            if !work.is_empty() {
                result["work"] = notes::work::summary(&work);
            }
            return Ok(result);
        }
        ("backup" | "recover", [other]) if !other.is_empty() => {
            let other = Path::new(other);
            let (src, dest) = if command == "backup" {
                (dir, other)
            } else {
                (other, dir)
            };
            backup::copy(src, dest, command == "recover")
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
    let (base, edit) = match (command, rest) {
        ("inbox", []) => {
            let batch = inbox::sync(&mut open()?, Path::new(key))?;
            let failed: Vec<_> = batch
                .failed
                .into_iter()
                .map(
                    |(key, (_, error, message))| json!({"key":key,"error":error,"message":message}),
                )
                .collect();
            let mut result = json!({"imported":summary(batch.imported),"unchanged":batch.unchanged,"failed":failed});
            if !failed.is_empty() {
                result["error"] = json!("inbox");
                result["message"] =
                    json!("Some captures failed. Correct them and run inbox again.");
            }
            return Ok(batch.processing.report(result));
        }
        ("import", [file]) => {
            let (revision, changed, processing) =
                inbox::import(&mut open()?, key, Path::new(file))?;
            return Ok(processing.report(json!({"key":key,"revision":revision,"changed":changed})));
        }
        ("process", []) => {
            return Ok(pdf::process(&mut open()?, key)?.report(json!({"key":key})));
        }
        ("extract", [number, target]) if !target.trim().is_empty() => {
            return pdf::extract(&mut open()?, key, positive(number)?, target);
        }
        ("export" | "original" | "attachment" | "page" | "render", args) => {
            let (number, page, args) = match (command, args) {
                ("page", [n, p, rest @ ..]) => (Some(positive(n)?), Some(positive(p)?), rest),
                ("render", [p, rest @ ..]) => (None, Some(positive(p)?), rest),
                ("attachment", [n, rest @ ..]) => (Some(positive(n)?), None, rest),
                ("export" | "original", args) => (None, None, args),
                _ => return Err(usage()),
            };
            let [file, rest @ ..] = args else {
                return Err(usage());
            };
            if rest.len() > 1 || file.is_empty() {
                return Err(usage());
            }
            let at = rest.first().map(|s| revision(s)).transpose()?;
            let mut db = open()?;
            let note = db.read(key, at)?;
            let cancel = std::sync::atomic::AtomicBool::new(false);
            let data = if command == "export" {
                note.text.into_bytes()
            } else if command == "original" && note.pdf.is_some() {
                pdf::document(&mut db, &note)?
            } else if let (None, Some(page)) = (number, page) {
                pdf::render(&mut db, &note, page, &cancel)?
            } else {
                let hash =
                    note.hash
                        .ok_or((4, "missing", "No original file at this revision.".into()))?;
                let raw = db.original(hash)?;
                match (number, page) {
                    (Some(n), Some(p)) => pdf::page(&email::attachment(&raw, n)?, p, &cancel)?,
                    (Some(n), None) => email::attachment(&raw, n)?,
                    _ => raw,
                }
            };
            let dir = Path::new(file)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let io_failure = |e: io::Error| (1, "storage", e.to_string());
            let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(io_failure)?;
            tmp.write_all(&data).map_err(io_failure)?;
            tmp.persist_noclobber(file)
                .map_err(|e| io_failure(e.error))?;
            return Ok(json!({"key":key,"revision":note.revision,"file":file}));
        }
        ("used-by", []) => {
            let (revision, used_by) = open()?.used_by(key)?;
            return Ok(json!({"key":key, "revision":revision, "used_by":used_by}));
        }
        ("links", [] | [_]) => {
            let at = rest.first().map(|s| revision(s)).transpose()?;
            let mut result = json!({"key":key,"links":[],"backlinks":[]});
            for link in open()?.links(key, at)? {
                use notes::Relation::*;
                let mut row = json!({"key":link.key,"revision":link.revision});
                let field = match link.relation {
                    Backlink => "backlinks",
                    Reply => "replies",
                    InReplyTo => "in_reply_to",
                    _ => {
                        row["current"] = json!(link.current);
                        "links"
                    }
                };
                if let Some(rows) = result[field].as_array_mut() {
                    rows.push(row);
                } else {
                    result[field] = json!([row]);
                }
            }
            return Ok(result);
        }
        ("read" | "sources", [] | [_]) => {
            let at = rest.first().map(|s| revision(s)).transpose()?;
            let mut db = open()?;
            let note = db.read(key, at)?;
            if command == "sources" {
                let mut sources = json!({"key":key, "revision":note.revision, "file":note.file, "recorded_at":note.recorded_at});
                sources["inputs"] = note.inputs.iter().map(input_json).collect();
                if !note.newer_sources.is_empty() {
                    sources["newer_sources"] = note.newer_sources.iter().map(input_json).collect();
                }
                if note.is_article {
                    sources["provenance"] = json!(note.provenance);
                    if !note.citation_issues.is_empty() {
                        sources["citation_issues"] = json!(note.citation_issues);
                    }
                }
                if !note.later_replies.is_empty() {
                    sources["later_replies"] = json!(note.later_replies);
                }
                if let Some(change) = note.change {
                    sources["change"] = json!(change);
                }
                return Ok(sources);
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
    let revision = open()?.edit(key, base, edit, &inputs)?;
    Ok(json!({"key":key,"revision":revision}))
}

// Stream large results straight from their typed records. A short-lived
// reader such as head may close its pipe as soon as it has enough.
fn line(write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> Result<ExitCode, Failure> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let result = write(&mut out)
        .and_then(|_| writeln!(out))
        .and_then(|_| out.flush());
    if let Err(e) = result
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        return Err((1, "output", e.to_string()));
    }
    Ok(ExitCode::SUCCESS)
}

fn emit(value: impl serde::Serialize) -> Result<ExitCode, Failure> {
    line(|out| serde_json::to_writer(out, &value).map_err(Into::into))
}

#[derive(serde::Serialize)]
struct Matches<T> {
    matches: Vec<T>,
}

fn find(db: &Notes, args: &[String]) -> Result<ExitCode, Failure> {
    use search::Order::*;
    let (flag, rest) = args.split_first().ok_or_else(usage)?;
    if args.iter().any(|q| q.trim().is_empty()) {
        return Err(usage());
    }
    let (terms, order, day) = match flag.as_str() {
        "--past" if !rest.is_empty() => {
            return emit(Matches {
                matches: db.past_versions(rest)?,
            });
        }
        "--past" => return Err(usage()),
        "--newest" => (rest, Newest, None),
        "--oldest" => (rest, Oldest, None),
        "--on" => {
            let (day, terms) = rest.split_first().ok_or_else(usage)?;
            (terms, Relevance, Some(day.as_str()))
        }
        "--" => (rest, Relevance, None),
        _ => (args, Relevance, None),
    };
    if terms.is_empty() {
        return Err(usage());
    }
    if let Some(day) = day {
        db.check_date(day)?;
    }
    let matches = db
        .search_by(terms, order, day)?
        .into_iter()
        .map(|(key, revision)| notes::Source { key, revision })
        .collect();
    emit(Matches { matches })
}

fn show_chat(chat: notes::Conversation) -> Result<ExitCode, Failure> {
    #[derive(serde::Serialize)]
    struct History<'a> {
        conversation: Option<i64>,
        last_change: Option<notes::Change>,
        project: Option<&'a str>,
        selection: Option<&'a [String]>,
        turns: Vec<notes::Exchange>,
    }
    emit(History {
        conversation: chat.id,
        last_change: chat.last_change,
        project: chat.scope.project_name(),
        selection: chat.scope.keys(),
        turns: chat.turns,
    })
}

fn dispatch(args: &[String]) -> Result<ExitCode, Failure> {
    let terminal = io::stdin().is_terminal() && io::stdout().is_terminal();
    if args == ["--help"] || (args.is_empty() && !terminal) {
        return line(|w| write!(w, "{HELP}"));
    }
    if args == ["--version"] {
        return line(|w| write!(w, "brn2 {}", env!("CARGO_PKG_VERSION")));
    }
    let (dir, args, explicit) = match args {
        [flag, dir, rest @ ..] if flag == "--data-dir" && !dir.trim().is_empty() => {
            (Path::new(dir).to_owned(), rest, true)
        }
        [flag, ..] if flag.starts_with('-') => return Err(usage()),
        _ => (setup::home()?, args, false),
    };
    let (command, args) = args
        .split_first()
        .map_or(("tui", &[][..]), |(c, a)| (c.as_str(), a));
    match (command, args) {
        ("doctor", []) => return emit(setup::doctor(&dir)),
        ("init", []) => return emit(setup::init(&dir)?),
        ("tui", [] | [_]) => {
            if terminal {
                setup::init(&dir)?;
            }
            return tui::start(&dir, args.first().map(Path::new)).map(|()| ExitCode::SUCCESS);
        }
        ("shell", []) if explicit || dir.join("brn2.sqlite3").is_file() => {
            return shell::start(&dir).map(|()| ExitCode::SUCCESS);
        }
        _ => {}
    }
    let creating = command == "recover"
        || (explicit
            && (matches!(command, "import" | "save" | "inbox")
                || (command == "work" && args.first().is_some_and(|s| s == "add"))));
    if !creating && !dir.join("brn2.sqlite3").is_file() {
        return Err((
            4,
            "missing",
            format!(
                "No BRN library at {}. Check the directory or run init.",
                dir.display()
            ),
        ));
    }
    let value = match (command, args) {
        ("chats", [id]) => return show_chat(Notes::open(&dir)?.conversation(revision(id)?)?),
        ("chats", [search, terms @ ..])
            if search == "search"
                && !terms.is_empty()
                && terms.iter().all(|s| !s.trim().is_empty()) =>
        {
            return emit(Matches {
                matches: Notes::open(&dir)?.recall(terms, None)?,
            });
        }
        ("search", _) => return find(&Notes::open(&dir)?, args),
        ("inbox", []) => run(
            &dir,
            command,
            &[dir.join("Inbox").to_string_lossy().into_owned()],
        )?,
        _ => run(&dir, command, args)?,
    };
    if value["error"] == "inbox" {
        eprintln!("{value}");
        return Ok(ExitCode::from(2));
    }
    emit(value)
}

fn main() -> ExitCode {
    let args: Result<Vec<_>, _> = env::args_os().skip(1).map(|s| s.into_string()).collect();
    match args.map_err(|_| usage()).and_then(|args| dispatch(&args)) {
        Ok(status) => status,
        Err((code, error, message)) => {
            eprintln!("{}", json!({"error":error,"message":message}));
            ExitCode::from(code)
        }
    }
}
