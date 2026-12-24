//! Resolve Markdown references on demand. A link navigates to a note. Only
//! recorded inputs can make a draft stale or act as evidence for an article.
use super::{Error, Link, Notes};
use std::collections::BTreeSet;

impl From<&super::Input> for Link {
    fn from(i: &super::Input) -> Self {
        Link {
            key: i.key.clone(),
            revision: i.used,
            current: i.current,
            incoming: false,
        }
    }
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
        for (target, pin) in crate::references::in_text(&note.text) {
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
        let start = links.len();
        crate::search::visit(&tx, &format!("[[{key}"), true, |source, revision, text| {
            if crate::references::in_text(text)
                .any(|(target, pin)| target == key && pin.unwrap_or(current) == note.revision)
            {
                links.push(Link {
                    key: source.to_owned(),
                    revision,
                    current: revision,
                    incoming: true,
                });
            }
        })?;
        links[start..].sort_unstable_by(|a, b| a.key.cmp(&b.key));
        Ok(links)
    }
}
