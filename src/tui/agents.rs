use super::*;

#[derive(Default)]
pub(super) struct Check {
    pub chain: Vec<notes::Input>,
    pub trace: bool,
}

impl Prompt {
    pub(super) fn panel(self) -> bool {
        matches!(
            self,
            Self::Check | Self::Refresh | Self::Details | Self::Agent(_)
        )
    }
}

pub(super) const CLIENTS: [&str; 2] = ["codex", "kiro"];

impl App {
    pub(super) fn reviewing_article(&self) -> bool {
        #[cfg(target_os = "macos")]
        return self.response.as_ref().is_some_and(|r| r.update.is_some());
        #[cfg(not(target_os = "macos"))]
        false
    }

    #[cfg(target_os = "macos")]
    pub(super) fn resolve_update(&mut self, apply: bool) -> Result<(), Failure> {
        let response = self.response.as_mut().unwrap();
        let update = response.update.take().unwrap();
        response.panel = None;
        if !apply {
            response.report = "Discarded. No changes saved.\n\n".into();
            self.select(self.index)?;
            self.notice = "Update discarded".into();
            return Ok(());
        }
        let name = update.key.clone();
        let result = update.apply(&mut self.db);
        match result {
            Ok(rev) => {
                response
                    .report
                    .push_str(&format!("Saved {name}  ·  v{rev}\n\n"));
                self.query = None;
                self.after_edit(name, Ok(Some(rev)))?;
            }
            Err((_, _, message)) => {
                response.report =
                    format!("No changes saved. {message}\nReload the article and try again.\n\n");
                response.outcome = Outcome::Failed;
                self.scroll = 0;
            }
        }
        Ok(())
    }

    pub(super) fn visible_article(&self) -> Option<(&str, &notes::Note)> {
        let note = match self.page {
            Page::Sources => self.note.as_ref(),
            Page::Note | Page::History => self.reader_note(),
            _ => None,
        }?;
        note.is_article.then_some((self.key()?, note))
    }

    pub(super) fn open_setup(&mut self) -> Result<(), Failure> {
        self.tools = crate::setup::doctor(&self.dir);
        self.agent = Agent::load(&self.db, self.agent.name)?;
        self.prompt(Prompt::Agent(self.agent.name));
        Ok(())
    }

