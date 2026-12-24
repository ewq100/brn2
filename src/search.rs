//! Search is a derived index. Always verify a candidate against its exact
//! revision and use the same literal ranking for local and agent searches.
use rusqlite::{Connection, Result};

// Only use ASCII triples for narrowing. SQLite and Rust use different
// Unicode tables. Dotted capital I can expand to i plus a combining dot,
// so a literal match ending in that i must remain possible.
fn filter(needle: &str) -> String {
    needle
        .as_bytes()
        .windows(3)
        .filter(|s| s.is_ascii() && !s.contains(&0) && s[2] != b'i')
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
    needle: &str,
    current: bool,
    mut candidate: impl FnMut(&str, i64, &str),
) -> Result<()> {
    let filter = filter(needle);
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

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    Name,
    NamePrefix,
    NamePart,
    Heading,
    Word,
    Substring,
}

pub fn rank(key: &str, body: &str, needle: &str) -> Option<Rank> {
    let name = key.to_lowercase();
    if name == needle {
        return Some(Rank::Name);
    }
    if name.starts_with(needle) {
        return Some(Rank::NamePrefix);
    }
    if name.contains(needle) {
        return Some(Rank::NamePart);
    }
    let body = body.to_lowercase();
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
