//! Following a citation never changes the library selection or evidence scope.
use super::{App, Failure, Page, Picker, notes, storage};

pub(super) struct Visit {
    pub link: notes::Link,
    pub note: notes::Note,
    pub from: Page,
    scroll: usize,
    reading: bool,
    follow_hit: bool,
}

pub(super) fn reader_key(c: char) -> bool {
    matches!(
        c,
        '@' | '1' | 'l' | 'j' | 'k' | 'm' | 't' | 'M' | 'y' | 'x' | 'v' | 'p'
    )
}

pub(super) fn available(link: &notes::Link) -> bool {
    (1..=link.current).contains(&link.revision)
}

// Show the current and recorded versions together, even across a diamond
// of dependencies or a task's history. Each version appears once.
pub(super) fn versions(sources: impl IntoIterator<Item = notes::Link>) -> Vec<notes::Link> {
    let mut seen = std::collections::BTreeSet::new();
    let mut links = vec![];
    for link in sources {
        for revision in [link.current, link.revision] {
            if seen.insert((link.key.clone(), revision)) {
                links.push(notes::Link {
                    revision,
                    ..link.clone()
                });
            }
        }
    }
    links
}

impl App<'_> {
    pub(super) fn opened_link(&self, key: &str, revision: i64) -> Result<notes::Link, Failure> {
        let (current, _) = self.db.evidence_status(key, revision).map_err(storage)?;
        Ok(notes::Link {
            key: key.to_owned(),
            revision,
            current,
            incoming: false,
        })
    }

    pub(super) fn reader_note(&self) -> Option<&notes::Note> {
        match self.page {
            Page::Note => self.note.as_ref(),
            Page::History => self.history.as_ref(),
            Page::Linked => self.trail.last().map(|visit| &visit.note),
            _ => None,
        }
    }

    // Use the revision on screen, even if another writer has saved since.
    pub(super) fn reader_revision(&self) -> Option<(String, i64)> {
        let revision = self.reader_note()?.revision;
        let key = self
            .trail
            .last()
            .map(|v| v.link.key.as_str())
            .or_else(|| self.key())?;
        Some((key.to_owned(), revision))
    }

    pub(super) fn open_links(&mut self) -> Result<(), Failure> {
        if self.page == Page::Sources
            && let Some(note) = self.note.as_ref()
        {
            let sources = note
                .newer_sources
                .iter()
                .chain(&note.inputs)
                .map(notes::Link::from);
            self.picker = Some(Picker::links(versions(sources)));
            return Ok(());
        }
        if self.page == Page::Chat {
            let mut seen = std::collections::BTreeSet::new();
            let mut links = vec![];
            for turn in self.chat.context_turns().iter().rev() {
                for source in &turn.opened {
                    if seen.insert((&source.key, source.revision)) {
                        links.push(self.opened_link(&source.key, source.revision)?);
                    }
                }
            }
            if links.is_empty() {
                self.notice = "No sources opened yet.".into();
            } else {
                self.picker = Some(Picker::links(links));
            }
            return Ok(());
        }
        if self.page == Page::Answer {
            if self.opened.is_empty() {
                self.notice = if self.pending.is_some() {
                    "Waiting for the agent to finish."
                } else {
                    "No opened notes for this answer."
                }
                .into();
                return Ok(());
            }
            let mut links = Vec::with_capacity(self.opened.len());
            for (key, revision) in &self.opened {
                // The latest revision is only for the version badge. Never follow it.
                links.push(self.opened_link(key, *revision)?);
            }
            self.picker = Some(Picker::links(links));
            return Ok(());
        }
        let Some((key, revision)) = self.reader_revision() else {
            self.notice = "Open a note to browse its links.".into();
            return Ok(());
        };
        let links = self.db.links(&key, Some(revision)).map_err(storage)?;
        self.picker = Some(Picker::links(links));
        Ok(())
    }

    pub(super) fn follow(&mut self, link: notes::Link) -> Result<(), Failure> {
        let note = self
            .db
            .read(&link.key, Some(link.revision))
            .map_err(storage)?;
        self.trail.push(Visit {
            link,
            note,
            from: self.page,
            reading: self.reading,
            scroll: self.scroll,
            follow_hit: self.follow_hit,
        });
        self.page = Page::Linked;
        self.reading = true;
        self.scroll = 0;
        Ok(())
    }

    pub(super) fn return_from_link(&mut self) {
        if let Some(visit) = self.trail.pop() {
            self.page = visit.from;
            self.reading = visit.reading;
            self.scroll = visit.scroll;
            self.follow_hit = visit.follow_hit;
        }
    }
}
