//! Generate one article. Only BRN can pick the target, base revision and dependencies.
use crate::{Failure, Notes, investigation, notes, usage};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const WRITING_SKILL: &str = include_str!("knowledge/article.md");
mod check;
pub use check::fact_check;

fn invalid(message: &str) -> Failure {
    (5, "agent", format!("{message} No article saved."))
}

fn validate(
    db: &Notes,
    mut body: &str,
    inputs: &[(&str, i64)],
    pages: &[(String, u32)],
) -> Result<(), Failure> {
    if !body.starts_with("# ")
        || !body
            .split_once('\n')
            .is_some_and(|(_, text)| !text.trim().is_empty())
        || body.contains('\0')
    {
        return Err(invalid(
            "Expected a Markdown article starting with a title.",
        ));
    }
    let expected: BTreeMap<_, _> = inputs
        .iter()
        .map(|&(k, r)| (format!("{k}@{r}"), (k, r)))
        .collect();
    let mut cited = BTreeSet::new();
    let mismatch = || invalid("Citations must match the opened source revisions.");
    // Adjacent citations may support a claim together. A citation in a
    // different sentence cannot establish this date.
    'claims: while let Some((before, mut tail)) = body.split_once("[[") {
        let mut refs = vec![];
        loop {
            let (reference, after) = tail
                .split_once("]]")
                .ok_or_else(|| invalid("Incomplete citation."))?;
            if !expected.contains_key(reference) {
                return Err(mismatch());
            }
            cited.insert(reference);
            refs.push(reference);
            body = after;
            let Some(next) = after
                .trim_start_matches([' ', ',', '\t'])
                .strip_prefix("[[")
            else {
                break;
            };
            tail = next;
        }
        let clause = before
            .trim_end()
            .trim_end_matches('.')
            .rsplit(['.', ';', '\n'])
            .next()
            .unwrap_or_default();
        let rest = body.trim_start_matches([' ', '\t']);
        if (rest.is_empty() || rest.starts_with(['.', ';', '\n']))
            && let Some(DateStatement::Confirmed(day, month)) = stated_date(clause)
        {
            for &reference in &refs {
                let (key, revision) = expected[reference];
                // A rendered PDF page may establish facts missing from its text.
                if pages.iter().any(|(source, _)| source == key)
                    || !conflicts(&db.text_at(key, revision)?, day, month)
                {
                    continue 'claims;
                }
            }
            return Err(invalid(&format!(
                "Check {day} {month} against {}. The cited dates do not confirm it. Separate requested and confirmed dates.",
                refs.join(", ")
            )));
        }
    }
    if expected.len() != cited.len() {
        return Err(mismatch());
    }
    Ok(())
}

