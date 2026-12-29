//! Search is a derived index. Always verify a candidate against its exact
//! revision and use the same literal ranking for local and agent searches.
use rusqlite::{Connection, Result};

// Only use ASCII triples for narrowing. SQLite and Rust use different
// Unicode tables. Dotted capital I can expand to i plus a combining dot,
// so a literal match ending in that i must remain possible.
fn filter(terms: &[String]) -> String {
    let per_term = 8usize.div_ceil(terms.len().max(1));
    terms
        .iter()
        .flat_map(|term| {
            term.as_bytes()
                .windows(3)
                .filter(|s| s.is_ascii() && !s.contains(&0) && s[2] != b'i')
                .take(per_term)
        })
        .take(8)
        .map(|s| {
            format!(
                "\"{}\"",
                std::str::from_utf8(s).unwrap().replace('"', "\"\"")
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub enum Versions {
    Current,
    Past,
    // An agent may refer to a revision that has since been replaced.
    // Its caller selects from the frozen set instead of the current heads.
    Snapshot,
}

pub fn visit(
    db: &Connection,
    terms: &[String],
    versions: Versions,
    saved_on: Option<&str>,
    mut candidate: impl FnMut(&str, i64, &str, i64),
) -> Result<()> {
    let filter = filter(terms);
    let select = if filter.is_empty() {
        "FROM revisions r WHERE ?1=''"
    } else {
        "FROM terms JOIN revisions r USING(key,revision) WHERE terms MATCH ?1"
    };
    let version = match versions {
        Versions::Current => {
            " AND r.revision=(SELECT max(revision) FROM revisions WHERE key=r.key)"
        }
        Versions::Past => " AND r.revision<(SELECT max(revision) FROM revisions WHERE key=r.key)",
        Versions::Snapshot => "",
    };
    // The rowid is the same save order used by Recent. Clock time alone
    // cannot distinguish two files captured in the same import.
    let mut statement = db.prepare_cached(&format!(
        "SELECT r.key,r.revision,r.body,r.rowid {select}{version}
         AND (?2 IS NULL OR date(coalesce(
             (SELECT recorded_at FROM revision_log WHERE key=r.key AND revision=r.revision),
             (SELECT recorded_at FROM work_records WHERE key=r.key AND revision=r.revision)
         ),'localtime')=?2)"
    ))?;
    let mut rows = statement.query((filter, saved_on))?;
    while let Some(row) = rows.next()? {
        candidate(
            row.get_ref(0)?.as_str()?,
            row.get(1)?,
            row.get_ref(2)?.as_str()?,
            row.get(3)?,
        );
    }
    Ok(())
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    #[default]
    Relevance,
    Newest,
    Oldest,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Hit {
    score: i64,
    pub key: String,
    pub revision: i64,
    pub bytes: usize,
}

pub fn ranked(
    db: &Connection,
    terms: &[String],
    versions: Versions,
    order: Order,
    saved_on: Option<&str>,
    allowed: impl Fn(&str, i64) -> bool,
) -> Result<Vec<Hit>> {
    let mut hits = Vec::new();
    visit(
        db,
        terms,
        versions,
        saved_on,
        |key, revision, body, save| {
            if allowed(key, revision)
                && let Some(rank) = rank(key, body, terms)
            {
                let score = match order {
                    Order::Relevance => rank as i64,
                    Order::Newest => save.saturating_neg(),
                    Order::Oldest => save,
                };
                hits.push(Hit {
                    score,
                    key: key.to_owned(),
                    revision,
                    bytes: body.len(),
                });
            }
        },
    )?;
    hits.sort_unstable();
    Ok(hits)
}

#[derive(serde::Serialize)]
pub struct Preview {
    #[serde(skip)]
    score: usize,
    pub key: String,
    pub revision: i64,
    pub preview: String,
}

pub fn previews(
    db: &Connection,
    terms: &[String],
    versions: Versions,
    allowed: impl Fn(&str) -> bool,
) -> Result<Vec<Preview>> {
    let query: Vec<_> = terms.iter().map(|t| crate::text::fold(t)).collect();
    let mut matches = Vec::new();
    let historical = matches!(versions, Versions::Past);
    visit(db, &query, versions, None, |key, revision, body, _| {
        if !allowed(key) {
            return;
        }
        let Some(score) = rank(key, body, &query) else {
            return;
        };
        let preview = query
            .iter()
            .find_map(|q| crate::text::first(body, q))
            .map(|hit| {
                // Start short search previews between words whenever possible.
                let prefix = &body[..hit.start];
                let before = if prefix.chars().rev().nth(16).is_some() {
                    prefix
                        .chars()
                        .rev()
                        .take(17)
                        .enumerate()
                        .filter_map(|(i, c)| c.is_whitespace().then_some(i))
                        .last()
                        .unwrap_or(16)
                } else {
                    16
                };
                crate::text::excerpt_at(body, hit.start, before, 94)
            })
            .unwrap_or_else(|| body.chars().take(110).collect());
        matches.push(Preview {
            score: if historical { 0 } else { score },
            key: key.to_owned(),
            revision,
            preview: preview.split_whitespace().collect::<Vec<_>>().join(" "),
        });
    })?;
    matches.sort_unstable_by(|a, b| {
        a.score
            .cmp(&b.score)
            .then_with(|| a.key.cmp(&b.key))
            .then(b.revision.cmp(&a.revision))
    });
    Ok(matches)
}

enum Rank {
    Name,
    NamePrefix,
    NamePart,
    Heading,
    Word,
    Substring,
}

fn rank(key: &str, body: &str, terms: &[String]) -> Option<usize> {
    let compare = crate::text::comparison(terms.iter().any(|q| !q.is_ascii()));
    let name = compare(key);
    let body = std::cell::LazyCell::new(|| compare(body));
    let mut score = 0;
    for term in terms {
        score += if name == *term {
            Rank::Name
        } else if name.starts_with(term) {
            Rank::NamePrefix
        } else if name.contains(term) {
            Rank::NamePart
        } else {
            text_rank(&body, term)?
        } as usize;
    }
    Some(score)
}

fn text_rank(body: &str, needle: &str) -> Option<Rank> {
    let start = body.len() - body.trim_start().len();
    let mut matched = None;
    for (i, _) in body.match_indices(needle) {
        if !body[..i].ends_with(char::is_alphanumeric)
            && !body[i + needle.len()..].starts_with(char::is_alphanumeric)
        {
            let prefix = &body[start.min(i)..i];
            let heading = prefix.is_empty()
                || (!prefix.contains('\n')
                    && (prefix.starts_with('#') || prefix.starts_with("subject:")));
            return Some(if heading { Rank::Heading } else { Rank::Word });
        }
        matched = Some(Rank::Substring);
    }
    matched
}
