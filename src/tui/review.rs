//! A local editor over a pinned revision. The conversation, draft and reading
//! position stay underneath it. Only an explicit action on Review can write.
use super::*;
use notes::Proposal;
use std::ops::Range;

pub(super) struct Review {
    pub proposal: Proposal,
    pub original: notes::Note,
    pub turn: Option<usize>,
    pub undo: bool,
    pub conflict: Option<String>,
    pub scroll: usize,
    pub editing: bool,
    pub explaining: bool,
    pub text: Input,
    pub reason: Input,
}

impl Review {
    pub fn input(&self) -> &Input {
        if self.explaining {
            &self.reason
        } else {
            &self.text
        }
    }

    pub fn input_mut(&mut self) -> &mut Input {
        if self.explaining {
            &mut self.reason
        } else {
            &mut self.text
        }
    }

    pub fn dirty(&self) -> bool {
        self.text_changed() || !self.reason.text.is_empty()
    }

    fn text_changed(&self) -> bool {
        self.text.text != self.proposal.after
            && self.text.text != self.proposal.after.replace("\r\n", "\n")
    }

    pub fn reason(&self) -> &str {
        // A rationale for the original wording may be wrong after a rewrite.
        if self.dirty() {
            &self.reason.text
        } else {
            &self.proposal.reason
        }
    }

    pub fn can_rewrite(&self) -> bool {
        self.turn.is_none() && !self.undo && !self.text_changed()
    }

    pub fn proposed(&self) -> Proposal {
        let after = if !self.text_changed() {
            self.proposal.after.clone()
        } else if self.proposal.before.contains("\r\n") {
            self.text.text.replace('\n', "\r\n")
        } else {
            self.text.text.clone()
        };
        Proposal {
            after,
            reason: self.reason().to_owned(),
            ..self.proposal.clone()
        }
    }

    fn check(&mut self, db: &mut Notes, chat: &notes::Conversation) -> Result<(), Failure> {
        let p = &self.proposal;
        let (current, stale) = db.evidence_status(&p.key, p.base).map_err(storage)?;
        if current != p.base {
            let latest = db.read(&p.key, Some(current)).map_err(storage)?;
            self.conflict = Some(format!(
                "{} is now v{current}. Your copy is v{}.\n\nCurrent text\n{}",
                p.key, p.base, latest.text
            ));
        } else if !self.undo && stale {
            self.conflict = Some(
                "The document's evidence has changed. Review its sources in the library first."
                    .into(),
            );
        } else if let Some(i) = self.turn {
            for source in &chat.turns[i].opened {
                let (now, stale) = db
                    .evidence_status(&source.key, source.revision)
                    .map_err(storage)?;
                if now != source.revision || stale {
                    self.conflict = Some(format!(
                        "Evidence changed for {}. Ask again using current sources.",
                        source.key
                    ));
                    break;
                }
            }
        }
        Ok(())
    }
}

// Blank lines separate passages. Store offsets so two identical paragraphs
// remain independently editable, preserving the separators byte for byte.
fn passages(text: &str) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = vec![];
    let mut offset = 0;
    let mut start = true;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        if body.trim().is_empty() {
            start = true;
        } else {
            let end = offset + body.len();
            if start {
                ranges.push(offset..end);
                start = false;
            } else {
                ranges.last_mut().unwrap().end = end;
            }
        }
        offset += line.len();
    }
    ranges
}

