//! One local editor for corrections, copies and material saved from a conversation.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Writing {
    Answer(usize),
    First,
    Words,
    Edit,
    Copy,
}

impl App {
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
                    self.notice =
                        "Note or sources changed. Save a copy or cancel and reload.".into();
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
        let name = name.trim().to_owned();
        if name.is_empty() || body.trim().is_empty() {
            self.notice = "Enter a name, then text on line 2.".into();
            return Ok(());
        }
        match self.db.capture(&name, body, pin) {
            Ok(_) if self.page == Page::Chat => {
                if self.prompt == Some(Prompt::Write(Writing::First)) {
                    self.chat.draft = Input::default();
                    self.chat.local_draft = false;
                }
                self.kept(&name)?;
                if pin {
                    self.notice = "Pinned for Library questions.".into();
                }
            }
            Ok(rev) => {
                self.prompt = None;
                self.query = None;
                self.input = Input::default();
                self.after_edit(name, Ok(Some(rev)))?;
            }
            Err(notes::Error::Stale(_)) => {
                self.notice = "Name taken. Edit line 1 to rename.".into()
            }
            Err(e @ notes::Error::PinsFull) => self.notice = Failure::from(e).2,
            Err(e) => return Err(e.into()),
        }
        Ok(())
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
        self.input = Input::default();
        self.input.text = format!("\n{}", turn.answer.trim());
        self.prompt = Some(Prompt::Write(Writing::Answer(index)));
    }

    pub(super) fn keep_words(&mut self, index: Option<usize>) {
        if self.pending.is_some() {
            return;
        }
        let words = if let Some(i) = index {
            let turn = &self.chat.history.turns[i];
            turn.comparison
                .as_ref()
                .and_then(|q| turn.question.strip_suffix(q.text.trim_end()))
                .unwrap_or(&turn.question)
                .trim()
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
        self.prompt = Some(Prompt::Write(Writing::Words));
    }

    fn kept(&mut self, name: &str) -> Result<(), Failure> {
        self.prompt = None;
        self.input = Input::default();
        self.query = None;
        self.reload(Some(name))?;
        self.open_chat();
        self.notice = format!("Saved {name} · Esc to read");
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
            Esc if mode == Writing::Edit
                && warning != Some(Warning::Discard)
                && self
                    .note
                    .as_ref()
                    .is_some_and(|n| n.text != self.input.text) =>
            {
                self.warning = Some(Warning::Discard);
                self.notice = "Press Esc again to discard your edit.".into();
            }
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
            }
            Char('s') if ctrl && mode == Writing::Edit => self.commit_note()?,
            Char('s')
                if ctrl && matches!(mode, Writing::First | Writing::Words | Writing::Copy) =>
            {
                self.capture(false)?
            }
            F(5) if matches!(mode, Writing::Words | Writing::First) => self.capture(true)?,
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
