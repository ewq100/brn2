//! Full-screen owner workspace. Same notes, editor and agent calls as the CLI.
mod agents;
mod catchup;
mod chat;
mod clipboard;
mod imports;
mod input;
mod links;
mod picker;
#[cfg(target_os = "macos")]
mod preview;
mod review;
use crate::text as search;
mod view;
mod work;
use crate::{Edit, Failure, Notes, agent::Agent, input_error, notes, shell, storage};
use input::Input;
use picker::{Kind, Picker};
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyCode::*, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent,
        MouseEventKind,
    },
    execute,
    terminal::{EnterAlternateScreen, enable_raw_mode},
};
use std::{
    collections::BTreeMap,
    io::{IsTerminal, stdout},
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    thread::JoinHandle,
    time::{Duration, Instant},
};

#[derive(PartialEq, Copy, Clone)]
enum Page {
    Chat,
    Note,
    Sources,
    History,
    Linked,
    Inbox,
    Answer,
    Help,
}

#[derive(PartialEq, Copy, Clone)]
enum Prompt {
    #[cfg(target_os = "macos")]
    PdfPage(usize),
    Import,
    Search,
    Create,
    Capture,
    Article,
    Ask,
    Agent(&'static str),
    Check,
    Details,
}

struct Question {
    scope: Vec<String>,
    article: Option<String>,
    input: Input,
}

#[derive(PartialEq)]
enum Warning {
    Discard,
    Quit,
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Ready,
    Failed,
    Stopped,
}

struct Response {
    editable: bool,
    follow_up: Option<notes::Conversation>,
    outcome: Outcome,
    elapsed: Duration,
    body: String,
    report: String,
}

type Turn = Result<serde_json::Value, Failure>;

struct App<'a> {
    dir: &'a Path,
    db: Notes,
    inbox: PathBuf,
    imports: Option<crate::inbox::watch::Watch>,
    last_import: String,
    inbox_changed: bool,
    #[cfg(target_os = "macos")]
    preview: preview::Preview,
    keys: Vec<String>,
    attention: usize,
    recent: usize,
    brief: Option<String>,
    query: Option<String>,
    index: usize,
    note: Option<notes::Note>,
    page: Page,
    chat: chat::Chat,
    work: work::Desk,
    review: Option<review::Review>,
    reading: bool,
    picker: Option<Picker>,
    history: Option<notes::Note>,
    trail: Vec<links::Visit>,
    sidebar: bool,
    markdown: bool,
    light: bool,
    mouse: bool,
    targets: Vec<(ratatui::layout::Rect, view::Target)>,
    started: Instant,
    page_size: u16,
    scroll: usize,
    prompt: Option<Prompt>,
    before_panel: usize,
    input: Input,
    draft: Input,
    question: Option<Question>,
    submitted: Option<Question>,
    retry: Option<Question>,
    warning: Option<Warning>,
    hit: usize,
    hits: usize,
    follow_hit: bool,
    full_sources: bool,
    sources: ratatui::text::Text<'static>,
    notice: String,
    undo: Option<(String, i64)>,
    marked: BTreeMap<String, i64>,
    agent: Agent,
    pending: Option<JoinHandle<Turn>>,
    progress: Arc<crate::agent::Progress>,
    answer: String,
    response: Option<Response>,
    opened: Vec<(String, i64)>,
    article_key: Option<String>,
    #[cfg(target_os = "macos")]
    article: Option<crate::knowledge::Article>,
}

impl<'a> App<'a> {
    fn open(dir: &'a Path) -> Result<Self, Failure> {
        let db = Notes::open(dir).map_err(storage)?;
        let mut app = Self {
            dir,
            agent: Agent::load(&db, "codex")?,
            db,
            inbox: dir.join("Inbox"),
            imports: None,
            last_import: String::new(),
            inbox_changed: false,
            #[cfg(target_os = "macos")]
            preview: preview::Preview::default(),
            keys: vec![],
            attention: 0,
            recent: 0,
            brief: None,
            query: None,
            index: 0,
            note: None,
            page: Page::Note,
            chat: chat::Chat::new(Default::default()),
            work: work::Desk::default(),
            review: None,
            reading: false,
            picker: None,
            history: None,
            trail: vec![],
            sidebar: true,
            markdown: true,
            light: false,
            mouse: true,
            targets: vec![],
            started: Instant::now(),
            page_size: 1,
            scroll: 0,
            prompt: None,
            before_panel: 0,
            input: Input::default(),
            draft: Input::default(),
            question: None,
            submitted: None,
            retry: None,
            warning: None,
            hit: 0,
            hits: 0,
            follow_hit: true,
            full_sources: false,
            sources: Default::default(),
            notice: String::new(),
            undo: None,
            marked: BTreeMap::new(),
            pending: None,
            progress: Arc::default(),
            answer: String::new(),
            response: None,
            opened: vec![],
            article_key: None,
            #[cfg(target_os = "macos")]
            article: None,
        };
        app.reload(None)?;
        Ok(app)
    }

    fn key(&self) -> Option<&str> {
        self.keys.get(self.index).map(String::as_str)
    }

    fn pdf_pages(&self) -> Option<usize> {
        let pages = self.reader_note()?.pdf?.pages;
        (cfg!(target_os = "macos") && pages > 0).then_some(pages)
    }

