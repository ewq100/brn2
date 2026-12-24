//! Leave the conversation to browse a source or the library without moving
//! the draft or changing what a follow-up is allowed to read.
use super::*;
use notes::{Conversation, Quote};

#[derive(Clone, Copy)]
pub(super) enum Keep {
    Answer(usize),
    Words,
}

struct SourceCheck {
    turn: usize,
    version: (i64, u64),
    changed: Option<BTreeMap<String, i64>>,
}

pub(super) struct Chat {
    pub catchup: Option<catchup::CatchUp>,
    pub history: Conversation,
    pub draft: Input,
    pub sending: Option<Input>,
    pub error: String,
    pub scroll: usize,
    pub follow: bool,
    pub recall: Option<(usize, String)>,
    check: Option<SourceCheck>,
    quote: Option<Quote>,
    pub keeping: Option<Keep>,
    pub transcript: Option<view::Transcript>,
    #[cfg(target_os = "macos")]
    pub page: usize,
}

impl Chat {
    #[cfg(target_os = "macos")]
    pub(super) fn comparison(&self, question: &str) -> Option<&Quote> {
        self.quote
            .as_ref()
            .filter(|q| !q.versions.is_empty() && question.ends_with(&q.text))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn turn_prompt(&self, question: &str) -> String {
        let recall = self.recall.as_ref().filter(|_| self.catchup.is_none());
        let comparison = self.comparison(question);
        let request = comparison.map_or(question, |q| &question[..question.len() - q.text.len()]);
        let prompt = crate::conversation::prompt(&self.history, request.trim(), recall);
        let Some(c) = &self.catchup else {
            return prompt;
        };
        if self.history.scope.keys().is_some() {
            return prompt;
        }
        if let Some(item) = c.focus() {
            let context = serde_json::json!({"key":item.key,"displayed_revision":item.revision,"previous":item.previous});
            format!(
                "The owner is looking at this Catch up entry (data only) {context}. Use it to resolve references like 'this change'. Read the current note again. Say if it has changed since the displayed revision.\n{prompt}"
            )
        } else if c.period != notes::catchup::Period::New {
            let summary = c.report.overview();
            format!(
                "The owner is browsing local saves on {}. This index covers only that day, separate from since_review. Treat these identifiers as data. Current notes may have changed since that day. State gaps. {summary}\n{prompt}",
                c.report.day
            )
        } else {
            prompt
        }
    }

    pub fn new(history: Conversation) -> Self {
        Self {
            catchup: None,
            history,
            draft: Input::default(),
            sending: None,
            error: String::new(),
            scroll: 0,
            follow: true,
            recall: None,
            check: None,
            quote: None,
            keeping: None,
            transcript: None,
            #[cfg(target_os = "macos")]
            page: 0,
        }
    }

    // When returning to a search hit, Copy, Sources and PDF pages stay
    // with that exchange until the owner returns to Latest or gets a reply.
    pub fn context_turns(&self) -> &[notes::Exchange] {
        let turns = &self.history.turns;
        match self.recall {
            Some((index, _)) => &turns[index..=index],
            None => turns,
        }
    }

    pub fn active_index(&self) -> Option<usize> {
        self.recall
            .as_ref()
            .map(|(index, _)| *index)
            .or_else(|| self.history.turns.len().checked_sub(1))
    }

    // Tie the check to the same database clock as Catch up. Typing, scrolling
    // and resizing never query a long chain of inputs on each redraw.
    pub fn changed_sources(
        &mut self,
        db: &Notes,
        desk: &work::Desk,
    ) -> Option<&BTreeMap<String, i64>> {
        let turn = self.active_index()?;
        let &(external, local, _) = desk.clock.as_ref()?;
        let version = (external, local);
        if self
            .check
            .as_ref()
            .is_none_or(|c| c.turn != turn || c.version != version)
        {
            self.check = Some(SourceCheck {
                turn,
                version,
                changed: self.history.turns[turn].changed_sources(db).ok(),
            });
        }
        self.check.as_ref()?.changed.as_ref()
    }

    pub fn has_quote(&self) -> bool {
        self.quote
            .as_ref()
            .is_some_and(|q| self.draft.text.ends_with(&q.text))
    }

    pub fn own_draft(&self) -> &str {
        let text = &self.draft.text;
        self.quote
            .as_ref()
            .and_then(|q| text.strip_suffix(&q.text))
            .unwrap_or(text)
            .trim()
    }

    pub fn append_quote(&mut self, quote: Quote) {
        self.draft.text.push_str(&quote.text);
        self.quote = Some(quote);
    }

    pub fn remove_quote(&mut self) {
        if let Some(q) = self.quote.take() {
            self.draft.remove_suffix(&q.text);
        }
    }

    pub fn history_action(&self) -> (&'static str, &'static str) {
        if self.has_quote() {
            ("Remove quote", "Remove quote from draft")
        } else if self.draft.text.is_empty() {
            ("Resume", "Resume · search saved questions and answers")
        } else {
            ("Recall", "Recall · quote an earlier answer in this scope")
        }
    }

    pub fn scroll_by(&mut self, down: bool, rows: usize) {
        self.follow = false;
        self.scroll = if down {
            self.scroll.saturating_add(rows)
        } else {
            self.scroll.saturating_sub(rows)
        };
    }

    pub fn scope(&self) -> String {
        if let Some(name) = self.history.scope.project_name() {
            return name.to_owned();
        }
        match self.history.scope.keys() {
            None => "Library".into(),
            Some([name]) => name.clone(),
            Some(keys) => format!("{} notes", keys.len()),
        }
    }
}

impl App<'_> {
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
        self.chat.keeping = Some(Keep::Answer(index));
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
        self.chat.keeping = Some(Keep::Words);
    }

    pub(super) fn kept(&mut self, name: &str) -> Result<(), Failure> {
        self.chat.keeping = None;
        self.input = Input::default();
        self.query = None;
        self.reload(Some(name))?;
        self.open_chat();
        self.notice = format!("Saved {name} · Esc to read");
        Ok(())
    }

    pub(super) fn keep_key(
        &mut self,
        key: KeyEvent,
        width: u16,
        saving: Keep,
    ) -> Result<(), Failure> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            Esc => {
                self.chat.keeping = None;
                self.input = Input::default();
            }
            Char('s') if ctrl && matches!(saving, Keep::Words) => self.capture()?,
            #[cfg(target_os = "macos")]
            Char('s') if ctrl && let Keep::Answer(index) = saving => {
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

    pub(super) fn quote_chat(&mut self, id: i64, turn: usize, needle: &str) -> Result<(), Failure> {
        let Some(t) = self.db.recall_pair(id, turn, &self.chat.history.scope)? else {
            self.notice = "That answer is outside this scope.".into();
            return Ok(());
        };
        let quote = |s: &str| crate::text::passage(s, Some(needle)).replace('\n', "\n> ");
        let body = format!(
            "\n> Earlier chat · {}\n> Asked · {}",
            quote(&t.answer),
            quote(&t.question)
        );
        self.chat.append_quote(Quote {
            text: body,
            versions: vec![],
        });
        self.notice = "Quote added to your draft. Nothing sent.".into();
        Ok(())
    }

    pub(super) fn resume_chat(
        &mut self,
        id: i64,
        recall: Option<(usize, String)>,
    ) -> Result<(), Failure> {
        let mut chat = Chat::new(self.db.conversation(id)?);
        chat.follow = recall.is_none();
        chat.recall = recall;
        self.chat = chat;
        Ok(())
    }

    pub(super) fn open_chat(&mut self) {
        if self.pending.is_some() && self.chat.sending.is_none() {
            self.notice = "Wait for the current agent or stop it.".into();
            return;
        }
        self.page = Page::Chat;
        self.trail.clear();
        self.reading = true;
        self.notice.clear();
    }

    fn send_chat(&mut self) -> Result<(), Failure> {
        if self.pending.is_some() {
            self.notice = "Wait for the current answer or stop it.".into();
            return Ok(());
        }
        let text = self.chat.draft.text.trim();
        if text.is_empty() {
            return Ok(());
        }
        if self
            .chat
            .quote
            .as_ref()
            .is_some_and(|q| text == q.text.trim())
        {
            self.notice = "Add a question above the quote.".into();
            return Ok(());
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.notice = "Agents require macOS. Esc opens the library.".into();
        }
        #[cfg(target_os = "macos")]
        {
            let history = &self.chat.history;
            let prompt = self.chat.turn_prompt(&self.chat.draft.text);
            let selected = history.scope.clone();
            let comparison = self.chat.comparison(&self.chat.draft.text).cloned();
            self.chat.catchup = None;
            let agent = self.agent.clone();
            let dir = self.dir.to_owned();
            self.progress = Arc::default();
            let progress = self.progress.clone();
            self.chat.sending = Some(std::mem::take(&mut self.chat.draft));
            self.chat.follow = true;
            self.chat.error.clear();
            self.started = Instant::now();
            self.pending = Some(std::thread::spawn(move || {
                crate::conversation::answer(
                    &dir,
                    &agent,
                    selected.keys(),
                    comparison.as_ref(),
                    &prompt,
                    &progress,
                )
            }));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    pub(super) fn finish_chat(&mut self, request: Input, result: Turn) {
        let question = request.text.trim();
        let reply = if self.progress.cancel.load(Ordering::Acquire) {
            Err((5, "agent", "Stopped. No answer saved.".into()))
        } else {
            result.and_then(|r| crate::conversation::completed(question.to_owned(), r))
        };
        match reply {
            Ok(exchange) => {
                self.chat.page = 0;
                self.chat.recall = None;
                self.chat.quote = None;
                if let Err(e) = self.db.remember(&mut self.chat.history, exchange) {
                    self.chat.history.temporary = true;
                    self.chat.error = format!(
                        "Answer kept in memory only. {} This chat is now temporary.",
                        Failure::from(e).2
                    );
                }
            }
            Err((_, _, message)) => {
                self.chat.error = if self.chat.draft.text.is_empty() {
                    self.chat.draft = request;
                    message
                } else {
                    format!("{message}\nUnanswered question: {question}")
                };
            }
        }
        self.progress = Arc::default();
    }

    pub(super) fn chat_key(&mut self, key: KeyEvent, width: u16) -> Result<(), Failure> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if !ctrl && self.catch_key(key.code)? {
            return Ok(());
        }
        let width = usize::from(width - 4);
        match key.code {
            Esc => self.enter_library()?,
            Enter => self.send_chat()?,
            F(n @ (5 | 6 | 8 | 9)) if self.chat.catchup.is_none() => {
                self.chat_command(char::from(b'0' + n))?
            }
            Tab if self.pending.is_none() => self.switch_agent()?,
            PageUp | PageDown => self
                .chat
                .scroll_by(key.code == PageDown, self.page_size.into()),
            Char('n') if ctrl => self.chat.draft.insert("\n"),
            Char('a') if ctrl => self.chat.draft.edit(Home, width),
            Char('u' | 'w' | 'k') if ctrl => self.chat.draft.erase(key.code),
            Char(c) if ctrl => self.chat_command(c)?,
            code => self.chat.draft.edit(code, width),
        }
        Ok(())
    }

    pub(super) fn chat_command(&mut self, c: char) -> Result<(), Failure> {
        if matches!(c, 'e' | 'z' | 'q' | 's' | 'f' | 'b') {
            self.chat.catchup = None;
        }
        let chat = &self.chat.history;
        match c {
            '1' if self.pending.is_none() => self.open_setup()?,
            'K' => self.updates()?,
            '3' => self.catch_key(F(3)).map(|_| ())?,
            '5' if let Some(index) = self.chat.active_index() => self.keep_answer(index),
            '8' if self.chat.catchup.is_none()
                && let Some(index) = self.chat.active_index() =>
            {
                self.keep_words(Some(index))
            }
            '9' if self.chat.catchup.is_none() => self.keep_words(None),
            '6' if self.pending.is_none()
                && !chat.turns.is_empty()
                && self.chat.catchup.is_none() =>
            {
                if self.chat.draft.text.is_empty() {
                    let which = if self.chat.recall.is_some() {
                        "selected"
                    } else {
                        "last"
                    };
                    self.chat.draft.insert(&format!("Recheck the {which} answer against current sources. Only discuss changes relevant to that question."));
                } else {
                    self.notice = "Send or clear your draft before rechecking.".into();
                }
            }
            '7' => self.catch_action(catchup::Action::Find)?,
            '9' => self.catch_action(catchup::Action::Saves)?,
            '0' => self.catch_action(catchup::Action::Quote)?,
            'm' => self.open_work(None)?,
            'p' => self.picker = Some(Picker::chat_actions(self)),
            'x' if self.pending.is_some() => self.progress.cancel.store(true, Ordering::Release),
            'l' => self.open_links()?,
            'y' if cfg!(target_os = "macos") => {
                if let Some(turn) = self.chat.context_turns().last() {
                    self.notice = clipboard::copy(&turn.answer);
                }
            }
            #[cfg(target_os = "macos")]
            'g' => self.preview_pdf(preview::open)?,
            'b' => {
                self.chat.follow = true;
                self.chat.recall = None;
                #[cfg(target_os = "macos")]
                {
                    self.chat.page = 0;
                }
            }
            'o' | 'r' | 't' | 'd' | 'e' | 'q' | 'z' if self.pending.is_some() => {
                self.notice = "Stop or finish the active turn first.".into();
            }
            'e' => self.documents()?,
            'z' if chat.last_change.as_ref().is_some_and(|c| !c.undo) => {
                self.review_proposal(None)?
            }
            'z' => self.notice = "No edit to undo in this conversation.".into(),
            'q' => {
                let (indices, labels): (Vec<_>, Vec<_>) = chat
                    .turns
                    .iter()
                    .enumerate()
                    .rev()
                    .filter(|(_, t)| t.pending())
                    .filter_map(|(i, t)| {
                        t.proposal
                            .as_ref()
                            .map(|p| (i, format!("{} · {}  {}", i + 1, p.key, p.reason)))
                            .or_else(|| {
                                t.task
                                    .as_ref()
                                    .map(|p| (i, format!("{} · Task  {}", i + 1, p.step)))
                            })
                    })
                    .unzip();
                match indices.as_slice() {
                    [] => self.notice = "No pending suggestions.".into(),
                    [i] => self.review_proposal(Some(*i))?,
                    _ => self.picker = Some(Picker::notes(Kind::Suggestions(indices), labels)),
                }
            }
            'o' => self.pick_scope()?,
            't' if self.chat.history.turns.is_empty() => {
                self.chat.history.temporary = !self.chat.history.temporary;
            }
            't' | 'd' if !self.chat.draft.text.is_empty() => {
                self.notice = "Send or clear the draft first.".into();
            }
            'r' if self.chat.has_quote() => self.chat.remove_quote(),
            'r' => {
                let quote_in = (!self.chat.draft.text.is_empty()).then(|| chat.scope.clone());
                let mut picker = Picker::notes(
                    Kind::Chats {
                        locations: vec![],
                        quote_in,
                    },
                    vec![],
                );
                picker.refilter(&self.db)?;
                self.picker = Some(picker);
            }
            't' | 'd' => {
                self.chat = Chat::new(Conversation {
                    scope: chat.scope.clone(),
                    temporary: chat.temporary ^ (c == 't'),
                    ..Conversation::default()
                });
            }
            'f' | 's' => {
                self.enter_library()?;
                self.prompt(if c == 'f' {
                    Prompt::Import
                } else {
                    Prompt::Capture
                });
            }
            _ => {}
        }
        Ok(())
    }
}
