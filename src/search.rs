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

// A Library chat may refer to a revision that has since been replaced.
// Its caller selects from the frozen set instead of the current heads.
pub fn visit(
    db: &Connection,
    terms: &[String],
    current: bool,
    mut candidate: impl FnMut(&str, i64, &str),
) -> Result<()> {
    let filter = filter(terms);
    let select = if filter.is_empty() {
        "SELECT key,revision,body FROM revisions r WHERE ?1=''"
    } else {
        "SELECT key,revision,body FROM terms JOIN revisions r USING(key,revision) WHERE terms MATCH ?1"
    };
    let latest = if current {
        " AND r.revision=(SELECT max(revision) FROM revisions WHERE key=r.key)"
    } else {
        ""
    };
    let mut statement = db.prepare_cached(&format!("{select}{latest}"))?;
    let mut rows = statement.query([filter])?;
    while let Some(row) = rows.next()? {
        candidate(
            row.get_ref(0)?.as_str()?,
            row.get(1)?,
            row.get_ref(2)?.as_str()?,
        );
    }
    Ok(())
}

enum Rank {
    Name,
    NamePrefix,
    NamePart,
    Heading,
    Word,
    Substring,
}

pub fn rank(key: &str, body: &str, terms: &[String]) -> Option<usize> {
    let name = key.to_lowercase();
    let body = std::cell::LazyCell::new(|| body.to_lowercase());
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
