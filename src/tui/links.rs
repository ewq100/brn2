//! Following a citation never changes the library selection or evidence scope.
use super::{App, Failure, Kind, Page, Picker, notes};

use super::view::Find;

// Only jump when the words inside the quotation marks occur in the
// source. Paraphrases and unrelated numbers are not passage anchors.
pub(super) fn quote(before: &str) -> Option<&str> {
    let line = before
        .trim_end()
        .rsplit(['\n', ']'])
        .next()?
        .trim_end_matches(['.', ',', ' ']);
    [('“', '”'), ('"', '"'), ('«', '»')]
        .into_iter()
        .find_map(|(left, right)| {
            let (_, words) = line.strip_suffix(right)?.rsplit_once(left)?;
            (words.trim().chars().count() >= 4).then_some(words.trim())
        })
}

pub(super) struct Visit {
    pub link: notes::Link,
    pub note: notes::Note,
    pub from: Page,
    pub answer: Option<Box<super::view::Answer>>,
    pub results: Option<Box<Picker>>,
    scroll: usize,
    reading: bool,
    find: Find,
}

pub(super) fn reader_key(c: char) -> bool {
    "@1lLjkmtMyxvp/[]NCKJ".contains(c)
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

impl App {
    pub(super) fn citation(
        &mut self,
        turn: Option<usize>,
        index: usize,
        words: Option<&str>,
    ) -> Result<(), Failure> {
        let (key, rev) = if let Some(i) = turn {
            let input = self.chat.history.turns[i].sources().nth(index).unwrap();
            (input.key.as_str(), input.revision)
        } else if self.page == Page::Answer {
            let (key, rev) = &self.opened[index];
            (key.as_str(), *rev)
        } else if let Some(note) = self.reader_note() {
            note.citations().nth(index).unwrap()
        } else {
            return Ok(());
        };
        let mut link = self.opened_link(key, rev)?;
        if let Some(i) = turn {
            let exchange = &self.chat.history.turns[i];
            link.relation = if exchange
                .opened
                .iter()
                .any(|s| s.key == key && s.revision == rev)
            {
                notes::Relation::Source
            } else {
                notes::Relation::Quoted
            };
        }
        self.follow_source(link, turn, words)
    }

    pub(super) fn follow_source(
        &mut self,
        link: notes::Link,
        turn: Option<usize>,
        visible: Option<&str>,
    ) -> Result<(), Failure> {
        // Keep the exact originating answer even if several turns read the
        // same revision. A nested link stays beside that original answer.
        let origin = if self.page == Page::Chat && !self.in_work() && self.chat.catchup.is_none() {
            turn.or_else(|| {
                self.chat
                    .recall
                    .as_ref()
                    .map(|r| r.0)
                    .or_else(|| {
                        self.chat.history.turns.iter().rposition(|t| {
                            t.sources()
                                .any(|e| e.key == link.key && e.revision == link.revision)
                        })
                    })
                    .or_else(|| self.chat.active_index())
            })
        } else {
            None
        };
        let text = match self.page {
            Page::Chat => origin.map(|i| &self.chat.history.turns[i].answer),
            Page::Answer => self.response.as_ref().map(|r| &r.body),
            _ => self.reader_note().map(|n| &n.text),
        };
        let words = text
            .and_then(|t| {
                let token = format!("[[{}@{}]]", link.key, link.revision);
                let (before, rest) = t.split_once(&token)?;
                if !rest.contains(&token) {
                    return quote(before);
                }
                // Only a click can distinguish repeated citations. Verify the
                // visible quotation against the unwrapped answer before using it.
                let wanted = visible?;
                t.match_indices(&token)
                    .filter_map(|(i, _)| quote(&t[..i]))
                    .find(|q| *q == wanted)
            })
            .map(Find::new);
        self.follow(link)?;
        if let Some(i) = origin {
            let visit = self.trail.last_mut().unwrap();
            let token = format!("[[{}@{}]]", visit.link.key, visit.link.revision);
            visit.answer = Some(super::view::Answer::new(i, &token));
        }
        if let Some(find) = words
            && crate::text::fold(&self.trail.last().unwrap().note.text).contains(&find.terms[0])
        {
            self.find = find;
        }
        Ok(())
    }

    pub(super) fn newest(&mut self) -> Result<(), Failure> {
        let Some((key, revision)) = self.reader_revision() else {
            return Ok(());
        };
        let mut link = self.opened_link(&key, revision)?;
        if link.current > revision {
            if self.page == Page::Linked
                && let Some(previous) = self.trail.last()
            {
                link.relation = previous.link.relation;
            }
            link.revision = link.current;
            self.follow(link)?;
        } else {
            self.notice = "Already at the latest revision.".into();
        }
        Ok(())
    }

    pub(super) fn opened_link(&self, key: &str, revision: i64) -> Result<notes::Link, Failure> {
        Ok(notes::Link {
            key: key.to_owned(),
            revision,
            current: self.db.latest(key)?,
            relation: notes::Relation::Link,
        })
    }

    pub(super) fn reader_note(&self) -> Option<&notes::Note> {
        match self.page {
            Page::Note => self.note.as_ref(),
            Page::History => self.history.as_ref().map(|h| &h.note),
            Page::Linked => self.trail.last().map(|visit| &visit.note),
            _ => None,
        }
    }

    fn reader_key(&self) -> Option<&str> {
        self.trail
            .last()
            .map(|v| v.link.key.as_str())
            .or_else(|| self.key())
    }

    // Use the revision on screen, even if another writer has saved since.
    pub(super) fn reader_revision(&self) -> Option<(String, i64)> {
        Some((self.reader_key()?.to_owned(), self.reader_note()?.revision))
    }

    pub(super) fn can_quote_passage(&self) -> bool {
        self.find.hits > 0
            && matches!(self.page, Page::Note | Page::Linked)
            && self.pending.is_none()
            && self.work.depth.is_none()
            && !self.first_note()
            && self
                .trail
                .last()
                .is_none_or(|v| v.link.current == v.link.revision)
            && self
                .reader_key()
                .is_some_and(|k| self.chat.history.allows(k))
    }

    pub(super) fn quote_passage(&mut self) -> Result<(), Failure> {
        let Some((key, revision)) = self.reader_revision() else {
            return Ok(());
        };
        if self.db.latest(&key)? != revision {
            self.notice = "Newer version saved. Use Compare to quote the change.".into();
        } else if let Some(line) = self.find.passage() {
            self.chat.append_quote(notes::Quote {
                text: format!("\n> Passage from [[{key}@{revision}]]\n> {}", line.trim()),
                versions: vec![],
            });
            self.chat.catchup = None;
            self.open_chat();
            self.notice = "Passage added to draft. Nothing sent.".into();
        }
        Ok(())
    }

    pub(super) fn updates(&mut self) -> Result<(), Failure> {
        let rows = self.db.attention()?;
        if rows.is_empty() {
            self.notice = "All recorded sources are up to date.".into();
            return Ok(());
        }
        let (keys, labels) = rows
            .into_iter()
            .map(|row| {
                let reason = if let Some(first) = row.review_first {
                    format!("after {first}")
                } else {
                    let i = &row.inputs[0];
                    let more = row.inputs.len() - 1;
                    let mut reason = format!("{} v{} → v{}", i.key, i.used, i.current);
                    if more > 0 {
                        reason.push_str(&format!(" +{more}"));
                    }
                    reason
                };
                let label = format!("{}  ·  {reason}", row.key);
                (row.key, label)
            })
            .unzip();
        self.picker = Some(Picker::notes(Kind::Updates(keys), labels));
        Ok(())
    }

    pub(super) fn open_update(&mut self, key: &str) -> Result<(), Failure> {
        self.query = None;
        self.reload(Some(key))?;
        if !self.changed() {
            self.notice = format!("{key} is already current.");
        } else if self.note.as_ref().is_some_and(|n| n.work_status.is_some()) {
            self.open_work(Some(key.to_owned()))?;
        } else {
            self.open_sources();
        }
        Ok(())
    }

    pub(super) fn used_by(&mut self) -> Result<(), Failure> {
        let key = if self.page == Page::Chat {
            self.chat
                .catchup
                .as_ref()
                .and_then(|c| c.focus())
                .map(|r| r.key.clone())
        } else {
            self.reader_revision().map(|(key, _)| key)
        };
        let Some(key) = key else { return Ok(()) };
        let (head, rows) = self.db.used_by(&key)?;
        if rows.is_empty() {
            self.notice = format!("No current records use {key} as evidence.");
            return Ok(());
        }
        let names = rows
            .iter()
            .map(|d| {
                let versions = d
                    .used
                    .iter()
                    .map(|v| format!("v{v}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let path = if d.direct { "" } else { " via notes" };
                let name = self
                    .work
                    .items
                    .iter()
                    .find(|r| r.key == d.key && r.revision == d.revision)
                    .map_or_else(|| d.key.clone(), |r| format!("{} · {}", r.work.step, d.key));
                format!("{name}   ·   uses {versions}{path}")
            })
            .collect();
        let title = format!("Used by · {key} now v{head}");
        self.picker = Some(Picker::notes(Kind::UsedBy(title, rows), names));
        Ok(())
    }

    pub(super) fn answer_sources(&mut self, index: usize) -> Result<(), Failure> {
        let turn = &self.chat.history.turns[index];
        let cited = turn.citations();
        let mut links = vec![];
        for source in turn.sources() {
            let mut link = self.opened_link(&source.key, source.revision)?;
            if !turn.opened.contains(source) {
                link.relation = notes::Relation::Quoted;
            } else if cited(source) {
                link.relation = notes::Relation::Source;
            }
            links.push(link);
        }
        links.sort_by_key(|link| !matches!(link.relation, notes::Relation::Source));
        self.picker = Some(Picker::source_list(links, Some(index)));
        Ok(())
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
            let mut rows: Vec<_> = note.reply_links().chain(versions(sources)).collect();
            for source in note.comparison.iter().flat_map(|q| &q.versions) {
                if !rows
                    .iter()
                    .any(|r| r.key == source.key && r.revision == source.revision)
                {
                    let mut link = self.opened_link(&source.key, source.revision)?;
                    link.relation = notes::Relation::Quoted;
                    rows.push(link);
                }
            }
            self.picker = Some(Picker::links(rows));
            return Ok(());
        }
        if self.page == Page::Chat {
            if self
                .chat
                .catchup
                .as_ref()
                .is_some_and(|c| c.detail.is_some())
            {
                return self.used_by();
            }
            let mut updates = self
                .chat
                .changed_sources(&self.db, &self.work)
                .cloned()
                .unwrap_or_default();
            let mut seen = std::collections::BTreeSet::new();
            let mut priority = vec![];
            let mut links = vec![];
            for turn in self.chat.context_turns().iter().rev() {
                let cited = turn.citations();
                for source in turn.sources() {
                    if seen.insert((&source.key, source.revision)) {
                        let mut link = self.opened_link(&source.key, source.revision)?;
                        // Put a correction that went unused ahead of the
                        // answer's sources, even when the agent opened it.
                        if let Some((current, relation)) = updates.remove(&source.key)
                            && current == source.revision
                        {
                            link.relation = relation;
                            priority.push(link);
                            continue;
                        }
                        if turn.comparison.is_some() && !turn.opened.contains(source) {
                            link.relation = notes::Relation::Quoted;
                        } else if cited(source) {
                            link.relation = notes::Relation::Source;
                        }
                        links.push(link);
                    }
                }
            }
            // A correction behind a summary may never have been opened in
            // this conversation. Label it separately and respect the selection.
            for (key, (current, relation)) in updates {
                if self.chat.history.allows(&key) {
                    priority.push(notes::Link {
                        key,
                        revision: current,
                        current,
                        relation,
                    });
                }
            }
            if priority.is_empty() && links.is_empty() {
                self.notice = "No sources opened yet. F4 Find in notes.".into();
            } else {
                priority.extend(links);
                self.picker = Some(Picker::links(priority));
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
        let Some((key, _)) = self.reader_revision() else {
            self.notice = "Open a note to browse its links.".into();
            return Ok(());
        };
        let links = self.db.reader_links(&key, self.reader_note().unwrap())?;
        self.picker = Some(Picker::links(links));
        Ok(())
    }

    pub(super) fn follow_current(&mut self, key: &str) -> Result<(), Failure> {
        let mut link = self.opened_link(key, 1)?;
        link.revision = link.current;
        self.notice.clear();
        self.follow(link)
    }

    pub(super) fn follow(&mut self, link: notes::Link) -> Result<(), Failure> {
        let note = self.db.read(&link.key, Some(link.revision))?;
        self.trail.push(Visit {
            link,
            note,
            from: self.page,
            answer: None,
            results: None,
            reading: self.reading,
            scroll: self.scroll,
            find: self.find.pause(),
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
            self.find = visit.find;
        }
    }
}