    fn reload(&mut self, prefer: Option<&str>) -> Result<(), Failure> {
        self.work.reload(&self.db, None)?;
        self.inbox_changed = false;
        let (mut keys, count) = if let Some(q) = &self.query {
            (
                self.db
                    .search(q)
                    .map_err(storage)?
                    .into_iter()
                    .map(|(k, _)| k)
                    .collect(),
                0,
            )
        } else {
            let mut keys: Vec<_> = self
                .db
                .attention()
                .map_err(storage)?
                .into_keys()
                .map(|(k, _)| k)
                .collect();
            let count = keys.len();
            for (key, _) in self.db.recent().map_err(storage)? {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
            (keys, count)
        };
        self.recent = keys.len() - count;
        self.brief = if self.query.is_some() {
            None
        } else {
            match self.db.read("brief", None) {
                Ok(note) => {
                    if !keys.iter().any(|key| key == "brief") {
                        keys.push("brief".into());
                    }
                    Some(note.text)
                }
                Err(notes::Error::Missing) => None,
                Err(e) => return Err(storage(e)),
            }
        };
        self.keys = keys;
        self.attention = count;
        let index = prefer
            .and_then(|key| self.keys.iter().position(|k| k == key))
            .unwrap_or(0);
        self.select(index)
    }

    fn select(&mut self, index: usize) -> Result<(), Failure> {
        self.index = index.min(self.keys.len().saturating_sub(1));
        self.page = Page::Note;
        self.scroll = 0;
        self.reading = false;
        self.hit = 0;
        self.hits = 0;
        self.follow_hit = true;
        self.sources = Default::default();
        self.history = None;
        self.trail.clear();
        self.note = None;
        if let Some(key) = self.keys.get(self.index) {
            self.note = Some(self.db.read(key, None).map_err(storage)?);
        }
        Ok(())
    }

    fn selected(&self) -> BTreeMap<String, i64> {
        if self.marked.is_empty() {
            self.key()
                .zip(self.note.as_ref())
                .map(|(key, n)| (key.to_owned(), n.revision))
                .into_iter()
                .collect()
        } else {
            self.marked.clone()
        }
    }

    fn scope(&self) -> Vec<String> {
        self.selected().into_keys().collect()
    }

    fn take_question(&mut self) -> Question {
        Question {
            scope: self.scope(),
            article: self.article_key.take(),
            input: std::mem::take(&mut self.input),
        }
    }

    #[cfg(target_os = "macos")]
    fn start_turn(&mut self, job: JoinHandle<Turn>) {
        // Keep the owner's editor contents, never the expanded article prompt.
        let request = self.take_question();
        self.answer = format!(
            "{}  ·  {}\n\n{}\n\n",
            self.agent.name,
            request.scope.join(", "),
            request.input.text.trim()
        );
        // Ctrl+O may have changed the selection since the editor opened.
        self.question
            .take_if(|q| q.scope == request.scope && q.article == request.article);
        self.retry = None;
        self.submitted = Some(request);
        self.begin_response(job);
    }

    #[cfg(target_os = "macos")]
    fn begin_response(&mut self, job: JoinHandle<Turn>) {
        self.response = None;
        self.opened.clear();
        self.preview.answer.clear();
        self.preview.index = 0;
        self.started = Instant::now();
        self.pending = Some(job);
        self.prompt = None;
        self.page = Page::Answer;
        self.reading = true;
        self.scroll = 0;
    }

    fn ask(&mut self, question: String) -> Result<(), Failure> {
        #[cfg(target_os = "macos")]
        {
            let selected = self.selected();
            let keys = self.scope();
            let notes = self.db.snapshot(&keys).map_err(storage)?;
            for ((key, revision), note) in selected.iter().zip(&notes) {
                if *revision != note.revision {
                    return Err((
                        3,
                        "stale",
                        format!("{key} changed. Esc to pause, R to reload, then reopen."),
                    ));
                }
            }
            self.article = self
                .article_key
                .as_deref()
                .map(|key| crate::knowledge::Article::prepare(&mut self.db, key, &keys, &question))
                .transpose()?;
            let agent = self.agent.clone();
            let dir = self.dir.to_owned();
            let skill = self
                .article
                .as_ref()
                .map(|_| crate::knowledge::WRITING_SKILL);
            let question = self
                .article
                .as_ref()
                .map(|article| article.prompt.clone())
                .unwrap_or(question);
            self.progress = Arc::default();
            let progress = Arc::clone(&self.progress);
            self.start_turn(std::thread::spawn(move || {
                crate::investigation::ask_cancellable(
                    &dir,
                    &agent,
                    crate::investigation::Evidence::Pinned(&keys, notes),
                    &question,
                    &progress,
                    skill,
                )
            }));
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = question;
            self.prompt = None;
            self.notice = "Agents require macOS.".into();
        }
        Ok(())
    }

    fn finish(&mut self) -> bool {
        if let Some(turn) = self.pending.take_if(|job| job.is_finished()) {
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
            #[cfg(target_os = "macos")]
            let article = self.article.take();
            let mut response = Response {
                editable: request.is_some(),
                follow_up: None,
                outcome: Outcome::Ready,
                elapsed: self.started.elapsed(),
                body: String::new(),
                report: String::new(),
            };
            if self.progress.cancel.load(Ordering::Relaxed) {
                response.outcome = Outcome::Stopped;
                self.answer.push_str("Stopped.");
                if let Some(request) = request {
                    self.retry = Some(request);
                }
            } else {
                #[cfg(target_os = "macos")]
                let result = match article {
                    Some(article) => result.and_then(|reply| article.save(&mut self.db, reply)),
                    None => result,
                };
                match result {
                    Ok(reply) => {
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
                                if self.page == Page::Answer
                                    && self.prompt.is_none()
                                    && self.picker.is_none()
                                {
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
                        if let (Some(model), Some(route)) =
                            (reply["model"].as_str(), reply["route"].as_str())
                        {
                            let effort = reply["effort"].as_str().unwrap_or("unknown");
                            self.answer
                                .push_str(&format!("{model}  ·  {effort} effort  ·  {route}\n"));
                        }
                        // Only the local investigation log can supply answer links.
                        for item in reply["opened"].as_array().into_iter().flatten() {
                            if let (Some(key), Some(revision)) =
                                (item["key"].as_str(), item["revision"].as_i64())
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
                        response.body = reply["answer"].as_str().unwrap_or_default().to_owned();
                        // Only the explicit Follow up action carries a one-off
                        // question into chat. It keeps its original access.
                        #[cfg(target_os = "macos")]
                        if let Some(q) = request
                            && q.article.is_none()
                            && let Ok(exchange) =
                                crate::conversation::completed(q.input.text, reply)
                        {
                            response.follow_up = Some(notes::Conversation {
                                selection: Some(q.scope),
                                temporary: true,
                                turns: vec![exchange],
                                ..Default::default()
                            });
                        }
                    }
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
            return true;
        }
        false
    }

    fn stopping(&self) -> bool {
        self.pending.is_some() && self.progress.cancel.load(Ordering::Relaxed)
    }

    fn copy_body(&self) -> Option<&str> {
        if self.page == Page::Answer {
            return self
                .response
                .as_ref()
                .map(|r| r.body.as_str())
                .filter(|s| !s.is_empty());
        }
        self.reader_note().map(|n| n.text.as_str())
    }

    fn editable_request(&self) -> Option<&Question> {
        self.retry.as_ref().filter(|q| {
            self.page == Page::Answer
                && self
                    .response
                    .as_ref()
                    .is_some_and(|r| r.editable && r.outcome != Outcome::Ready)
                && q.scope == self.scope()
                && !q.input.text.is_empty()
        })
    }

    fn prompt(&mut self, mode: Prompt) {
        if mode.panel() {
            self.before_panel = self.scroll;
            self.scroll = 0;
        }
        self.input = match mode {
            Prompt::Agent(_) => self.agent_input(),
            Prompt::Capture => std::mem::take(&mut self.draft),
            Prompt::Ask => {
                let scope = self.scope();
                let matches = |q: &Question| q.scope == scope && q.article == self.article_key;
                if let Some(q) = self.retry.as_mut().filter(|q| matches(q)) {
                    // Keep the retry's identity so Esc can pause it in its own slot.
                    std::mem::take(&mut q.input)
                } else {
                    self.question
                        .take_if(|q| matches(q))
                        .map(|q| q.input)
                        .unwrap_or_default()
                }
            }
            _ => Input::default(),
        };
        self.prompt = Some(mode);
        if mode == Prompt::Ask {
            self.scroll = 0;
        }
    }

    fn paste(&mut self, text: &str) {
        if matches!(self.prompt, Some(Prompt::Check | Prompt::Details)) {
            return;
        }
        self.warning = None;
        self.notice.clear();
        let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
        text.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
        if self.review.is_none()
            && self.page != Page::Chat
            && !matches!(self.prompt, Some(Prompt::Ask | Prompt::Capture))
        {
            text = text.replace(['\n', '\t'], " ");
        }
        if let Some(picker) = &mut self.picker {
            picker.filter.insert(&text.replace(['\n', '\t'], " "));
            if let Err((_, _, message)) = picker.refilter(&self.db) {
                self.picker = None;
                self.notice = message;
            }
        } else if self.in_work() {
            if let Some(form) = self.work.form.as_mut() {
                form.paste(&text);
            }
        } else if let Some(review) = &mut self.review {
            if review.editing {
                review.input_mut().insert(&text);
            }
        } else if self.page == Page::Chat {
            self.chat.draft.insert(&text);
        } else {
            self.input.insert(&text);
        }
    }

    fn unsaved_capture(&self) -> bool {
        !self.draft.text.is_empty()
            || (self.prompt == Some(Prompt::Capture) && !self.input.text.is_empty())
    }

    fn can_quit(&mut self) -> bool {
        let editing = self.review.as_ref().is_some_and(review::Review::dirty) || self.work.dirty();
        if (!self.unsaved_capture() && self.chat.draft.text.is_empty() && !editing)
            || self.warning == Some(Warning::Quit)
        {
            return true;
        }
        self.warning = Some(Warning::Quit);
        self.notice = if editing {
            "Unsaved edit. Quit again to discard."
        } else if self.unsaved_capture() {
            "Unsaved capture. Quit again to discard."
        } else {
            "Unsent question. Quit again to discard."
        }
        .into();
        false
    }

    fn capture(&mut self) -> Result<(), Failure> {
        let (name, body) = self.input.text.split_once('\n').unwrap_or_default();
        let name = name.trim().to_owned();
        if name.is_empty() || body.trim().is_empty() {
            self.notice = "Enter a name, then text on line 2.".into();
            return Ok(());
        }
        let edit = Edit::Save {
            body: body.to_owned(),
            file: None,
        };
        match self.db.edit(&name, 0, edit, &[]) {
            Ok(rev) => {
                self.prompt = None;
                self.query = None;
                self.input = Input::default();
                self.after_edit(name, Ok(Some(rev)))?;
            }
            Err(notes::Error::Stale(_)) => {
                self.notice = "Name taken. Edit line 1 to rename.".into()
            }
            Err(e) => return Err(storage(e)),
        }
        Ok(())
    }

    fn browse_revision(&mut self, step: i64) -> Result<(), Failure> {
        let Some(note) = &self.note else {
            return Ok(());
        };
        let from = if self.page == Page::History {
            self.history.as_ref().map_or(note.revision, |n| n.revision)
        } else {
            note.revision
        };
        let rev = (from + step).clamp(1, note.revision);
        let key = self.keys[self.index].clone();
        self.history = Some(self.db.read(&key, Some(rev)).map_err(storage)?);
        self.page = Page::History;
        self.reading = true;
        self.scroll = 0;
        Ok(())
    }

    fn choose(&mut self) -> Result<Option<KeyCode>, Failure> {
        let picker = self.picker.as_ref().unwrap();
        let Some((name, shortcut)) = picker.entry(picker.selected).cloned() else {
            return Ok(None);
        };
        let picker = self.picker.take().unwrap();
        match picker.kind {
            Kind::Commands => return Ok(shortcut.map(Char)),
            Kind::ChatActions => {
                if let Some(key) = shortcut {
                    self.chat_command(key)?;
                }
            }
            Kind::Chats(locations) => {
                let (id, turn) = locations[picker.matches[picker.selected]];
                self.resume_chat(
                    id,
                    turn.map(|i| (i, picker.filter.text.trim().to_lowercase())),
                )?;
            }
            Kind::Changes => {
                self.catch_action(catchup::Action::Inspect(picker.matches[picker.selected]))?
            }
            Kind::Scope => self.set_scope(picker.matches[picker.selected], name),
            Kind::Documents => self.choose_passage(name, None)?,
            Kind::WorkNote(sources) => {
                self.choose_work_note(sources[picker.matches[picker.selected]].clone(), name)
            }
            Kind::WorkVersion(versions) => {
                self.choose_work_version(versions[picker.matches[picker.selected]])
            }
            Kind::Saves(key, versions) => {
                self.follow(self.opened_link(&key, versions[picker.matches[picker.selected]])?)?;
            }
            Kind::FindWork(keys) => self.select_work(&keys[picker.matches[picker.selected]])?,
            Kind::Passages {
                key,
                revision,
                ranges,
            } => {
                self.start_passage(
                    key,
                    revision,
                    ranges[picker.matches[picker.selected]].clone(),
                    &picker.filter.text,
                )?;
            }
            Kind::Suggestions(indices) => {
                self.review_proposal(Some(indices[picker.matches[picker.selected]]))?
            }
            Kind::Links(ref entries) => {
                let link = &entries[picker.matches[picker.selected]];
                if links::available(link) {
                    self.follow(link.clone())?;
                } else {
                    self.picker = Some(picker);
                }
            }
            Kind::Open => {
                if !self.keys.contains(&name) {
                    self.keys = picker.keys();
                    self.query = Some(String::new());
                    self.attention = 0;
                }
                if let Some(index) = self.keys.iter().position(|k| k == &name) {
                    self.select(index)?;
                }
            }
            Kind::Evidence => {
                let mut selected = self.selected();
                if selected.len() == 1 && selected.contains_key(&name) {
                    self.notice = "Keep one note selected".into();
                } else {
                    if selected.remove(&name).is_none() {
                        let note = self.db.read(&name, None).map_err(storage)?;
                        selected.insert(name, note.revision);
                    }
                    self.marked = selected;
                }
                self.scroll = 0;
            }
        }
        Ok(None)
    }

    fn target(&self, event: MouseEvent) -> Option<(ratatui::layout::Rect, view::Target)> {
        self.targets
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains((event.column, event.row).into()))
            .copied()
    }

    fn mouse_event(&mut self, event: MouseEvent) -> Result<Option<KeyEvent>, Failure> {
        use MouseEventKind::{ScrollDown, ScrollUp};
        use view::Target;
        let hit = self.target(event);
        let target = hit.map(|(_, target)| target);
        let down = event.kind == ScrollDown;
        if matches!(event.kind, ScrollDown | ScrollUp) {
            if self.picker.is_some() {
                return Ok(Some(KeyEvent::from(if down { Down } else { Up })));
            }
            if self.in_work() {
                return Ok(Some(KeyEvent::from(
                    if self.work.detail
                        || self.work.history.is_some()
                        || matches!(target, Some(Target::Reader | Target::WorkSource { .. }))
                    {
                        if down { PageDown } else { PageUp }
                    } else if down {
                        Down
                    } else {
                        Up
                    },
                )));
            }
            if let Some(work) = self.review.as_mut() {
                work.scroll = if down {
                    work.scroll.saturating_add(3)
                } else {
                    work.scroll.saturating_sub(3)
                };
                return Ok(None);
            }
            if self.page == Page::Chat {
                if let Some(c) = &mut self.chat.catchup {
                    c.wheel(down);
                } else {
                    self.chat.scroll_by(down, 3);
                }
                return Ok(None);
            }
            if self.prompt.is_some() {
                return Ok(Some(KeyEvent::from(if down { PageDown } else { PageUp })));
            }
            if matches!(target, Some(Target::Library | Target::Note(_))) {
                self.select(if down {
                    self.index + 1
                } else {
                    self.index.saturating_sub(1)
                })?;
            } else {
                self.follow_hit = false;
                self.scroll = if down {
                    self.scroll.saturating_add(3)
                } else {
                    self.scroll.saturating_sub(3)
                };
            }
        } else if event.kind == MouseEventKind::Down(MouseButton::Right)
            && cfg!(target_os = "macos")
            && matches!(
                target,
                Some(Target::Editor(..) | Target::Work(work::Action::Focus(..)))
            )
        {
            if let Some((rect, Target::Work(action))) = hit {
                self.work_action(action, event.column - rect.x)?;
            }
            if let Some(text) = clipboard::paste() {
                self.paste(&text);
            } else {
                self.notice = "No clipboard text · try Cmd+V".into();
            }
        } else if event.kind == MouseEventKind::Down(MouseButton::Left) {
            match target {
                Some(Target::Key(key)) => return Ok(Some(key.into())),
                Some(Target::Catch(action)) => self.catch_action(action)?,
                Some(Target::Work(action)) => {
                    self.work_action(action, event.column - hit.unwrap().0.x)?
                }
                Some(Target::WorkSource { entry, proof }) => self.inspect_work(proof, entry)?,
                Some(Target::Control(c)) => {
                    return Ok(Some(KeyEvent::new(Char(c), KeyModifiers::CONTROL)));
                }
                Some(Target::Editor(start, end)) => {
                    let col = event.column - hit.unwrap().0.x;
                    let field = if let Some(p) = self.picker.as_mut() {
                        &mut p.filter
                    } else if let Some(review) = &mut self.review {
                        review.input_mut()
                    } else if self.page == Page::Chat {
                        &mut self.chat.draft
                    } else {
                        &mut self.input
                    };
                    field.place(start..end, col);
                }
                Some(Target::Choice(index)) => {
                    if let Some(picker) = &mut self.picker {
                        picker.selected = index;
                        return Ok(Some(Enter.into()));
                    }
                }
                Some(Target::Citation(turn, index)) => {
                    let source = &self.chat.history.turns[turn].opened[index];
                    self.follow(self.opened_link(&source.key, source.revision)?)?;
                }
                Some(Target::SuggestionReview(index)) => self.review_proposal(Some(index))?,
                Some(Target::Suggestion(text)) => {
                    if self.chat.draft.text.is_empty() {
                        self.chat.draft.insert(text);
                    }
                }
                Some(Target::Note(index)) => self.select(index)?,
                Some(Target::Reader) => self.reading = true,
                Some(Target::Library) if !self.keys.is_empty() => self.select(self.index)?,
                _ => {}
            }
        }
        Ok(None)
    }

    fn handle(&mut self, key: KeyEvent, width: u16) -> Result<Option<(String, bool)>, Failure> {
        let warning = self.warning.take();
        self.notice.clear();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let mut code = key.code;
        if let Some(picker) = &mut self.picker {
            match code {
                Enter => {
                    let Some(chosen) = self.choose()? else {
                        return Ok(None);
                    };
                    code = chosen;
                }
                Esc => {
                    self.picker = None;
                    return Ok(None);
                }
                _ => {
                    if !ctrl {
                        picker.edit(code, &self.db)?;
                    }
                    return Ok(None);
                }
            }
        }
        if self.review.is_some() {
            self.review_key_event(key, width, warning)?;
            return Ok(None);
        }
        if self.in_work() {
            self.work_key(key, width, warning)?;
            return Ok(None);
        }
        if code == F(2) && self.prompt.is_none() {
            self.open_work(None)?;
            return Ok(None);
        }
        if self.page == Page::Chat {
            self.chat_key(key, width)?;
            return Ok(None);
        }
        if let Some(prompt) = self.prompt {
            if matches!(prompt, Prompt::Check | Prompt::Details) {
                self.review_key(prompt, key.code)?;
                return Ok(None);
            }
            match key.code {
                Esc => {
                    if let Prompt::Agent(previous) = prompt {
                        self.agent = Agent::load(&self.db, previous)?;
                        self.scroll = self.before_panel;
                    } else if prompt == Prompt::Capture {
                        self.draft = std::mem::take(&mut self.input);
                        if !self.draft.text.is_empty() {
                            self.notice = "c  Resume unsaved capture".into();
                        }
                    } else if prompt == Prompt::Ask && !self.input.text.is_empty() {
                        let question = self.take_question();
                        if self.retry.as_ref().is_some_and(|q| {
                            q.scope == question.scope && q.article == question.article
                        }) {
                            self.retry = Some(question);
                        } else {
                            self.question = Some(question);
                        }
                        self.notice = "Paused for this selection".into();
                    }
                    self.prompt = None;
                    self.article_key = None;
                }
                Char('s') if ctrl && prompt == Prompt::Capture => self.capture()?,
                Char('d') if ctrl && matches!(prompt, Prompt::Capture | Prompt::Ask) => {
                    if self.input.text.is_empty() || warning == Some(Warning::Discard) {
                        self.prompt = None;
                        self.article_key = None;
                        self.input = Input::default();
                        self.notice = "Draft discarded".into();
                    } else {
                        self.warning = Some(Warning::Discard);
                        self.notice = "Press Ctrl+D again to discard".into();
                    }
                }
                Enter if prompt == Prompt::Capture => self.input.insert("\n"),
                Char('o') if ctrl && prompt == Prompt::Ask => {
                    self.picker = Some(Picker::notes(
                        Kind::Evidence,
                        self.db.keys().map_err(storage)?,
                    ));
                }
                Char('a') if ctrl => self.input.edit(Home, (width - 4).into()),
                Char('e') if ctrl => self.input.edit(End, (width - 4).into()),
                Char('u' | 'w' | 'k') if ctrl => self.input.erase(key.code),
                Char('n') if ctrl && prompt == Prompt::Ask => self.input.insert("\n"),
                Char(_) if ctrl => {}
                PageDown if prompt == Prompt::Ask => self.scroll = self.scroll.saturating_add(1),
                PageUp if prompt == Prompt::Ask => self.scroll = self.scroll.saturating_sub(1),
                Tab if prompt == Prompt::Ask => self.switch_agent()?,
                Tab if matches!(prompt, Prompt::Agent(_)) => {
                    if self.input.text != self.agent_input().text {
                        self.notice = "Save or cancel your changes first".into();
                    } else {
                        self.switch_agent()?;
                        self.input = self.agent_input();
                    }
                }
                Enter if matches!(prompt, Prompt::Agent(_)) => self.save_agent()?,
                Enter => {
                    let text = self.input.text.trim().to_owned();
                    if text.is_empty() && !matches!(prompt, Prompt::Search | Prompt::Import) {
                        return Ok(None);
                    }
                    if prompt != Prompt::Ask {
                        self.prompt = None;
                    }
                    match prompt {
                        #[cfg(target_os = "macos")]
                        Prompt::PdfPage(pages) => {
                            let page = text
                                .parse::<usize>()
                                .ok()
                                .filter(|n| (1..=pages).contains(n));
                            let Some(page) = page else {
                                self.prompt = Some(prompt);
                                self.notice = format!("Enter a page from 1 to {pages}");
                                return Ok(None);
                            };
                            if let Some((key, revision)) = self.reader_revision() {
                                self.render_page(key, revision, page)?;
                            }
                        }
                        Prompt::Import => self.queue_import(&text)?,
                        Prompt::Search => {
                            self.query = Some(text);
                            self.reload(None)?;
                        }
                        Prompt::Create => match self.db.read(&text, None) {
                            Ok(_) => self.notice = "Name already in use. Choose another.".into(),
                            Err(notes::Error::Missing) => return Ok(Some((text, false))),
                            Err(e) => return Err(storage(e)),
                        },
                        Prompt::Article => {
                            self.article_key = Some(text);
                            self.prompt(Prompt::Ask);
                        }
                        Prompt::Ask => self.ask(text)?,
                        Prompt::Capture | Prompt::Agent(_) | Prompt::Check | Prompt::Details => {
                            unreachable!()
                        }
                    }
                }
                code => self.input.edit(code, (width - 4).into()),
            }
            return Ok(None);
        }
        let current = self.key().map(str::to_owned);
        if matches!(code, PageUp | PageDown)
            || (self.reading && matches!(code, Home | End | Up | Down | Char('j' | 'k')))
        {
            self.follow_hit = false;
        }
        match code {
            Char('@' | 'Q' | ':' | 'W' | 'T') if self.work.depth.is_some() => {
                self.notice = "Return to My work with Esc.".into();
            }
            Char('p') if ctrl && self.work.depth.is_some() => self.open_links()?,
            Char('Q') => self.open_chat(),
            Char('T') => self.related_work()?,
            Char('W') => self.open_work(None)?,
            Char('e') if self.reader_note().is_some_and(|n| n.work_status.is_some()) => {
                self.open_work(None)?
            }
            Char(':') => self.picker = Some(Picker::commands(self)),
            Char('p') if ctrl => self.picker = Some(Picker::commands(self)),
            Char('@') => {
                self.picker = Some(Picker::notes(Kind::Open, self.db.keys().map_err(storage)?))
            }
            Char('l') => self.open_links()?,
            Esc | Backspace if self.page == Page::Linked => self.return_from_link(),
            Char('1') if self.page == Page::Linked => {
                self.trail.truncate(self.work.depth.unwrap_or(0) + 1);
                self.return_from_link();
            }
            Char('1') if self.note.is_some() => self.show(Page::Note),
            Char('e') if self.edit_from_link() => {
                let (name, version) = self.reader_revision().unwrap();
                self.choose_passage(name, Some(version))?;
            }
            // A linked revision is a local reading view over the original selection.
            Char(c) if self.page == Page::Linked && !links::reader_key(c) => {
                self.notice = "Read only · Esc to return".into();
            }
            Enter | Tab if self.page == Page::Linked => self.return_from_link(),
            Char('2') if self.note.is_some() && self.page != Page::Sources => {
                self.open_sources();
            }
            Char('3') if self.page != Page::History => self.browse_revision(-1)?,
            Char('a' | 'w') if self.page == Page::History => {
                self.notice = "Press 1 to return to the current note before asking".into();
            }
            Char('y') if cfg!(target_os = "macos") => {
                self.notice = self.copy_body().map_or_else(
                    || "Open a note or an answer to copy".into(),
                    clipboard::copy,
                );
            }
            Char('b') => self.sidebar = !self.sidebar,
            Char('m') => self.markdown = !self.markdown,
            Char('t') => self.light = !self.light,
            Char('M') => {
                self.mouse = !self.mouse;
                self.notice = if self.mouse {
                    "Mouse on"
                } else {
                    "Mouse off · M to enable"
                }
                .into();
            }
            Char('h') if self.page == Page::History => self.show(Page::Note),
            Char('h') => self.browse_revision(-1)?,
            Char('[' | ']') if self.page == Page::History => {
                self.browse_revision(if code == Char('[') { -1 } else { 1 })?
            }
            Esc if self.page == Page::Note && self.reading => self.reading = false,
            Esc if self.reading || self.page != Page::Note => self.select(self.index)?,
            Esc if self.query.is_some() => {
                self.query = None;
                self.reload(current.as_deref())?;
            }
            Esc => self.marked.clear(),
            PageDown | PageUp => {
                let step = usize::from(self.page_size);
                self.scroll = if code == PageDown {
                    self.scroll.saturating_add(step)
                } else {
                    self.scroll.saturating_sub(step)
                };
            }
            Down | Char('j') if self.reading => self.scroll = self.scroll.saturating_add(1),
            Up | Char('k') if self.reading => self.scroll = self.scroll.saturating_sub(1),
            Down | Char('j') => self.select(self.index + 1)?,
            Up | Char('k') => self.select(self.index.saturating_sub(1))?,
            Home if self.reading => self.scroll = 0,
            End if self.reading => self.scroll = usize::MAX,
            Home => self.select(0)?,
            End => self.select(usize::MAX)?,
            Enter | Tab if self.page != Page::Note => self.select(self.index)?,
            Enter | Tab => self.reading = !self.reading,
            Char('[' | ']') if self.page == Page::Note && self.hits > 0 => {
                let step = if code == Char(']') { 1 } else { self.hits - 1 };
                self.hit = (self.hit + step) % self.hits;
                self.follow_hit = true;
            }
            Char('f') if self.page == Page::Sources && self.changed() => {
                self.full_sources = !self.full_sources;
                self.sources = view::sources(self);
                self.scroll = 0;
            }
            Char('f') if self.page == Page::Answer && self.pending.is_none() => {
                if !self.chat.draft.text.is_empty() {
                    self.notice = "Return to the draft with Q first.".into();
                } else if let Some(chat) = self.response.as_mut().and_then(|r| r.follow_up.take()) {
                    self.chat = chat::Chat::new(chat);
                    self.open_chat();
                }
            }
            Char('c') => self.prompt(Prompt::Capture),
            Char('i') => self.prompt(Prompt::Import),
            Char('I') => self.show(Page::Inbox),
            #[cfg(target_os = "macos")]
            Char('p') => {
                if let Some(pages) = self.pdf_pages() {
                    if !self.rendering_page() {
                        self.prompt(Prompt::PdfPage(pages));
                    }
                } else {
                    self.notice = "Choose a processed PDF to preview a page.".into();
                }
            }
            #[cfg(target_os = "macos")]
            Char('v')
                if matches!(
                    self.page,
                    Page::Note | Page::History | Page::Sources | Page::Answer | Page::Linked
                ) =>
            {
                self.preview_pdf(preview::open)?;
            }
            Char('/') => self.prompt(Prompt::Search),
            Char('n') => self.prompt(Prompt::Create),
            Char('R') => {
                self.reload(current.as_deref())?;
                for (key, rev) in &mut self.marked {
                    *rev = self.db.read(key, None).map_err(storage)?.revision;
                }
            }
            Char('e' | 'r')
                if matches!(self.page, Page::Note | Page::Sources)
                    && let Some(name) = current =>
            {
                return Ok(Some((name, code == Char('r'))));
            }
            Char('u') => {
                if let Some((name, rev)) = self.undo.as_ref() {
                    self.db
                        .edit(name, *rev, Edit::Restore(rev - 1), &[])
                        .map_err(storage)?;
                    let (name, _) = self.undo.take().unwrap();
                    self.reload(Some(&name))?;
                    self.notice = format!("Restored {name}");
                } else {
                    self.notice = "No earlier edit to undo.".into();
                }
            }
            Char(' ') if let Some(name) = current => {
                if self.marked.remove(&name).is_none()
                    && let Some(note) = &self.note
                {
                    self.marked.insert(name, note.revision);
                }
            }
            Char('x') if self.pending.is_some() => {
                self.progress.cancel.store(true, Ordering::Relaxed);
            }
            Char('a' | 'w' | 'F' | 'A' | 'g') if self.chat.sending.is_some() => self.open_chat(),
            Char('a' | 'w' | 'F' | 'A') if self.pending.is_some() => {
                self.page = Page::Answer;
                self.reading = true;
                self.scroll = 0;
            }
            Char('E') if let Some(request) = self.editable_request() => {
                let article = request.article.clone();
                self.agent = Agent::load(&self.db, self.agent.name)?;
                self.article_key = article;
                self.prompt(Prompt::Ask);
            }
            Char('A') => {
                self.agent = Agent::load(&self.db, self.agent.name)?;
                self.prompt(Prompt::Agent(self.agent.name));
            }
            Char('d') if self.visible_article().is_some() => self.prompt(Prompt::Details),
            Char('F') if cfg!(target_os = "macos") && self.visible_article().is_some() => {
                self.agent = Agent::load(&self.db, self.agent.name)?;
                self.prompt(Prompt::Check);
            }
            Char('d' | 'F') => self.notice = "Open a saved article or its history first.".into(),
            Char('a') if !self.scope().is_empty() => {
                self.agent = Agent::load(&self.db, self.agent.name)?;
                self.article_key = None;
                self.prompt(Prompt::Ask);
            }
            Char('w') if !self.scope().is_empty() => {
                self.agent = Agent::load(&self.db, self.agent.name)?;
                self.prompt(Prompt::Article);
            }
            Char('g') if !self.answer.is_empty() => self.show(Page::Answer),
            Char('s') if self.note.is_some() => {
                self.open_sources();
            }
            Char('?') => self.show(Page::Help),
            _ => {}
        }
        Ok(None)
    }

    fn open_sources(&mut self) {
        self.show(Page::Sources);
        if self.page == Page::Sources {
            self.full_sources = !self.changed();
            self.sources = view::sources(self);
        }
    }

    fn changed(&self) -> bool {
        self.note
            .as_ref()
            .is_some_and(|n| n.inputs.iter().any(|i| i.stale))
    }

    fn show(&mut self, page: Page) {
        #[cfg(target_os = "macos")]
        {
            self.preview.index = 0;
        }
        self.page = if self.page == page { Page::Note } else { page };
        self.reading = self.page != Page::Note;
        self.scroll = 0;
    }

    fn edit(
        &mut self,
        terminal: &mut ratatui::DefaultTerminal,
        name: String,
        review: bool,
    ) -> std::io::Result<()> {
        terminal.show_cursor()?;
        execute!(stdout(), DisableMouseCapture, DisableBracketedPaste)?;
        ratatui::try_restore()?;
        let result = shell::edit(&mut self.db, self.dir, &name, review, None);
        enable_raw_mode()?;
        execute!(stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
        if self.mouse {
            execute!(stdout(), EnableMouseCapture)?;
        }
        // Repaint on the new screen without querying the editor's cursor.
        terminal.swap_buffers();
        if matches!(result, Ok(Some(_))) {
            self.query = None;
        }
        if let Err((_, _, message)) = self.after_edit(name, result) {
            self.notice = message;
        }
        Ok(())
    }

    fn after_edit(
        &mut self,
        name: String,
        result: Result<Option<i64>, Failure>,
    ) -> Result<(), Failure> {
        self.reload(Some(&name))?;
        match result? {
            Some(rev) => {
                self.notice = format!("Saved {name}  ·  v{rev}");
                self.undo = (rev > 1).then_some((name, rev));
            }
            None => self.notice = "Unchanged".into(),
        }
        Ok(())
    }
}

pub fn start(dir: &Path, inbox: Option<&Path>) -> Result<(), Failure> {
    if !std::io::stdin().is_terminal() || !stdout().is_terminal() {
        return Err((2, "input", "Open tui in an interactive terminal.".into()));
    }
    let mut app = App::open(dir)?;
    if let Some(folder) = inbox {
        if !folder.is_dir() {
            return Err((2, "input", "Choose an existing inbox folder.".into()));
        }
        app.inbox = folder.to_owned();
    }
    app.imports = Some(crate::inbox::watch::Watch::start(dir, app.inbox.clone())?);
    app.open_chat();
    let result = run(&mut app);
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    if let Some(turn) = app.pending {
        app.progress.cancel.store(true, Ordering::Relaxed);
        let _ = turn.join();
    }
    result.map_err(input_error)
}

fn run(app: &mut App) -> std::io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    execute!(stdout(), EnableBracketedPaste, EnableMouseCapture)?;
    let mut drag: Option<clipboard::Drag> = None;
    loop {
        if app.finish() {
            drag = None;
        }
        #[cfg(target_os = "macos")]
        if let Some(result) = app.preview.finish(preview::open) {
            drag = None;
            app.notice = result.unwrap_or_else(|(_, _, message)| message);
        }
        if app.check_inbox() {
            drag = None;
        }
        let frame = terminal.draw(|frame| {
            view::draw(frame, app);
            if let Some(selection) = &drag {
                if app.targets.iter().any(|(rect, target)| {
                    *rect == selection.area && matches!(target, view::Target::Reader)
                }) {
                    view::highlight(frame, app, selection);
                } else {
                    drag = None;
                }
            }
        })?;
        let event = loop {
            let timeout = if app.pending.is_some() { 100 } else { 350 };
            if !event::poll(Duration::from_millis(timeout))? {
                #[cfg(target_os = "macos")]
                if app.preview.ready() {
                    break None;
                }
                if app.check_inbox() || app.check_work() {
                    drag = None;
                    break None;
                }
                if app.pending.is_some() {
                    break None;
                }
                continue;
            }
            let event = event::read()?;
            if let Event::Mouse(mouse) = event {
                match mouse.kind {
                    MouseEventKind::Moved => continue,
                    MouseEventKind::Drag(MouseButton::Left) if let Some(selection) = &mut drag => {
                        selection.extend(mouse.column, mouse.row);
                        break None;
                    }
                    MouseEventKind::Up(MouseButton::Left)
                        if let Some(mut selection) = drag.take() =>
                    {
                        selection.extend(mouse.column, mouse.row);
                        if selection.anchor == selection.end {
                            if matches!(
                                app.target(mouse),
                                Some((
                                    _,
                                    view::Target::Citation(..)
                                        | view::Target::Catch(catchup::Action::Inspect(_))
                                        | view::Target::SuggestionReview(_)
                                        | view::Target::WorkSource { .. }
                                ))
                            ) {
                                let click = MouseEvent {
                                    kind: MouseEventKind::Down(MouseButton::Left),
                                    ..mouse
                                };
                                if let Err((_, _, message)) = app.mouse_event(click) {
                                    app.notice = message;
                                }
                            } else {
                                app.reading = true;
                            }
                        } else {
                            let text = selection.text(frame.buffer);
                            if !text.trim().is_empty() {
                                app.notice = clipboard::copy(&text);
                            }
                        }
                        break None;
                    }
                    MouseEventKind::Drag(_) | MouseEventKind::Up(_) => continue,
                    MouseEventKind::Down(MouseButton::Left)
                        if cfg!(target_os = "macos")
                            && app.mouse
                            && matches!(
                                app.target(mouse),
                                Some((
                                    _,
                                    view::Target::Reader
                                        | view::Target::Catch(catchup::Action::Inspect(_))
                                        | view::Target::WorkSource { .. }
                                        | view::Target::Citation(..)
                                        | view::Target::SuggestionReview(_)
                                ))
                            )
                            && let Some((rect, _)) = app
                                .targets
                                .iter()
                                .find(|(rect, t)| {
                                    matches!(t, view::Target::Reader)
                                        && rect.contains((mouse.column, mouse.row).into())
                                })
                                .copied() =>
                    {
                        // Defer focus until release. Focusing can hide the sidebar
                        // and reflow the document under the pointer.
                        drag = Some(clipboard::Drag::new(rect, mouse.column, mouse.row));
                        continue;
                    }
                    _ => {}
                }
            }
            drag = None;
            break Some(event);
        };
        let key = match event {
            Some(Event::Key(key)) if key.kind == KeyEventKind::Press => key,
            Some(Event::Mouse(mouse)) if app.mouse => match app.mouse_event(mouse) {
                Ok(Some(key)) => key,
                Ok(None) => continue,
                Err((_, _, message)) => {
                    app.notice = message;
                    continue;
                }
            },
            Some(Event::Paste(text))
                if app.prompt.is_some()
                    || app.picker.is_some()
                    || app.page == Page::Chat
                    || app.review.is_some()
                    || app.in_work() =>
            {
                app.paste(&text);
                continue;
            }
            _ => continue,
        };
        if (key.code == Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
            || (key.code == Char('q')
                && app.page != Page::Chat
                && !app.in_work()
                && app.review.is_none()
                && app.prompt.is_none()
                && app.picker.is_none())
        {
            app.picker = None;
            if app.can_quit() {
                return Ok(());
            }
            continue;
        }
        let size = terminal.size()?;
        if size.width < 42 || size.height < 10 {
            continue;
        }
        let mouse = app.mouse;
        match app.handle(key, size.width) {
            Ok(Some((name, review))) => app.edit(&mut terminal, name, review)?,
            Ok(None) => {}
            Err((_, _, message)) => app.notice = message,
        }
        if mouse != app.mouse {
            if app.mouse {
                execute!(stdout(), EnableMouseCapture)?;
            } else {
                execute!(stdout(), DisableMouseCapture)?;
            }
        }
    }
}

#[cfg(test)]
mod tests;