// Compare only standalone English day/month statements. A question, a
// calculation or a narrative that mentions several dates is not a field.
enum DateStatement {
    Confirmed(u8, &'static str),
    Provisional(u8, &'static str),
}

fn stated_date(clause: &str) -> Option<DateStatement> {
    if !clause.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let clean = clause.replace(['*', ':'], " ").to_ascii_lowercase();
    let words: Vec<_> = clean
        .trim_start_matches([' ', '-', '•'])
        .split_whitespace()
        .collect();
    let [lead @ .., first, last] = words.as_slice() else {
        return None;
    };
    let (day, month) = first
        .parse::<u8>()
        .map(|n| (n, last))
        .or_else(|_| last.parse::<u8>().map(|n| (n, first)))
        .ok()?;
    const MONTHS: &str =
        "January February March April May June July August September October November December";
    let month = MONTHS
        .split_whitespace()
        .find(|m| m.eq_ignore_ascii_case(month))?;
    if !(1..=31).contains(&day) {
        return None;
    }
    match lead.strip_suffix(&["for"]).unwrap_or(lead) {
        ["confirmed"]
        | ["confirmed", "date" | "delivery"]
        | ["delivery", "confirmed"]
        | ["delivery", "is", "confirmed"]
        | ["i" | "we", "confirm"]
        | ["corrected", "date" | "commitment"] => Some(DateStatement::Confirmed(day, month)),
        ["requested" | "unconfirmed" | "tentative" | "proposed"]
        | ["not", "confirmed"]
        | ["requested", "date" | "delivery"]
        | ["we" | "i", "request"]
        | ["we" | "i", "request", "delivery"]
        | ["we" | "i", "request", "delivery", "on"] => Some(DateStatement::Provisional(day, month)),
        _ => None,
    }
}

fn conflicts(text: &str, day: u8, month: &str) -> bool {
    let mut conflict = false;
    for clause in text.split(['.', ';', '\n']) {
        match stated_date(clause) {
            Some(DateStatement::Confirmed(d, m)) if (d, m) == (day, month) => return false,
            Some(DateStatement::Confirmed(..)) => conflict = true,
            Some(DateStatement::Provisional(d, m)) => conflict |= (d, m) == (day, month),
            // A correction in other wording may establish the date. Don't
            // infer disagreement from an unfamiliar source format alone.
            None if clause
                .split(|c: char| !c.is_ascii_digit())
                .any(|n| n.parse() == Ok(day))
                && clause
                    .split(|c: char| !c.is_alphabetic())
                    .any(|w| w.eq_ignore_ascii_case(month)) =>
            {
                return false;
            }
            None => {}
        }
    }
    conflict
}

pub fn article(
    dir: &Path,
    agent: &crate::agent::Agent,
    key: &str,
    sources: &[String],
    instruction: &str,
) -> Result<Value, Failure> {
    let mut db = Notes::open(dir)?;
    let (article, evidence) = Article::prepare(&mut db, key, sources, instruction, None)?;
    let result = investigation::run(
        dir,
        agent,
        investigation::Request::Article(sources, evidence),
        &article.prompt(instruction),
        &Default::default(),
    )?;
    article.save(&mut db, result)
}

// Keep only the owner's chosen wording and the evidence it cites. A chat
// can be temporary. Its question, other turns and search scope stay out.
pub fn keep(
    db: &mut Notes,
    name: &str,
    turn: &notes::Exchange,
    text: &str,
) -> Result<Value, Failure> {
    let key = name.trim();
    let text = text.trim();
    if key.is_empty()
        || key.contains(['\n', '\r', '\0'])
        || key.contains("[[")
        || key.contains("]]")
    {
        return Err((2, "input", "Give the article a name on line one.".into()));
    }
    let mut keys = BTreeSet::new();
    for (name, revision) in crate::references::in_text(text) {
        if !turn
            .sources()
            .any(|s| s.key == name && Some(s.revision) == revision)
        {
            return Err((
                2,
                "input",
                format!("Check {name}. Cite only revisions opened for this answer."),
            ));
        }
        keys.insert(name);
    }
    if keys.is_empty() {
        return Err((
            2,
            "input",
            "Keep at least one citation to an opened source.".into(),
        ));
    }
    let pages: Vec<_> = turn
        .pages
        .iter()
        .filter(|p| p["key"].as_str().is_some_and(|k| keys.contains(k)))
        .collect();
    let meta = turn.generation.as_ref().unwrap_or(&Value::Null);
    let mut details = json!({
        "origin":"conversation", "app_version":env!("CARGO_PKG_VERSION"),
        "build_revision":env!("BRN_BUILD_REVISION"), "answer_build_revision":meta["build_revision"],
        "answer_app_version":meta["app_version"], "instructions_version":meta["instructions_version"],
        "route":meta["route"],"agent":turn.agent,"model":turn.model,"effort":turn.effort,
        "edited_by_owner":text != turn.answer.trim()
    });
    if let Some(parts) = meta["parts"].as_array() {
        details["parts"] = parts
            .iter()
            .filter(|v| v["key"].as_str().is_some_and(|k| keys.contains(k)))
            .cloned()
            .collect();
    }
    let body = if text.starts_with("# ") {
        text.to_owned()
    } else {
        format!("# {key}\n\n{text}")
    };
    let article = Article {
        key: key.to_owned(),
        through: turn.through,
        base: 0,
        previous: String::new(),
        sources: keys.into_iter().map(str::to_owned).collect(),
    };
    let saved = article
        .save(
            db,
            json!({"answer":body,"opened":turn.opened,"pages":pages,"provenance":details,"comparison":turn.comparison}),
        )
        .map_err(|e| {
            if e.0 != 3 {
                e
            } else if db.read(key, None).is_ok() {
                (3, "stale", "Name taken. Choose a new article name.".into())
            } else {
                (
                    3,
                    "stale",
                    format!("Evidence changed. {} Ask again before saving.", e.2),
                )
            }
        })?;
    Ok(json!({"key":key, "revision":saved["revision"]}))
}

// A terminal turn only performs reads in the worker thread. The UI applies the
// result after checking for Stop, with the same guarded save as the CLI.
pub struct Article {
    key: String,
    through: Option<i64>,
    base: i64,
    previous: String,
    sources: Vec<String>,
}

// Only a checked reply can become a proposal. Keep the exact base and
// evidence intact while the owner compares it to the saved article.
pub struct Update {
    pub key: String,
    pub base: i64,
    pub previous: String,
    pub body: String,
    sources: Vec<(String, i64)>,
    pages: Vec<(String, u32)>,
    details: Value,
}

impl Update {
    // A person can approve revised citations after comparing the source text.
    // A text diff cannot confirm a new image or rewrite quoted history.
    pub fn can_keep_wording(article: &notes::Note) -> bool {
        article.is_article
            && article.comparison.is_none()
            && article.inputs.iter().any(|i| i.used != i.current)
            && article
                .inputs
                .iter()
                .all(|i| !i.stale || (i.used != i.current && i.pages.is_empty()))
    }

    pub fn keep_wording(db: &Notes, key: &str, article: &notes::Note) -> Result<Self, Failure> {
        if !Self::can_keep_wording(article) {
            return Err((2, "input", "Review the evidence with a new preview.".into()));
        }
        let mut body = article.text.clone();
        let mut inputs = Vec::new();
        let mut pages = Vec::new();
        for i in &article.inputs {
            if i.used != i.current {
                body = body.replace(
                    &format!("[[{}@{}]]", i.key, i.used),
                    &format!("[[{}@{}]]", i.key, i.current),
                );
            }
            inputs.push((i.key.as_str(), i.current));
            pages.extend(i.pages.iter().map(|&page| (i.key.clone(), page)));
        }
        validate(db, &body, &inputs, &pages)?;
        Ok(Self {
            key: key.into(),
            base: article.revision,
            previous: article.text.clone(),
            body,
            sources: inputs.into_iter().map(|(k, r)| (k.to_owned(), r)).collect(),
            pages,
            details: json!({
                "origin":"owner_review", "app_version":env!("CARGO_PKG_VERSION"),
                "build_revision":env!("BRN_BUILD_REVISION"),
                "previous_revision":article.revision, "evidence_through":db.last_save()?
            }),
        })
    }

    pub fn apply(self, db: &mut Notes) -> Result<i64, Failure> {
        let inputs = self
            .sources
            .iter()
            .map(|(k, r)| (k.as_str(), *r))
            .collect::<Vec<_>>();
        db.save_article(
            &self.key,
            self.base,
            self.body,
            &inputs,
            self.pages,
            &self.details,
        )
        .map_err(Failure::from)
    }
}

impl Article {
    pub fn base(&self) -> i64 {
        self.base
    }

    // Send the checked text. A second read could send a concurrent owner edit.
    pub fn prompt(&self, instruction: &str) -> String {
        format!(
            "\nPrevious article (context only): {}\nOwner request: {instruction}",
            json!(self.previous)
        )
    }

    pub fn prepare(
        db: &mut Notes,
        key: &str,
        sources: &[String],
        instruction: &str,
        preview_base: Option<i64>,
    ) -> Result<(Self, crate::scope::Scope), Failure> {
        if key.trim().is_empty()
            || instruction.trim().is_empty()
            || sources.is_empty()
            || sources.iter().any(|k| {
                k == key
                    || k.trim().is_empty()
                    || k.contains("[[")
                    || k.contains("]]")
                    || k.contains(['\n', '\r'])
            })
        {
            return Err(usage());
        }
        let (base, previous, comparison) = match db.read(key, None) {
            Ok(note) => {
                if !note.is_article {
                    return Err((
                        3,
                        "stale",
                        "This note has owner edits or imported text. Choose a new key.".into(),
                    ));
                }
                // Only an explicit preview of this revision can replace evidence.
                // Direct writes still require every previous source.
                if preview_base.is_none() && note.inputs.iter().any(|i| !sources.contains(&i.key)) {
                    return Err((
                        2,
                        "input",
                        "Select every prior source. See Sources for the list.".into(),
                    ));
                }
                (note.revision, note.text, note.comparison)
            }
            Err(notes::Error::Missing) => (0, String::new(), None),
            Err(e) => return Err(e.into()),
        };

        if preview_base.is_some_and(|rev| rev != base) {
            return Err(notes::Error::Stale(key.to_owned()).into());
        }
        // Avoid spending a turn on a source that already needs review.
        let through = db.last_save()?;
        let mut evidence = db.snapshot(sources)?;
        evidence.comparison =
            comparison.filter(|q| q.key().is_some_and(|k| evidence.revision(k).is_some()));
        for source in sources {
            if base > 0 {
                db.check_independent(
                    key,
                    source,
                    evidence.revision(source).ok_or(notes::Error::Missing)?,
                )?;
            }
            if evidence.stale(source) {
                return Err((
                    3,
                    "stale",
                    format!("Update the sources of {source:?} before writing an article."),
                ));
            }
        }
        Ok((
            Self {
                key: key.to_owned(),
                through: Some(through),
                base,
                previous,
                sources: sources.to_vec(),
            },
            evidence,
        ))
    }

    pub fn save(self, db: &mut Notes, mut result: Value) -> Result<Value, Failure> {
        if let Some(update) = self.review(db, &mut result)? {
            result["key"] = json!(update.key);
            result["revision"] = json!(update.apply(db)?);
            result["changed"] = json!(true);
        }
        Ok(result)
    }

    pub fn review(self, db: &mut Notes, result: &mut Value) -> Result<Option<Update>, Failure> {
        let Self {
            key,
            through,
            base,
            previous,
            sources,
            ..
        } = self;
        let body = result["answer"].as_str().unwrap_or_default().trim();
        // Only the local investigation log can establish what the model saw.
        let mut inputs = Vec::new();
        for source in &sources {
            let observed = result["opened"]
                .as_array()
                .and_then(|items| items.iter().find(|i| i["key"] == *source))
                .and_then(|i| i["revision"].as_i64())
                .ok_or_else(|| invalid("Some selected sources were not opened."))?;
            inputs.push((source.as_str(), observed));
        }
        // A review can confirm the saved text after reading extra evidence.
        // Only a new revision needs to cite the proposed set of inputs.
        if body != "UNCHANGED" && (base == 0 || previous != body) {
            let mut pages = Vec::new();
            for p in result["pages"].as_array().into_iter().flatten() {
                let Some((source, _)) = inputs
                    .iter()
                    .find(|(k, r)| p["key"] == *k && p["revision"] == *r)
                else {
                    return Err(invalid("Page source was not opened."));
                };
                let page = p["page"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| invalid("Invalid page reference."))?;
                pages.push((source.to_string(), page));
            }
            // A cited comparison preserves the historical lines. Only the
            // separately opened source is a live dependency for future changes.
            let quote: Option<notes::Quote> =
                serde_json::from_value(result["comparison"].clone()).ok();
            let mut cited = inputs.clone();
            if let Some(q) = &quote {
                cited.extend(q.historical_citations(body, &inputs));
            }
            validate(db, body, &cited, &pages)?;
            let uses_quote = cited.len() > inputs.len();
            let body = body.to_owned();
            let details = result
                .get_mut("provenance")
                .filter(|p| p.is_object())
                .ok_or_else(|| invalid("Missing writing details."))?;
            details["written_revision"] = json!(base.saturating_add(1));
            if let Some(through) = through {
                details["evidence_through"] = json!(through);
            }
            if uses_quote {
                details["comparison"] = json!(quote);
            }
            return Ok(Some(Update {
                key,
                base,
                previous,
                body,
                sources: inputs.into_iter().map(|(k, r)| (k.to_owned(), r)).collect(),
                pages,
                details: details.clone(),
            }));
        }
        // No write means no transaction checked the target or its dependencies.
        // Report the saved article's actual state, even after a late edit.
        // This turn reviewed the article. Its metrics belong to the response
        // while the saved revision keeps its original writing details.
        if let Some(meta) = result.as_object_mut().unwrap().remove("provenance") {
            result["generation"] = json!({
                "brn_input_bytes":meta["brn_input_bytes"],
                "instructions_version":meta["instructions_version"],
                "skill":{"version":meta["skill"]["version"]}
            });
        }
        let inputs = match db.read(&key, None) {
            Ok(note) if note.revision == base => note.inputs,
            Ok(_) => return Err(Failure::from(notes::Error::Stale(key))),
            Err(notes::Error::Missing) if base == 0 => {
                return Err(invalid(
                    "UNCHANGED requires an existing article. Ask for a new article with citations.",
                ));
            }
            Err(e) => return Err(e.into()),
        };
        if inputs.iter().any(|i| !sources.contains(&i.key)) {
            return Err(invalid(
                "The article still cites removed sources. Request a rewrite.",
            ));
        }
        let stale: Vec<_> = inputs
            .iter()
            .filter(|i| i.stale)
            .map(|i| format!("{}@{}", i.key, i.used))
            .collect();
        if !stale.is_empty() {
            let warning = format!(
                "Article still needs review. Recheck {} and refresh the citations.",
                stale.join(", ")
            );
            if let Some(warnings) = result["warnings"].as_array_mut() {
                warnings.push(json!(warning));
            } else {
                result["warnings"] = json!([warning]);
            }
        }
        result["key"] = json!(key);
        result["revision"] = json!(base);
        result["changed"] = json!(false);
        Ok(None)
    }
}

#[test]
fn changing_sources_requires_preview_and_replaces_only_the_new_revisions_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    for (name, time) in [("Memo", "23:10"), ("Schedule", "22:25")] {
        db.edit(
            name,
            0,
            crate::Edit::Save {
                body: time.into(),
                file: None,
            },
            &[],
        )
        .unwrap();
    }
    db.save_article(
        "Plan",
        0,
        "# Trip\nFerry 23:10 [[Memo@1]]".into(),
        &[("Memo", 1)],
        vec![],
        &json!({}),
    )
    .unwrap();
    let start = |db: &mut Notes, preview| {
        Article::prepare(db, "Plan", &["Schedule".to_owned()], "Update", preview)
    };
    assert!(matches!(start(&mut db, None), Err((2, _, _))));
    assert!(matches!(start(&mut db, Some(2)), Err((3, _, _))));
    let mut proposal = |answer: &str| {
        let (article, scope) = start(&mut db, Some(1)).unwrap();
        assert_eq!(scope.revision("Memo"), None);
        assert_eq!(scope.revision("Schedule"), Some(1));
        let mut reply =
            json!({"answer":answer, "opened":[{"key":"Schedule","revision":1}], "provenance":{}});
        article.review(&mut db, &mut reply)
    };
    for bad in [
        "UNCHANGED",
        "# Trip\nFerry 23:10 [[Memo@1]]",
        "# Trip\nFerry 22:25 [[Schedule@1]] [[Memo@1]]",
    ] {
        assert!(matches!(proposal(bad), Err((5, _, _))));
    }
    let update = proposal("# Trip\nFerry 22:25 [[Schedule@1]]")
        .unwrap()
        .unwrap();
    assert_eq!(db.latest("Plan").unwrap(), 1);
    assert_eq!(update.apply(&mut db).unwrap(), 2);
    let mut db = Notes::open(dir.path()).unwrap();
    for (revision, key) in [(1, "Memo"), (2, "Schedule")] {
        let saved = db.read("Plan", Some(revision)).unwrap();
        assert_eq!(saved.inputs.len(), 1);
        assert_eq!(saved.inputs[0].key, key);
        assert!(saved.text.contains(&format!("[[{key}@1]]")));
    }
}

#[test]
fn article_keeps_only_the_pages_seen_by_the_tool_after_restore() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    db.save_pdf(
        "report",
        0,
        "Confirmed for 22 November. Gate on scanned page".into(),
        None,
        &[],
        notes::Pdf {
            attachment: None,
            pages: 3,
            automatic: false,
        },
    )
    .unwrap();
    let (draft, _) =
        Article::prepare(&mut db, "brief", &["report".into()], "Find the gate", None).unwrap();
    draft
        .save(
            &mut db,
            json!({
                "provenance":{},
                "answer":"# Delivery\nConfirmed for 30 November [[report@1]]. See page 2 for gate 7. See text on page 1.",
                "opened":[{"key":"report","revision":1}],
                "pages":[{"key":"report","revision":1,"page":2}]
            }),
        )
        .unwrap();
    db.edit(
        "brief",
        1,
        crate::Edit::Save {
            body: "Correction".into(),
            file: None,
        },
        &[],
    )
    .unwrap();
    db.edit("brief", 2, crate::Edit::Restore(1), &[]).unwrap();
    db.edit(
        "report",
        1,
        crate::Edit::Save {
            body: "Superseded".into(),
            file: None,
        },
        &[],
    )
    .unwrap();
    drop(db);
    let mut db = Notes::open(dir.path()).unwrap();
    let restored = db.read("brief", None).unwrap();
    let input = &restored.inputs[0];
    assert_eq!((input.used, input.current), (1, 2));
    assert_eq!(crate::input_json(input)["pages"], json!([2]));
}