impl App<'_> {
    pub(super) fn edit_from_link(&self) -> bool {
        self.page == Page::Linked
            && self.work.depth.is_none()
            && self.pending.is_none()
            && self
                .trail
                .first()
                .is_some_and(|visit| visit.from == Page::Chat)
            && self.trail.last().is_some_and(|visit| {
                visit.note.editable() && self.chat.history.allows(&visit.link.key)
            })
    }

    pub(super) fn documents(&mut self) -> Result<(), Failure> {
        let chat = &self.chat.history;
        let mut keys = self.db.editable_keys().map_err(storage)?;
        keys.retain(|key| chat.allows(key));
        if let Some(last) = chat.turns.last() {
            let opened: std::collections::BTreeSet<_> =
                last.opened.iter().map(|s| &s.key).collect();
            keys.sort_by_key(|key| !opened.contains(key));
        }
        if keys.is_empty() {
            self.notice = "No editable notes in this scope.".into();
        } else {
            self.picker = Some(Picker::notes(Kind::Documents, keys));
        }
        Ok(())
    }

    pub(super) fn choose_passage(&mut self, key: String, at: Option<i64>) -> Result<(), Failure> {
        if self.pending.is_some() || !self.chat.history.allows(&key) {
            return Ok(());
        }
        let note = self.db.read(&key, at).map_err(storage)?;
        if !note.editable() {
            self.notice = "Read-only original. Choose a text note.".into();
            return Ok(());
        }
        let mut ranges = passages(&note.text);
        let mut titles: Vec<_> = ranges
            .iter()
            .enumerate()
            .map(|(i, r)| {
                format!(
                    "{}  {}",
                    i + 1,
                    note.text[r.clone()]
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                )
            })
            .collect();
        if ranges.len() != 1 {
            ranges.push(0..note.text.len());
            titles.push("Whole document".into());
        }
        self.picker = Some(Picker::notes(
            Kind::Passages {
                key,
                revision: note.revision,
                ranges,
            },
            titles,
        ));
        Ok(())
    }

    pub(super) fn start_passage(
        &mut self,
        key: String,
        base: i64,
        range: Range<usize>,
        query: &str,
    ) -> Result<(), Failure> {
        let note = self.db.read(&key, Some(base)).map_err(storage)?;
        let before = note.text[range.clone()].to_owned();
        let p = Proposal {
            key,
            base,
            offset: range.start,
            after: before.clone(),
            before,
            reason: String::new(),
        };
        self.begin_review(p, None, false, note)?;
        if let Some(work) = &mut self.review
            && let Some(hit) = search::ranges(&work.text.text, &query.trim().to_lowercase()).first()
        {
            work.text.place(hit.end..hit.end, 0);
        }
        Ok(())
    }

    pub(super) fn review_proposal(&mut self, i: Option<usize>) -> Result<(), Failure> {
        if self.pending.is_some() {
            self.notice = "Wait or stop the active answer first.".into();
            return Ok(());
        }
        let p = match i {
            Some(i) => {
                if self.chat.history.turns[i].task.is_some() {
                    return self.review_task(i);
                }
                let p = self.chat.history.proposal(i)?;
                if let Some(revision) = self.chat.history.turns[i].applied {
                    return self.follow(self.opened_link(&p.key, revision)?);
                }
                p.clone()
            }
            None => self
                .chat
                .history
                .last_change
                .as_ref()
                .ok_or_else(crate::usage)?
                .reverse(&mut self.db)?,
        };
        let note = self.db.read(&p.key, Some(p.base)).map_err(storage)?;
        self.begin_review(p, i, i.is_none(), note)
    }

    fn begin_review(
        &mut self,
        p: Proposal,
        turn: Option<usize>,
        undo: bool,
        note: notes::Note,
    ) -> Result<(), Failure> {
        if !self.chat.history.allows(&p.key) || !note.editable() {
            self.notice = "Choose an editable note in this conversation.".into();
            return Ok(());
        }
        p.range(&note)?;
        let mut text = Input::default();
        text.insert(&p.after.replace("\r\n", "\n"));
        let mut review = Review {
            proposal: p,
            turn,
            undo,
            scroll: 0,
            editing: turn.is_none() && !undo,
            explaining: false,
            conflict: None,
            text,
            reason: Input::default(),
            original: note,
        };
        review.check(&mut self.db, &self.chat.history)?;
        if review.conflict.is_some() {
            review.editing = false;
        }
        self.notice.clear();
        self.review = Some(review);
        Ok(())
    }

    pub(super) fn review_key_event(
        &mut self,
        key: KeyEvent,
        width: u16,
        warning: Option<Warning>,
    ) -> Result<(), Failure> {
        let work = self.review.as_mut().unwrap();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == Esc {
            if work.dirty() && warning != Some(Warning::Discard) {
                self.notice = "Esc again to discard your edit.".into();
                self.warning = Some(Warning::Discard);
            } else {
                self.review = None;
            }
            return Ok(());
        }
        if work.editing && key.code == Char('r') && ctrl && work.can_rewrite() {
            if !self.chat.draft.text.is_empty() {
                self.notice = "Send or clear your chat draft first.".into();
                return Ok(());
            }
            work.check(&mut self.db, &self.chat.history)?;
            if work.conflict.is_some() {
                work.editing = false;
                return Ok(());
            }
            let p = &work.proposal;
            self.chat.draft.insert(&format!(
                "Propose a rewrite of this passage from [[{}@{}]]. Keep all other text unchanged.\nQuoted text: {}\nInstructions: {}",
                p.key, p.base, serde_json::json!(p.before), work.reason.text
            ));
            self.review = None;
            self.page = Page::Chat;
            self.trail.clear();
            self.notice = "Draft only · edit or add instructions before sending.".into();
            return Ok(());
        }
        if work.editing {
            let width = usize::from(width - 4);
            match key.code {
                Enter => {
                    let p = work.proposed();
                    p.replace(&work.original)?;
                    work.check(&mut self.db, &self.chat.history)?;
                    work.editing = false;
                    work.scroll = 0;
                }
                Tab => work.explaining = !work.explaining,
                Char('n') if ctrl => work.input_mut().insert("\n"),
                Char('a') if ctrl => work.input_mut().edit(Home, width),
                Char('e') if ctrl => work.input_mut().edit(End, width),
                Char('u' | 'w' | 'k') if ctrl => work.input_mut().erase(key.code),
                Char(_) if ctrl => (),
                code => work.input_mut().edit(code, width),
            }
            return Ok(());
        }
        let step = usize::from(self.page_size).max(1);
        match key.code {
            Down | Char('j') => work.scroll = work.scroll.saturating_add(1),
            Up | Char('k') => work.scroll = work.scroll.saturating_sub(1),
            PageUp => work.scroll = work.scroll.saturating_sub(step),
            PageDown => work.scroll = work.scroll.saturating_add(step),
            Home => work.scroll = 0,
            End => work.scroll = usize::MAX,
            Char('y') if cfg!(target_os = "macos") => {
                self.notice = clipboard::copy(&work.text.text)
            }
            Char('e') if !ctrl && !work.undo && work.conflict.is_none() => {
                work.editing = true;
                work.explaining = false;
                work.scroll = 0;
            }
            Char('a') if !ctrl && work.conflict.is_none() => {
                let p = work.proposed();
                let result = if work.undo {
                    self.db.undo_passage(&mut self.chat.history)
                } else {
                    self.db.apply_passage(&mut self.chat.history, &p, work.turn)
                };
                match result {
                    Ok(revision) => {
                        let action = if work.undo { "Restored" } else { "Saved" };
                        self.review = None;
                        self.page = Page::Chat;
                        self.trail.clear();
                        self.inbox_changed = true;
                        self.work.reload(&self.db, None)?;
                        self.notice = format!("{action} {} · v{revision}", p.key);
                    }
                    Err((3, _, _)) => {
                        work.check(&mut self.db, &self.chat.history)?;
                        work.conflict.get_or_insert_with(|| {
                            "A source changed. Review the current document.".into()
                        });
                        work.scroll = 0;
                    }
                    Err(error) => return Err(error),
                }
            }
            _ => (),
        }
        Ok(())
    }
}
