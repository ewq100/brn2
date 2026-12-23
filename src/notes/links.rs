//! Resolve Markdown references on demand. A link navigates to a note. Only
//! recorded inputs can make a draft stale or act as evidence for an article.
use super::{Error, Link, Notes};
use std::collections::BTreeSet;

fn references(text: &str) -> impl Iterator<Item = (&str, Option<i64>)> {
    text.split("[[").skip(1).filter_map(|tail| {
        let (reference, _) = tail.split_once("]]")?;
        if reference.trim().is_empty() || reference.contains(['\n', '\r', '\0']) {
            return None;
        }
        // Only a final numeric suffix is reserved. Names can include email addresses.
        if let Some((name, suffix)) = reference.rsplit_once('@')
            && !suffix.is_empty()
            && suffix.bytes().all(|b| b.is_ascii_digit())
        {
            let revision = suffix.parse::<i64>().ok()?;
            return (!name.trim().is_empty() && revision > 0).then_some((name, Some(revision)));
        }
        Some((reference, None))
    })
}

impl Notes {
    pub fn links(&mut self, key: &str, at: Option<i64>) -> Result<Vec<Link>, Error> {
        let tx = self.0.transaction()?;
        let note = Self::load(&tx, key, at)?;
        let mut links = Vec::new();
        let mut seen = BTreeSet::new();
        let mut latest =
            tx.prepare("SELECT coalesce(max(revision),0) FROM revisions WHERE key=?1")?;
        let current: i64 = latest.query_row([key], |r| r.get(0))?;
        for (target, pin) in references(&note.text) {
            let head = latest.query_row([target], |r| r.get(0))?;
            let revision = pin.unwrap_or(head);
            if seen.insert((target, revision)) {
                links.push(Link {
                    key: target.into(),
                    revision,
                    current: head,
                    incoming: false,
                });
            }
        }
        // Filter candidates in SQLite. Parse the actual reference for an exact
        // key and revision match, even for names containing %, @ or _.
        let mut candidates = tx.prepare(
            "SELECT key, revision, body FROM revisions
             JOIN (SELECT key, max(revision) AS revision FROM revisions GROUP BY key)
             USING (key, revision) WHERE instr(body, ?1) > 0 ORDER BY key",
        )?;
        let mut rows = candidates.query([format!("[[{key}")])?;
        while let Some(row) = rows.next()? {
            let text = row.get_ref(2)?.as_str().map_err(rusqlite::Error::from)?;
            if references(text)
                .any(|(target, pin)| target == key && pin.unwrap_or(current) == note.revision)
            {
                let revision = row.get(1)?;
                links.push(Link {
                    key: row.get(0)?,
                    revision,
                    current: revision,
                    incoming: true,
                });
            }
        }
        Ok(links)
    }
}
