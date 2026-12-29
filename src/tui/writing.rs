//! One local editor for corrections, copies and material saved from a conversation.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Writing {
    Answer(usize),
    First,
    Capture,
    Words(Option<usize>),
    Edit,
    Copy,
}

pub(super) fn suggested_title(body: &str) -> String {
    let line = body
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    line.trim_start_matches('#')
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '[' | ']'))
        .take(48)
        .collect::<String>()
        .trim()
        .to_owned()
}

impl App {
    fn form_changed(&self, mode: Writing) -> bool {
        let original = match mode {
            Writing::First => &self.chat.draft.text,
            Writing::Words(None) => self.chat.own_draft(),
            Writing::Words(Some(i)) => self.chat.history.turns[i].own_words(),
            Writing::Answer(i) => self.chat.history.turns[i].answer.trim(),
            Writing::Edit => {
                return self
                    .note
                    .as_ref()
                    .is_some_and(|n| n.text != self.input.text);
            }
            Writing::Capture | Writing::Copy => return false,
        };
        self.input.text.strip_prefix('\n') != Some(original)
    }

    pub(super) fn edit_note(&mut self, review: bool) -> Result<(), Failure> {
        let Some(note) = self.note.as_ref() else {
            return Ok(());
        };
        if !note.editable() {
            self.notice = "Read-only original. Use Capture for a new note.".into();
        } else if self.changed() && (!review || self.page != Page::Sources) {
            self.notice = "Sources changed. Review them first.".into();
            if self.page != Page::Sources {
                self.open_sources();
            }
        } else if self.changed() && note.is_article {
            if self.can_refresh() {
                self.refresh_article(false)?;
            } else {
                self.notice = "Update this article before editing.".into();
            }
        } else {
            if self.changed() && self.review_input_first()? {
                return Ok(());
            }
            self.input = Input::default();
            self.input.text = self.note.as_ref().unwrap().text.clone();
            if self.page == Page::Note {
                let at = self.find.edit_offset(&self.input.text);
                self.input.place(at..at, 0);
            }
            self.prompt = Some(Prompt::Write(Writing::Edit));
        }
        Ok(())
    }

    fn commit_note(&mut self) -> Result<(), Failure> {
        let key = self.key().unwrap().to_owned();
        let base = self.note.as_ref().unwrap();
        if self.input.text == base.text && !base.stale() {
            self.notice = "Unchanged".into();
        } else {
            match self.db.revise(&key, base, &self.input.text) {
                Ok(rev) => {
                    let position = (self.reading, self.scroll, self.find.pause());
                    let from_note = self.page == Page::Note;
                    self.after_edit(key, Ok(Some(rev)))?;
                    if from_note {
                        (self.reading, self.scroll, self.find) = position;
                    }
                }
                Err((3, _, _)) => {
                    self.inbox_changed = true;
                    self.notice =
                        "Note or sources changed. F6 compares · F5 saves a copy · Esc discards and reloads."
                            .into();
                    return Ok(());
                }
                Err((_, _, message)) => {
                    self.notice = message;
                    return Ok(());
                }
            }
        }
        self.prompt = None;
        self.input = Input::default();
        Ok(())
    }

    pub(super) fn capture(&mut self, pin: bool) -> Result<(), Failure> {
        let (name, body) = self.input.text.split_once('\n').unwrap_or_default();
        let from_chat = self.page == Page::Chat;
        let first = self.prompt == Some(Prompt::Write(Writing::First));
        let name = if name.trim().is_empty()
            && matches!(
                self.prompt,
                Some(Prompt::Write(Writing::First | Writing::Words(_)))
            ) {
            suggested_title(body)
        } else {
            name.trim().to_owned()
        };
        if name.is_empty() || body.trim().is_empty() {
            self.notice = match (name.is_empty(), body.trim().is_empty()) {
                (true, true) => "Add a title and body before saving.",
                (true, _) => "Add a title before saving.",
                _ => "Add a body before saving.",
            }
            .into();
            return Ok(());
        }
        match self.db.capture(&name, body, pin) {
            Ok(rev) => {
                if first {
                    self.chat.draft = Input::default();
                    self.chat.local_draft = false;
                }
                self.prompt = None;
                self.query = None;
                self.input = Input::default();
                self.work.captures.insert(name.clone());
                self.after_edit(name, Ok(Some(rev)))?;
                self.reading = true;
                if pin {
                    self.notice.push_str(" · Pinned");
                }
                if from_chat {
                    self.return_to_composer();
                }
            }
            Err(notes::Error::Stale(_)) => {
                self.notice = "Name taken. Choose a different title.".into()
            }
            Err(e @ notes::Error::PinsFull) => self.notice = Failure::from(e).2,
            Err(e) => return Err(e.into()),
        }
        Ok(())
    }

    // Reload selects the new note for Library. Keep typing in the composer
    // when the save started in Ask, so letters cannot run Library commands.
    fn return_to_composer(&mut self) {
        self.page = Page::Chat;
        self.chat.focus = chat::Focus::Draft;
        self.notice.push_str(if self.chat.draft.text.is_empty() {
            " · Ask a question below"
        } else {
            " · Draft kept, unsent"
        });
    }

