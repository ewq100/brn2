use super::*;

impl Prompt {
    pub(super) fn panel(self) -> bool {
        matches!(self, Self::Check | Self::Details | Self::Agent(_))
    }
}

impl App<'_> {
    pub(super) fn visible_article(&self) -> Option<(&str, &notes::Note)> {
        let note = match self.page {
            Page::Note | Page::Sources => self.note.as_ref(),
            Page::History => self.history.as_ref(),
            _ => None,
        }?;
        note.is_article.then_some((self.key()?, note))
    }

    pub(super) fn switch_agent(&mut self) -> Result<(), Failure> {
        let other = if self.agent.name == "codex" {
            "kiro"
        } else {
            "codex"
        };
        self.agent = Agent::load(&self.db, other)?;
        Ok(())
    }

    pub(super) fn agent_input(&self) -> Input {
        let mut input = Input::default();
        input.insert(&format!("{} {}", self.agent.model, self.agent.effort));
        input
    }

    pub(super) fn save_agent(&mut self) -> Result<(), Failure> {
        let values = self.input.text.split_whitespace().collect::<Vec<_>>();
        match values.as_slice() {
            [] => self.db.reset_agent(self.agent.name).map_err(storage)?,
            [model, effort] => {
                Agent {
                    name: self.agent.name,
                    model: model.to_string(),
                    effort: effort.to_string(),
                }
                .save(&self.db)?;
            }
            _ => {
                return Err((
                    2,
                    "input",
                    "Enter a model ID and effort, separated by a space.".into(),
                ));
            }
        }
        self.agent = Agent::load(&self.db, self.agent.name)?;
        self.notice = format!(
            "Saved {}  ·  {}  ·  {}",
            self.agent.name, self.agent.model, self.agent.effort
        );
        self.prompt = None;
        self.scroll = self.before_panel;
        Ok(())
    }

    pub(super) fn review_key(&mut self, mode: Prompt, key: KeyCode) -> Result<(), Failure> {
        match key {
            Esc | Backspace => {
                self.prompt = None;
                self.scroll = self.before_panel;
            }
            Up | Char('k') => self.scroll = self.scroll.saturating_sub(1),
            Down | Char('j') => self.scroll = self.scroll.saturating_add(1),
            PageUp => self.scroll = self.scroll.saturating_sub(self.page_size.into()),
            PageDown => self.scroll = self.scroll.saturating_add(self.page_size.into()),
            Home => self.scroll = 0,
            End => self.scroll = usize::MAX,
            Tab if mode == Prompt::Check => self.switch_agent()?,
            #[cfg(target_os = "macos")]
            Enter if mode == Prompt::Check => {
                let Some((key, note)) = self.visible_article() else {
                    return Ok(());
                };
                let (key, rev) = (key.to_owned(), note.revision);
                let dir = self.dir.to_owned();
                let agent = self.agent.clone();
                self.cancel.store(false, Ordering::Relaxed);
                let stop = Arc::clone(&self.cancel);
                self.answer = format!(
                    "Check facts  ·  {key}@{rev}  ·  {}  ·  Read only\n\n",
                    agent.name
                );
                self.begin_response(std::thread::spawn(move || {
                    crate::knowledge::fact_check(&dir, &agent, &key, Some(rev), &stop)
                }));
            }
            _ => {}
        }
        Ok(())
    }
}
