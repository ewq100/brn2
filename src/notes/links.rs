//! Resolve Markdown references on demand. A link navigates to a note. Only
//! recorded inputs can make a draft stale or act as evidence for an article.
use super::{Error, Link, Note, Notes, Relation};
use std::collections::BTreeSet;

impl From<&super::Input> for Link {
    fn from(i: &super::Input) -> Self {
        Link {
            key: i.key.clone(),
            revision: i.used,
            current: i.current,
            relation: Relation::Source,
        }
    }
}

impl Note {
    // A passage edit may change a citation while retaining the original
    // evidence. Inspect just the text and the recorded revision numbers.
    // Unversioned links stay navigation and never grant source access.
    pub(super) fn check_citations(&self) -> Vec<String> {
        let allowed: BTreeSet<_> = self.citations().collect();
        let cited: BTreeSet<_> = crate::references::in_text(&self.text)
            .filter_map(|(key, revision)| Some((key, revision?)))
            .collect();
        let mut issues: Vec<_> = cited
            .difference(&allowed)
            .map(|(key, rev)| format!("[[{key}@{rev}]] is outside the saved evidence."))
            .collect();
        for i in &self.inputs {
            if !cited.contains(&(i.key.as_str(), i.used)) {
                issues.push(format!("Missing citation for [[{}@{}]].", i.key, i.used));
            }
        }
        issues
    }

    pub fn reply_links(&self) -> impl Iterator<Item = Link> {
        self.later_replies.iter().map(|message| Link {
            key: message.key.clone(),
            revision: message.revision,
            current: message.revision,
            relation: Relation::Reply,
        })
    }

    pub fn is_email(&self) -> bool {
        self.hash.is_some() && self.pdf.is_none()
    }

    pub fn citations(&self) -> impl Iterator<Item = (&str, i64)> {
        self.inputs.iter().map(|i| (i.key.as_str(), i.used)).chain(
            self.comparison
                .iter()
                .flat_map(|q| &q.versions)
                .filter(|s| {
                    !self
                        .inputs
                        .iter()
                        .any(|i| i.key == s.key && i.used == s.revision)
                })
                .map(|s| (s.key.as_str(), s.revision)),
        )
    }
}

impl Notes {
    pub fn links(&mut self, key: &str, at: Option<i64>) -> Result<Vec<Link>, Error> {
        let tx = self.0.transaction()?;
        let note = Self::load(&tx, key, at)?;
        resolve(&tx, key, &note, &[])
    }

    pub fn reader_links(&self, key: &str, note: &Note) -> Result<Vec<Link>, Error> {
        let tx = self.0.unchecked_transaction()?;
        let links = resolve(&tx, key, note, &note.inputs)?;
        Ok(note.reply_links().chain(links).collect())
    }
}

fn resolve(
    tx: &rusqlite::Connection,
    key: &str,
    note: &Note,
    sources: &[super::Input],
) -> Result<Vec<Link>, Error> {
    let mut links = Vec::new();
    let mut seen = BTreeSet::new();
    let mut latest = tx.prepare("SELECT coalesce(max(revision),0) FROM revisions WHERE key=?1")?;
    let current: i64 = latest.query_row([key], |r| r.get(0))?;
    if note.is_email() {
        for mail in brn2::mail::related(tx, key, note.revision)? {
            let head = latest.query_row([&mail.key], |r| r.get(0))?;
            if mail.revision == head {
                links.push(Link {
                    key: mail.key,
                    revision: head,
                    current: head,
                    relation: if mail.reply {
                        Relation::Reply
                    } else {
                        Relation::InReplyTo
                    },
                });
            }
        }
    }
    let pins: BTreeSet<_> = sources.iter().map(|i| (i.key.as_str(), i.used)).collect();
    let evidence = pins.iter().map(|&(key, used)| (key, Some(used)));
    for (target, pin) in crate::references::in_text(&note.text).chain(evidence) {
        let head = latest.query_row([target], |r| r.get(0))?;
        let revision = pin.unwrap_or(head);
        if seen.insert((target, revision)) {
            links.push(Link {
                key: target.into(),
                revision,
                current: head,
                relation: if pins.contains(&(target, revision)) {
                    Relation::Source
                } else {
                    Relation::Link
                },
            });
        }
    }
    // Filter candidates in SQLite. Parse the actual reference for an exact
    // key and revision match, even for names containing %, @ or _.
    let start = links.len();
    crate::search::visit(
        tx,
        &[format!("[[{key}")],
        crate::search::Versions::Current,
        None,
        |source, revision, text, _| {
            if crate::references::in_text(text)
                .any(|(target, pin)| target == key && pin.unwrap_or(current) == note.revision)
            {
                links.push(Link {
                    key: source.to_owned(),
                    revision,
                    current: revision,
                    relation: Relation::Backlink,
                });
            }
        },
    )?;
    links[start..].sort_unstable_by(|a, b| a.key.cmp(&b.key));
    Ok(links)
}