    pub(super) fn keep_answer(&mut self, index: usize) {
        let Some(turn) = self.chat.history.turns.get(index) else {
            return;
        };
        if self.pending.is_some() || !cfg!(target_os = "macos") {
            return;
        }
        if turn.opened.is_empty() {
            self.notice = "No sources opened. Use Capture for a personal note.".into();
            return;
        }
        // An owner can remove stale references when another source is
        // still usable. No article can be kept if every read is obsolete.
        let mut current = 0;
        for source in &turn.opened {
            if let Ok((revision, false)) = self.db.evidence_status(&source.key, source.revision)
                && revision == source.revision
            {
                current += 1;
            }
        }
        if current == 0 {
            self.notice = if self.chat.active_index() == Some(index) && !self.chat.has_drafts() {
                "Sources changed · F6 Recheck before keeping this answer"
            } else {
                "Sources changed · Ask again before keeping this answer"
            }
            .into();
            return;
        }
        if current < turn.opened.len() {
            self.notice = "Some sources changed. Keep only current citations.".into();
        }
        self.input = Input::default();
        self.input.text = format!("\n{}", turn.answer.trim());
        self.prompt = Some(Prompt::Write(Writing::Answer(index)));
    }

    pub(super) fn keep_words(&mut self, index: Option<usize>) {
        if self.pending.is_some() {
            return;
        }
        let words = if let Some(i) = index {
            self.chat.history.turns[i].own_words()
        } else {
            self.chat.own_draft()
        };
        if words.is_empty() {
            self.notice = "Add your own words first.".into();
            return;
        }
        self.notice.clear();
        self.input = Input::default();
        self.input.text = format!("\n{words}");
        self.prompt = Some(Prompt::Write(Writing::Words(index)));
    }

    fn kept(&mut self, name: &str) -> Result<(), Failure> {
        self.prompt = None;
        self.input = Input::default();
        self.query = None;
        self.reload(Some(name))?;
        self.reading = true;
        self.notice = format!("Saved {name} · Article");
        self.return_to_composer();
        Ok(())
    }

    pub(super) fn writing_key(
        &mut self,
        key: KeyEvent,
        width: u16,
        mode: Writing,
        warning: Option<Warning>,
    ) -> Result<(), Failure> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            Esc if mode == Writing::Capture => {
                self.prompt = None;
                self.draft = std::mem::take(&mut self.input);
                if !self.draft.text.is_empty() {
                    self.notice = if self.page == Page::Chat {
                        "Ctrl+S  Resume unsaved note"
                    } else {
                        "c  Resume unsaved note"
                    }
                    .into();
                }
            }
            Char('d') if ctrl && mode == Writing::Capture => {
                if self.input.text.is_empty() || warning == Some(Warning::Discard) {
                    self.prompt = None;
                    self.input = Input::default();
                    self.notice = "Draft discarded".into();
                } else {
                    self.warning = Some(Warning::Discard);
                    self.notice = "Press Ctrl+D again to discard".into();
                }
            }
            Esc if warning != Some(Warning::Discard) && self.form_changed(mode) => {
                self.warning = Some(Warning::Discard);
                self.notice = "Press Esc again to discard your edit.".into();
            }
            F(6) if mode == Writing::Edit && self.inbox_changed => self.compare()?,
            F(5) if mode == Writing::Edit => {
                self.prompt = Some(Prompt::Write(Writing::Copy));
                self.input.text.insert(0, '\n');
                self.input.place(0..0, 0);
            }
            Esc if mode == Writing::Copy => {
                self.prompt = Some(Prompt::Write(Writing::Edit));
                if let Some(end) = self.input.text.find('\n') {
                    self.input.text.drain(..=end);
                }
                self.input.place(0..0, 0);
            }
            Esc => {
                self.prompt = None;
                self.input = Input::default();
                if mode == Writing::Edit && self.inbox_changed {
                    let current = self.key().map(str::to_owned);
                    self.reload(current.as_deref())?;
                    self.notice = "Reloaded the latest version.".into();
                }
            }
            Char('s') if ctrl && mode == Writing::Edit => self.commit_note()?,
            Char('s')
                if ctrl
                    && matches!(
                        mode,
                        Writing::First | Writing::Words(_) | Writing::Copy | Writing::Capture
                    ) =>
            {
                self.capture(false)?
            }
            F(5) if matches!(mode, Writing::Words(_) | Writing::First) => self.capture(true)?,
            #[cfg(target_os = "macos")]
            Char('s') if ctrl && let Writing::Answer(index) = mode => {
                let (name, body) = self.input.text.split_once('\n').unwrap_or_default();
                let name = name.trim().to_owned();
                match crate::knowledge::keep(
                    &mut self.db,
                    &name,
                    &self.chat.history.turns[index],
                    body,
                ) {
                    Ok(_) => self.kept(&name)?,
                    Err((_, _, message)) => self.notice = message,
                }
            }
            _ if mode != Writing::Edit && self.input.at_field_break(key) => {}
            Tab | BackTab if mode != Writing::Edit => self.input.switch_field(),
            Char('n') if ctrl && mode != Writing::Edit && self.input.in_title() => {
                self.input.switch_field()
            }
            Char('n') if ctrl => self.input.insert("\n"),
            Enter if mode != Writing::Edit && self.input.in_title() => self.input.switch_field(),
            Enter => self.input.insert("\n"),
            PageUp | PageDown => {
                let direction = if key.code == PageUp { Up } else { Down };
                for _ in 0..self.page_size {
                    self.input.edit(direction, usize::from(width - 4));
                }
            }
            _ => {
                self.input.key(key, usize::from(width - 4));
            }
        }
        Ok(())
    }
}
