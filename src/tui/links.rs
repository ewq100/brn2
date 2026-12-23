//! Following a citation never changes the library selection or evidence scope.
use super::{App, Failure, Page, Picker, notes, storage};

pub(super) struct Visit {
    pub link: notes::Link,
    pub note: notes::Note,
    from: Page,
    scroll: usize,
    reading: bool,
    follow_hit: bool,
}

pub(super) fn reader_key(c: char) -> bool {
    matches!(c, '@' | '1' | 'l' | 'j' | 'k' | 'm' | 't' | 'M' | 'x' | 'v')
}

pub(super) fn available(link: &notes::Link) -> bool {
    (1..=link.current).contains(&link.revision)
}

impl App<'_> {
    pub(super) fn reader_note(&self) -> Option<&notes::Note> {
        match self.page {
            Page::Note => self.note.as_ref(),
            Page::History => self.history.as_ref(),
            Page::Linked => self.trail.last().map(|visit| &visit.note),
            _ => None,
        }
    }

    pub(super) fn open_links(&mut self) -> Result<(), Failure> {
        // Use the revision actually on screen, even if another writer has saved since.
        let Some(note) = self.reader_note() else {
            self.notice = "Open a note to browse its links.".into();
            return Ok(());
        };
        let revision = note.revision;
        let key = self
            .trail
            .last()
            .map(|v| &v.link.key)
            .unwrap_or_else(|| &self.keys[self.index]);
        let links = self.db.links(key, Some(revision)).map_err(storage)?;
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