    pub(super) fn choose_agent(&mut self) -> Result<(), Failure> {
        let mut options = vec![];
        for name in CLIENTS {
            let agent = Agent::load(&self.db, name)?;
            options.push(format!(
                "{}  ·  {}  ·  {}",
                agent.name, agent.model, agent.effort
            ));
        }
        let mut picker = Picker::notes(Kind::Client, options);
        picker.selected = CLIENTS
            .iter()
            .position(|&name| name == self.agent.name)
            .unwrap_or(0);
        self.picker = Some(picker);
        Ok(())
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
            [] => self.db.reset_agent(self.agent.name)?,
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

    pub(super) fn preview_check(&mut self) -> Result<(), Failure> {
        let Some((key, note)) = self.visible_article() else {
            return Ok(());
        };
        let mut chain = self.db.evidence_chain(key, note.revision)?;
        if chain.len() == note.inputs.len()
            && chain
                .iter()
                .zip(&note.inputs)
                .all(|(a, b)| a.pages == b.pages)
        {
            chain.clear();
        }
        self.check = Check {
            chain,
            trace: false,
        };
        self.agent = Agent::load(&self.db, self.agent.name)?;
        self.prompt(Prompt::Check);
        Ok(())
    }

    pub(super) fn review_key(&mut self, mode: Prompt, key: KeyCode) -> Result<(), Failure> {
        #[cfg(target_os = "macos")]
        if self.confirmation.is_some() {
            match key {
                Esc | Backspace => {
                    self.confirmation = None;
                    self.scroll = 0;
                }
                Char('S') => {
                    let (change, _) = self.confirmation.take().unwrap();
                    let name = change.key.clone();
                    self.prompt = None;
                    let result = change.apply(&mut self.db).map(Some);
                    self.after_edit(name, result)?;
                }
                _ => {
                    scroll_key(&mut self.scroll, key, self.page_size);
                }
            }
            return Ok(());
        }
        match key {
            Esc | Backspace => {
                self.prompt = None;
                self.scroll = self.before_panel;
            }
            _ if scroll_key(&mut self.scroll, key, self.page_size) => {}
            F(1) if mode != Prompt::Details => self.choose_agent()?,
            Char('t') if mode == Prompt::Check && !self.check.chain.is_empty() => {
                self.check.trace = !self.check.trace;
                self.scroll = 0;
            }
            #[cfg(target_os = "macos")]
            Char('w') if mode == Prompt::Refresh && self.original_sources() => {
                if let Some((name, note)) = self.visible_article() {
                    let change = crate::knowledge::Update::keep_wording(&self.db, name, note)?;
                    let lines = view::confirmation(&self.db, note, &change)?;
                    self.confirmation = Some((change, lines.into()));
                    self.scroll = 0;
                }
            }
            Char('o') if mode == Prompt::Refresh => self.choose_sources()?,
            #[cfg(target_os = "macos")]
            Enter if mode == Prompt::Refresh => {
                let Some((key, note)) = self.visible_article() else {
                    return Ok(());
                };
                let (key, rev) = (key.to_owned(), note.revision);
                let selected = self.source_choice.clone();
                let question = "Correct this article in place. Keep its language, structure and length. Change only unsupported or outdated claims and their citations. Cite every selected source. Omit citations outside this selection.".to_string();
                let job = self.investigate(selected, Some(key.clone()), Some(rev), question)?;
                self.answer = format!("Update article  ·  {key}@{rev}  ·  {}\n\n", self.agent.name);
                self.begin_response(job);
            }
            #[cfg(target_os = "macos")]
            Enter if mode == Prompt::Check => {
                let trace = self.check.trace;
                let Some((key, note)) = self.visible_article() else {
                    return Ok(());
                };
                let (key, rev) = (key.to_owned(), note.revision);
                self.answer = format!(
                    "Check facts  ·  {key}@{rev}  ·  {}  ·  Read only\n\n",
                    self.agent.name
                );
                let job = self.spawn_agent(move |dir, agent, progress| {
                    crate::knowledge::fact_check(dir, agent, &key, Some(rev), trace, progress)
                });
                self.begin_response(job);
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn can_refresh(&self) -> bool {
        cfg!(target_os = "macos")
            && self.pending.is_none()
            && self.page != Page::History
            && self
                .visible_article()
                .is_some_and(|(_, note)| !note.inputs.is_empty())
    }

    pub(super) fn original_sources(&self) -> bool {
        self.note.as_ref().is_some_and(|note| {
            self.source_choice.len() == note.inputs.len()
                && note
                    .inputs
                    .iter()
                    .all(|i| self.source_choice.get(&i.key) == Some(&i.current))
        })
    }

    fn choose_sources(&mut self) -> Result<(), Failure> {
        let Some((name, article)) = self.visible_article() else {
            return Ok(());
        };
        let replies = article
            .later_replies
            .iter()
            .map(|m| (m.key.clone(), m.revision))
            .collect();
        let keys = self.source_choice.keys().cloned().collect();
        let mut entries = self.db.keys()?;
        entries.retain(|k| k != name);
        self.picker = Some(Picker::checklist(
            picker::Selection::Sources(replies),
            keys,
            entries,
        ));
        Ok(())
    }

    pub(super) fn review_input_first(&mut self) -> Result<bool, Failure> {
        let (Some(name), Some(note)) = (self.key(), &self.note) else {
            return Ok(false);
        };
        // A summary may depend on another summary. Show the first one
        // needing work, without giving a client access to the whole chain.
        for source in note.inputs.iter().filter(|i| i.stale) {
            let (now, stale) = self.db.evidence_status(&source.key, source.current)?;
            if stale && now == source.current {
                let message = format!("Review {} before {name}", source.key);
                let key = source.key.clone();
                self.query = None;
                self.reload(Some(&key))?;
                self.open_sources();
                self.notice = message;
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn refresh_article(&mut self, choose: bool) -> Result<(), Failure> {
        if !choose && self.review_input_first()? {
            return Ok(());
        }
        let Some((_, article)) = self.visible_article() else {
            return Ok(());
        };
        self.source_choice = article
            .inputs
            .iter()
            .map(|i| (i.key.clone(), i.current))
            .collect();
        self.agent = Agent::load(&self.db, self.agent.name)?;
        self.prompt(Prompt::Refresh);
        if choose {
            self.choose_sources()?;
        }
        Ok(())
    }

    // Every request gets fresh cancellation and streaming state and the
    // exact model settings visible when the owner submitted it.
    #[cfg(target_os = "macos")]
    pub(super) fn spawn_agent(
        &mut self,
        run: impl FnOnce(&Path, &Agent, &crate::agent::Progress) -> Turn + Send + 'static,
    ) -> JoinHandle<Turn> {
        let dir = self.dir.clone();
        let agent = self.agent.clone();
        self.started = Instant::now();
        self.progress = Arc::default();
        let progress = self.progress.clone();
        std::thread::spawn(move || run(&dir, &agent, &progress))
    }

    #[cfg(target_os = "macos")]
    fn investigate(
        &mut self,
        selected: BTreeMap<String, i64>,
        target: Option<String>,
        expected: Option<i64>,
        question: String,
    ) -> Result<JoinHandle<Turn>, Failure> {
        let keys = selected.keys().cloned().collect::<Vec<_>>();
        let (article, notes) = if let Some(key) = target {
            let (article, notes) =
                crate::knowledge::Article::prepare(&mut self.db, &key, &keys, &question, expected)?;
            (Some(article), notes)
        } else {
            (None, self.db.snapshot(&keys)?)
        };
        for (key, revision) in selected {
            if notes.revision(&key) != Some(revision) {
                return Err((
                    3,
                    "stale",
                    format!("{key} changed. Esc to go back, R to reload, then reopen."),
                ));
            }
        }
        let writing = article.is_some();
        let question = article
            .as_ref()
            .map(|a| a.prompt(&question))
            .unwrap_or(question);
        self.article = article;
        Ok(self.spawn_agent(move |dir, agent, progress| {
            use crate::investigation::{Request, run};
            let request = if writing {
                Request::Article(&keys, notes)
            } else {
                Request::Ask(&keys, notes)
            };
            run(dir, agent, request, &question, progress)
        }))
    }
    #[cfg(target_os = "macos")]
    pub(super) fn start_turn(&mut self, job: JoinHandle<Turn>) {
        // Keep the owner's editor contents, never the expanded article prompt.
        let request = self.take_question();
        self.answer = format!(
            "{}  ·  {}\n\n{}\n\n",
            self.agent.name,
            request.scope.join(", "),
            request.input.text.trim()
        );
        // A new answer replaces the retry shortcut, not an unsent
        // request from another selection.
        if let Some(previous) = self.retry.take()
            && !previous.input.text.is_empty()
        {
            self.paused.push(previous);
        }
        self.submitted = Some(request);
        self.begin_response(job);
    }

    #[cfg(target_os = "macos")]
    pub(super) fn begin_response(&mut self, job: JoinHandle<Turn>) {
        self.response = None;
        self.opened.clear();
        self.preview.answer.clear();
        self.preview.index = 0;
        self.pending = Some(job);
        self.prompt = None;
        self.page = Page::Answer;
        self.reading = true;
        self.scroll = 0;
    }

    pub(super) fn ask(&mut self, question: String) -> Result<(), Failure> {
        #[cfg(target_os = "macos")]
        {
            let job =
                self.investigate(self.selected(), self.article_key.clone(), None, question)?;
            self.start_turn(job);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = question;
            self.prompt = None;
            self.notice = "Agents require macOS.".into();
        }
        Ok(())
    }

    pub(super) fn finish(&mut self) -> bool {
        let Some(turn) = self.pending.take_if(|job| job.is_finished()) else {
            return self.finish_copy();
        };
        let result = turn
            .join()
            .unwrap_or_else(|_| Err((5, "agent", "Agent stopped unexpectedly.".into())));
        #[cfg(target_os = "macos")]
        if let Some(request) = self.chat.sending.take() {
            self.finish_chat(request, result);
            return true;
        }

        self.opened.clear();
        let request = self.submitted.take();
        let mut response = Response {
            panel: None,
            #[cfg(target_os = "macos")]
            update: None,
            editable: request.is_some(),
            follow_up: None,
            outcome: Outcome::Ready,
            elapsed: self.started.elapsed(),
            body: String::new(),
            report: String::new(),
        };
        #[cfg(target_os = "macos")]
        let article = self.article.take();
        if self.progress.cancel.load(Ordering::Acquire) {
            response.outcome = Outcome::Stopped;
            self.answer.push_str("Stopped.");
            if request.is_some() {
                self.retry = request;
            }
        } else {
            #[cfg(target_os = "macos")]
            let result = result.and_then(|mut reply| {
                if let Some(article) = article {
                    if article.base() == 0 {
                        return article.save(&mut self.db, reply);
                    }
                    response.update = article.review(&mut self.db, &mut reply)?;
                }
                Ok(reply)
            });
            match result {
                Ok(reply) => self.accept_response(&mut response, reply, request),
                Err((_, _, message)) => {
                    response.outcome = Outcome::Failed;
                    self.answer.push_str(&message);
                    if let Some(request) = request {
                        let hint = match &request.article {
                            Some(key) => format!("w  Enter “{key}” to edit the instruction"),
                            None => "a  Edit question".into(),
                        };
                        self.answer
                            .push_str(&format!("\n\nWith the same notes selected · {hint}"));
                        self.retry = Some(request);
                    }
                }
            }
        }
        self.response = Some(response);
        if self.page == Page::Answer && self.prompt.is_none() {
            self.scroll = 0;
        }
        true
    }

    fn accept_response(
        &mut self,
        response: &mut Response,
        reply: serde_json::Value,
        request: Option<Question>,
    ) {
        #[cfg(not(target_os = "macos"))]
        let _ = request;
        if let Some(warnings) = reply["warnings"].as_array() {
            for warning in warnings.iter().filter_map(|s| s.as_str()) {
                response.report.push_str(&format!("{warning}\n\n"));
            }
        }
        if let Some(key) = reply["key"].as_str() {
            if reply["changed"] == true {
                let rev = reply["revision"].as_i64().unwrap();
                self.undo = (rev > 1).then(|| (key.to_owned(), rev));
                response
                    .report
                    .push_str(&format!("Saved {key}  ·  v{rev}\n\n"));
                if self.page == Page::Answer && self.prompt.is_none() && self.picker.is_none() {
                    self.query = None;
                    if let Err((_, _, message)) = self.reload(Some(key)) {
                        self.notice = message;
                    }
                    self.page = Page::Answer;
                    self.reading = true;
                }
            } else {
                response.report.push_str("No change saved.\n");
            }
        }
        self.record_evidence(&reply);
        response.body = reply["answer"].as_str().unwrap_or_default().to_owned();
        // Only the explicit Follow up action carries a one-off
        // question into chat. It keeps its original access.
        #[cfg(target_os = "macos")]
        if let Some(q) = request
            && q.article.is_none()
            && let Ok(exchange) = crate::conversation::completed(q.input.text, reply)
        {
            response.follow_up = Some(notes::Conversation {
                scope: notes::ChatScope::Notes(q.scope),
                temporary: true,
                turns: vec![exchange],
                ..Default::default()
            });
        }
    }

    fn record_evidence(&mut self, reply: &serde_json::Value) {
        if let (Some(model), Some(route)) = (reply["model"].as_str(), reply["route"].as_str()) {
            let effort = reply["effort"].as_str().unwrap_or("unknown");
            self.answer
                .push_str(&format!("{model}  ·  {effort} effort  ·  {route}\n"));
        }
        // Only the local investigation log can supply answer links.
        for item in reply["opened"].as_array().into_iter().flatten() {
            if let (Some(key), Some(revision)) = (item["key"].as_str(), item["revision"].as_i64())
                && revision > 0
                && !key.is_empty()
            {
                self.opened.push((key.to_owned(), revision));
            }
        }
        if !self.opened.is_empty() {
            self.answer.push_str("Opened");
            for (key, revision) in &self.opened {
                self.answer.push_str(&format!("  {key}@{revision}"));
            }
        }
        if let Some(pages) = reply["pages"].as_array() {
            #[cfg(target_os = "macos")]
            self.preview.record(pages);
            self.answer
                .push_str("\nv  View inspected page · press again for next");
            for p in pages {
                self.answer.push_str(&format!(
                    "\nViewed  {}@{}  ·  page {}",
                    p["key"].as_str().unwrap_or("?"),
                    p["revision"],
                    p["page"]
                ));
                if let Some(email) = p.get("email") {
                    self.answer.push_str(&format!(
                        "  ·  {}@{} attachment {}",
                        email["key"].as_str().unwrap_or("?"),
                        email["revision"],
                        p["attachment"]
                    ));
                }
            }
        }
    }
}
