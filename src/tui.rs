//! Full-screen owner workspace. Same notes, editor and agent calls as the CLI.
mod agents;
mod catchup;
mod chat;
mod clipboard;
mod copies;
mod imports;
mod input;
mod links;
mod navigation;
mod picker;
#[cfg(target_os = "macos")]
mod preview;
mod projects;
mod review;
mod terminal;
mod view;
mod work;
mod writing;
use writing::Writing;

use crate::{Failure, Notes, agent::Agent, input_error, notes, shell};
use crate::{search::Order, text as search};
use input::Input;
use picker::{Kind, Picker};
use ratatui::crossterm::event::{
    KeyCode::{self, *},
    KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
    thread::JoinHandle,
    time::{Duration, Instant},
};
pub use terminal::start;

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

struct History {
    note: notes::Note,
    find: view::Find,
    from: (Page, usize, bool),
}

#[derive(PartialEq, Copy, Clone)]
enum Prompt {
    #[cfg(target_os = "macos")]
    PdfPage(usize),
    Import,
    Search,
    Words,
    SavedOn,
    Within,
    Create,
    Write(Writing),
    Article,
    Ask,
    Agent(&'static str),
    Check,
    Refresh,
    Details,
}

#[derive(Default)]
struct Query {
    terms: Vec<String>,
    order: Order,
    day: Option<String>,
}

impl Query {
    fn dated(&self) -> bool {
        self.day.is_some() || self.order != Order::Relevance
    }

    fn label(&self) -> &str {
        self.day.as_deref().unwrap_or(match self.order {
            Order::Relevance => "Results",
            Order::Newest => "Newest",
            Order::Oldest => "Oldest",
        })
    }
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
    panel: Option<view::Panel>,
    #[cfg(target_os = "macos")]
    update: Option<crate::knowledge::Update>,
    editable: bool,
    follow_up: Option<notes::Conversation>,
    outcome: Outcome,
    elapsed: Duration,
    body: String,
    report: String,
}

type Turn = Result<serde_json::Value, Failure>;

fn scroll_key(scroll: &mut usize, code: KeyCode, page: u16) -> bool {
    let page = page.max(1);
    *scroll = match code {
        Home => 0,
        End => usize::MAX,
        PageDown => scroll.saturating_add(page.into()),
        PageUp => scroll.saturating_sub(page.into()),
        Down | Char('j') => scroll.saturating_add(1),
        Up | Char('k') => scroll.saturating_sub(1),
        _ => return false,
    };
    true
}

struct App {
    dir: PathBuf,
    recovered: bool,
    db: Notes,
    inbox: PathBuf,
    imports: Option<crate::inbox::watch::Watch>,
    last_import: String,
    inbox_changed: bool,
    #[cfg(target_os = "macos")]
    preview: preview::Preview,
    keys: Vec<String>,
    pins: Vec<String>,
    articles: std::collections::BTreeSet<String>,
    attention: usize,
    recent: usize,
    brief: Option<String>,
    query: Option<Query>,
    index: usize,
    note: Option<notes::Note>,
    page: Page,
    chat: chat::Chat,
    work: work::Desk,
    review: Option<review::Review>,
    reading: bool,
    picker: Option<Picker>,
    history: Option<History>,
    comparison: Option<catchup::Comparison>,
    check: agents::Check,
    source_choice: BTreeMap<String, i64>,
    trail: Vec<links::Visit>,
    sidebar: bool,
    markdown: bool,
    light: bool,
    indexed: bool,
    mouse: bool,
    targets: Vec<(ratatui::layout::Rect, view::Target)>,
    started: Instant,
    page_size: u16,
    scroll: usize,
    prompt: Option<Prompt>,
    before_panel: usize,
    input: Input,
    draft: Input,
    paused: Vec<Question>,
    submitted: Option<Question>,
    retry: Option<Question>,
    warning: Option<Warning>,
    find: view::Find,
    full_sources: bool,
    sources: view::Panel,
    notice: String,
    undo: Option<(String, i64)>,
    marked: BTreeMap<String, i64>,
    agent: Agent,
    tools: serde_json::Value,
    transfer: Option<copies::Transfer>,
    pending: Option<JoinHandle<Turn>>,
    progress: Arc<crate::agent::Progress>,
    answer: String,
    response: Option<Response>,
    opened: Vec<(String, i64)>,
    article_key: Option<String>,
    #[cfg(target_os = "macos")]
    article: Option<crate::knowledge::Article>,
    #[cfg(target_os = "macos")]
    confirmation: Option<(crate::knowledge::Update, view::Panel)>,
}

impl App {
    fn open(dir: &Path) -> Result<Self, Failure> {
        let db = Notes::open(dir)?;
        let mut app = Self {
            dir: dir.to_owned(),
            recovered: false,
            agent: Agent::load(&db, "codex")?,
            tools: crate::setup::doctor(dir),
            transfer: None,
            db,
            inbox: dir.join("Inbox"),
            imports: None,
            last_import: String::new(),
            inbox_changed: false,
            #[cfg(target_os = "macos")]
            preview: preview::Preview::default(),
            keys: vec![],
            pins: vec![],
            articles: Default::default(),
            attention: 0,
            recent: 0,
            brief: None,
            query: None,
            index: 0,
            note: None,
            page: Page::Chat,
            chat: chat::Chat::new(Default::default()),
            work: work::Desk::default(),
            review: None,
            reading: true,
            picker: None,
            history: None,
            comparison: None,
            check: Default::default(),
            source_choice: BTreeMap::new(),
            trail: vec![],
            sidebar: true,
            markdown: true,
            light: false,
            indexed: std::env::var("TERM_PROGRAM").as_deref() == Ok("Apple_Terminal")
                && !matches!(
                    std::env::var("COLORTERM").as_deref(),
                    Ok("truecolor" | "24bit")
                ),
            mouse: true,
            targets: vec![],
            started: Instant::now(),
            page_size: 1,
            scroll: 0,
            prompt: None,
            before_panel: 0,
            input: Input::default(),
            draft: Input::default(),
            paused: vec![],
            submitted: None,
            retry: None,
            warning: None,
            find: view::Find::default(),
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
            #[cfg(target_os = "macos")]
            confirmation: None,
        };
        app.refresh_home()?;
        Ok(app)
    }

    fn refresh_home(&mut self) -> Result<(), Failure> {
        self.work.reload(&self.db, None)?;
        if self.note.is_none() && self.query.is_none() {
            self.keys = self.db.recent()?.into_iter().map(|(key, _)| key).collect();
        }
        Ok(())
    }

    fn enter_library(&mut self) -> Result<(), Failure> {
        let current = self
            .note
            .as_ref()
            .and_then(|_| self.key())
            .map(str::to_owned);
        self.reload(current.as_deref())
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
        self.pins = self.db.pins()?;
        self.articles = self.db.article_keys()?;
        self.inbox_changed = false;
        if let Some(q) = &self.query {
            let hits = self.db.search_by(&q.terms, q.order, q.day.as_deref())?;
            let index = prefer.map_or(Some(0), |key| hits.iter().position(|(k, _)| k == key));
            if let Some(index) = index {
                self.keys = hits.into_iter().map(|(key, _)| key).collect();
                self.attention = 0;
                self.recent = 0;
                self.brief = None;
                return self.select(index);
            }
            self.query = None;
            self.notice = "Search cleared to keep the updated note open".into();
        }
        let mut keys: Vec<_> = self.db.attention()?.into_iter().map(|r| r.key).collect();
        self.attention = keys.len();
        for (key, _) in self.db.recent()? {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        self.recent = keys.len() - self.attention;
        for key in &self.pins {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
        // Incoming files can displace an open note from Recent. Keep it
        // reachable alongside the brief without changing the recent count.
        if let Some(key) = prefer
            && !keys.iter().any(|k| k == key)
            && !matches!(self.db.latest(key), Err(notes::Error::Missing))
        {
            keys.push(key.to_owned());
        }
        self.brief = self.db.brief_preview()?;
        if self.brief.is_some() && !keys.iter().any(|key| key == "brief") {
            keys.push("brief".into());
        }
        self.keys = keys;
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
        self.find = view::Find::all(self.terms());
        self.sources = Default::default();
        self.history = None;
        self.trail.clear();
        self.note = None;
        if let Some(key) = self.keys.get(self.index) {
            self.note = Some(self.db.read(key, None)?);
        }
        Ok(())
    }

    fn selection(&self) -> impl Iterator<Item = (&str, i64)> {
        let current = self
            .key()
            .zip(self.note.as_ref())
            .filter(|_| self.marked.is_empty())
            .map(|(key, note)| (key, note.revision));
        self.marked
            .iter()
            .map(|(key, rev)| (key.as_str(), *rev))
            .chain(current)
    }

    fn selected(&self) -> BTreeMap<String, i64> {
        self.selection().map(|(k, v)| (k.to_owned(), v)).collect()
    }

    fn scope(&self) -> Vec<String> {
        self.selection().map(|(k, _)| k.to_owned()).collect()
    }

    fn take_question(&mut self) -> Question {
        Question {
            scope: self.scope(),
            article: self.article_key.take(),
            input: std::mem::take(&mut self.input),
        }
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

    fn pause_question(&mut self) {
        if !self.input.text.is_empty() {
            let question = self.take_question();
            if self
                .retry
                .as_ref()
                .is_some_and(|q| q.scope == question.scope && q.article == question.article)
            {
                self.retry = Some(question);
            } else {
                self.paused.push(question);
            }
            self.notice = "Paused for this selection".into();
        }
        self.prompt = None;
        self.article_key = None;
    }

    fn paused_question(&self) -> bool {
        self.paused.iter().chain(&self.retry).any(|q| {
            q.article.is_none()
                && !q.input.text.is_empty()
                && self.selection().map(|(k, _)| k).eq(&q.scope)
        })
    }

    fn editable_request(&self) -> Option<&Question> {
        self.retry.as_ref().filter(|q| {
            self.page == Page::Answer
                && self
                    .response
                    .as_ref()
                    .is_some_and(|r| r.editable && r.outcome != Outcome::Ready)
                && self.selection().map(|(k, _)| k).eq(&q.scope)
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
            Prompt::Write(Writing::Capture) => std::mem::take(&mut self.draft),
            Prompt::Ask => {
                let scope = self.scope();
                let matches = |q: &Question| q.scope == scope && q.article == self.article_key;
                if let Some(q) = self.retry.as_mut().filter(|q| matches(q)) {
                    // Keep the retry's identity so Esc can pause it in its own slot.
                    std::mem::take(&mut q.input)
                } else {
                    self.paused
                        .iter()
                        .rposition(matches)
                        .map(|i| self.paused.remove(i).input)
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
        if self.transfer.as_ref().is_some_and(|t| !t.editable()) {
            return;
        }
        if self.picker.is_none()
            && matches!(
                self.prompt,
                Some(Prompt::Check | Prompt::Refresh | Prompt::Details)
            )
        {
            return;
        }
        self.warning = None;
        self.notice.clear();
        let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
        text.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
        if self.review.is_none()
            && !self.chat_editor()
            && !matches!(self.prompt, Some(Prompt::Ask | Prompt::Write(_)))
        {
            text = text.replace(['\n', '\t'], " ");
        }
        if self.comparison.is_some() {
            return;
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
        } else if self.chat_editor() {
            self.edit_draft().insert(&text);
        } else {
            self.input.insert(&text);
        }
    }

    fn chat_editor(&self) -> bool {
        self.page == Page::Chat && self.prompt.is_none()
    }

    fn unsaved_capture(&self) -> bool {
        !self.draft.text.is_empty()
            || (self.prompt == Some(Prompt::Write(Writing::Capture)) && !self.input.text.is_empty())
    }

    fn can_quit(&mut self) -> bool {
        if self.copying() {
            self.notice = "Finishing the copy before you quit.".into();
            return false;
        }
        let editing = self.review.as_ref().is_some_and(review::Review::dirty)
            || self.work.dirty()
            || matches!(self.prompt, Some(Prompt::Write(_)));
        let drafts = self.chat.draft_count()
            + usize::from(self.prompt == Some(Prompt::Ask) && !self.input.text.is_empty())
            + self.paused.len()
            + usize::from(
                self.retry
                    .as_ref()
                    .is_some_and(|q| !q.input.text.is_empty()),
            )
            + usize::from(self.unsaved_capture());
        if (drafts == 0 && !editing) || self.warning == Some(Warning::Quit) {
            return true;
        }
        self.warning = Some(Warning::Quit);
        if drafts > 1 {
            self.notice =
                format!("{drafts} unsaved drafts. Quit again to discard all. Esc cancels.");
            return false;
        }
        self.notice = if editing {
            "Unsaved edit. Quit again to discard. Esc cancels."
        } else if self.chat.local_draft && !self.chat.draft.text.is_empty() {
            "Unsaved note. Quit again to discard. Esc cancels."
        } else if self.unsaved_capture() {
            "Unsaved capture. Quit again to discard. Esc cancels."
        } else {
            "Unsent question. Quit again to discard. Esc cancels."
        }
        .into();
        false
    }

    fn active_find(&mut self) -> &mut view::Find {
        if self.page == Page::History {
            &mut self.history.as_mut().unwrap().find
        } else {
            &mut self.find
        }
    }

    fn browse_revision(&mut self, step: i64) -> Result<(), Failure> {
        let Some(note) = &self.note else {
            return Ok(());
        };
        let (revision, find, from) = if self.page == Page::History {
            let h = self.history.as_ref().unwrap();
            (h.note.revision, view::Find::all(&h.find.terms), h.from)
        } else {
            (
                note.revision,
                view::Find::default(),
                (self.page, self.scroll, self.reading),
            )
        };
        let rev = (revision + step).clamp(1, note.revision);
        let mut note = self.db.read(&self.keys[self.index], Some(rev))?;
        note.saved_local = self.db.saved_local(&self.keys[self.index], rev)?;
        self.history = Some(History { note, find, from });
        self.page = Page::History;
        self.reading = true;
        self.scroll = 0;
        Ok(())
    }

    fn handle(&mut self, mut key: KeyEvent, width: u16) -> Result<Option<(String, bool)>, Failure> {
        let warning = self.warning.take();
        self.notice.clear();
        if warning == Some(Warning::Quit) && key.code == Esc {
            return Ok(None);
        }
        if self.picker.is_some() {
            let Some(chosen) = self.picker_key(key)? else {
                return Ok(None);
            };
            key = KeyEvent::from(chosen);
        }
        if self.transfer.is_some() {
            self.transfer_key(key, width)?;
        } else if self.comparison.is_some() {
            self.comparison_key(key.code);
        } else if self.review.is_some() {
            self.review_key_event(key, width, warning)?;
        } else if self.in_work() {
            self.work_key(key, width, warning)?;
        } else if let Some(Prompt::Write(mode)) = self.prompt {
            self.writing_key(key, width, mode, warning)?;
        } else if let Some(prompt) = self.prompt {
            return self.prompt_key(prompt, key, width, warning);
        } else if key.code == F(1) && self.pending.is_none() {
            self.chat.focus = self.chat.default_focus();
            self.open_setup()?;
        } else if key.code == F(2) {
            self.chat.focus = self.chat.default_focus();
            self.open_work(None)?;
        } else if self.page == Page::Chat {
            self.chat_key(key, width)?;
        } else {
            return self.library_key(key);
        }
        Ok(None)
    }

    fn prompt_key(
        &mut self,
        prompt: Prompt,
        key: KeyEvent,
        width: u16,
        warning: Option<Warning>,
    ) -> Result<Option<(String, bool)>, Failure> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if matches!(prompt, Prompt::Check | Prompt::Refresh | Prompt::Details) {
            self.review_key(prompt, key.code)
                .inspect_err(|_| self.scroll = 0)?;
            return Ok(None);
        }
        match key.code {
            Esc => {
                if let Prompt::Agent(previous) = prompt {
                    self.agent = Agent::load(&self.db, previous)?;
                    self.scroll = self.before_panel;
                } else if prompt == Prompt::Ask {
                    self.pause_question();
                    return Ok(None);
                }
                self.prompt = None;
                self.article_key = None;
            }
            Char('d') if ctrl && prompt == Prompt::Ask => {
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
            Char('o') if ctrl && prompt == Prompt::Ask => {
                self.picker = Some(Picker::notes(Kind::Evidence, self.db.keys()?));
            }
            Char('n') if ctrl && prompt == Prompt::Ask => self.input.insert("\n"),
            PageDown if prompt == Prompt::Ask => self.scroll = self.scroll.saturating_add(1),
            PageUp if prompt == Prompt::Ask => self.scroll = self.scroll.saturating_sub(1),
            F(1) if prompt == Prompt::Ask => self.choose_agent()?,
            F(4) if prompt == Prompt::Ask => {
                self.pause_question();
                self.prompt(Prompt::Search);
                self.notice.clear();
            }
            Tab if prompt == Prompt::Search => self.prompt = Some(Prompt::Words),
            Tab if prompt == Prompt::Words => self.prompt = Some(Prompt::Search),
            F(4) if matches!(prompt, Prompt::Agent(_)) => {
                self.picker = Some(Picker::effort(self));
            }
            F(6) | F(7) if matches!(prompt, Prompt::Agent(_)) => {
                self.start_transfer(key.code == F(7))?;
            }
            F(5) if matches!(prompt, Prompt::Agent(_)) => {
                self.input = Input::default();
                self.notice = "Save to use the defaults".into();
            }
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
                if text.is_empty()
                    && !matches!(
                        prompt,
                        Prompt::Search | Prompt::Words | Prompt::Within | Prompt::Import
                    )
                {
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
                    Prompt::Within => {
                        *self.active_find() = view::Find::new(&text);
                        self.reading = true;
                    }
                    Prompt::Search | Prompt::Words => {
                        let terms = if prompt == Prompt::Words || text.is_empty() {
                            text.split_whitespace().map(str::to_owned).collect()
                        } else {
                            vec![text]
                        };
                        if self.page == Page::Chat {
                            let scope = &self.chat.history.scope;
                            self.picker = Some(if terms.is_empty() {
                                let keys = match scope.keys() {
                                    Some(keys) => keys.to_vec(),
                                    None => self.db.keys()?,
                                };
                                Picker::notes(Kind::Members, keys)
                            } else {
                                Picker::passages(self.db.find_in_scope(&terms, scope)?, terms)
                            });
                            self.prompt = Some(prompt);
                        } else {
                            self.query = Some(Query {
                                terms,
                                ..Query::default()
                            });
                            self.reload(None)?;
                        }
                    }
                    Prompt::SavedOn => {
                        if let Err((_, _, message)) = self.db.check_date(&text) {
                            self.prompt = Some(prompt);
                            self.notice = message;
                            return Ok(None);
                        }
                        let q = self.query.as_mut().unwrap();
                        q.day = Some(text);
                        q.order = Order::Relevance;
                        self.reload(None)?;
                    }
                    Prompt::Create => match self.db.latest(&text) {
                        Ok(_) => self.notice = "Name already in use. Choose another.".into(),
                        Err(notes::Error::Missing) => return Ok(Some((text, false))),
                        Err(e) => return Err(e.into()),
                    },
                    Prompt::Article => {
                        self.article_key = Some(text);
                        self.prompt(Prompt::Ask);
                    }
                    Prompt::Ask => self.ask(text)?,
                    Prompt::Write(_)
                    | Prompt::Agent(_)
                    | Prompt::Check
                    | Prompt::Refresh
                    | Prompt::Details => {
                        unreachable!()
                    }
                }
            }
            _ => {
                self.input.key(key, (width - 4).into());
            }
        }
        Ok(None)
    }

    fn terms(&self) -> &[String] {
        self.query.as_ref().map_or(&[], |q| &q.terms)
    }

    fn try_words(&self) -> bool {
        self.keys.is_empty() && matches!(self.terms(),[q] if q.split_whitespace().nth(1).is_some())
    }

    fn can_search_past(&self) -> bool {
        self.page == Page::Note && !self.terms().is_empty()
    }

    fn library_key(&mut self, key: KeyEvent) -> Result<Option<(String, bool)>, Failure> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let code = key.code;
        let current = self.key().map(str::to_owned);
        if (self.reading || matches!(code, PageUp | PageDown))
            && scroll_key(&mut self.scroll, code, self.page_size)
        {
            self.active_find().follow = false;
            return Ok(None);
        }
        match code {
            Char('@' | 'Q' | ':' | 'W' | 'T' | 'K') if self.work.depth.is_some() => {
                self.notice = "Return to My work with Esc.".into();
            }
            Char('p') if ctrl && self.work.depth.is_some() => self.open_links()?,
            F(4) if self.page == Page::Linked
                && let Some(results) = self.trail.last_mut().and_then(|v| v.results.take()) =>
            {
                self.return_from_link();
                self.picker = Some(*results);
            }
            F(4) if self.page == Page::Note => self.prompt(Prompt::Search),
            Char('s') if ctrl && self.page == Page::Note => {
                self.prompt(Prompt::Write(Writing::Capture))
            }
            Char('Q') => self.open_chat(),
            Char('T') => self.related_work()?,
            Char('W') => self.open_work(None)?,
            Char('e') if self.reader_note().is_some_and(|n| n.work_status.is_some()) => {
                self.open_work(None)?
            }
            Char(':') => self.picker = Some(Picker::commands(self)),
            Char('p') if ctrl => self.picker = Some(Picker::commands(self)),
            Char('@') => self.picker = Some(Picker::notes(Kind::Open, self.db.keys()?)),
            Char('l') => self.open_links()?,
            Char('L') => self.used_by()?,
            Char('K') => self.updates()?,
            Char('P') => self.manage_pins()?,
            Char('B') => self.show_memories()?,
            Char('*')
                if self.page == Page::Note
                    && let Some(key) = current =>
            {
                let pin = !self.is_pinned();
                self.db.set_pin(&key, pin)?;
                self.pins = self.db.pins()?;
                self.notice = if pin {
                    "Pinned for Library questions"
                } else {
                    "Unpinned · note kept"
                }
                .into();
            }
            Char('z') if self.can_search_past() => {
                self.picker = Some(Picker::notes(
                    Kind::Sort,
                    vec![
                        "Best match".into(),
                        "Newest first".into(),
                        "Oldest first".into(),
                        "Saved on a day…".into(),
                    ],
                ));
            }
            Char('H') if self.can_search_past() => {
                let hits = self.db.past_versions(self.terms())?;
                self.picker = Some(Picker::passages(hits, self.terms().to_vec()));
            }
            Char('c') if self.page == Page::Linked && self.can_compare() => self.compare()?,
            Char('C') => self.compare()?,
            Char('J') if self.can_quote_passage() => self.quote_passage()?,
            Char('/') if matches!(self.page, Page::Linked | Page::History) => {
                self.prompt(Prompt::Within)
            }
            Char('f') if (ctrl || self.page == Page::Note) && self.reader_note().is_some() => {
                self.prompt(Prompt::Within)
            }
            Char('N' | 'n') if self.page == Page::Linked => self.newest()?,
            Esc | Backspace if self.page == Page::Linked => self.return_from_link(),
            Char('1') if self.page == Page::Linked => {
                self.trail.truncate(self.work.depth.unwrap_or(0) + 1);
                self.return_from_link();
            }
            #[cfg(target_os = "macos")]
            Char('S' | 'D') if self.page == Page::Answer && self.reviewing_article() => {
                self.resolve_update(code == Char('S'))?;
            }
            Esc | Char('1' | 'h') if self.page == Page::History => {
                let (from, scroll, reading) = self.history.take().unwrap().from;
                if code == Char('1') && from != Page::Note {
                    self.show(Page::Note);
                } else {
                    (self.page, self.scroll, self.reading) = (from, scroll, reading);
                }
            }
            Char('1') if self.note.is_some() => self.show(Page::Note),
            Char('e')
                if self.page == Page::Linked && (self.older_link() || self.edit_from_link()) =>
            {
                let link = &mut self.trail.last_mut().unwrap().link;
                link.current = self.db.latest(&link.key)?;
                if link.current != link.revision {
                    self.notice = "Earlier version · N Newest".into();
                } else {
                    let (name, version) = self.reader_revision().unwrap();
                    self.choose_passage(name, Some(version))?;
                }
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
            Char('m') => {
                self.markdown = !self.markdown;
                if let Some(response) = &mut self.response {
                    response.panel = None;
                }
            }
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
            Esc if !self.marked.is_empty() => self.marked.clear(),
            Esc => self.open_chat(),
            Tab if self.try_words() => {
                let terms = self.terms()[0]
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect();
                self.query.as_mut().unwrap().terms = terms;
                self.reload(None)?;
            }
            _ if scroll_key(&mut self.index, code, self.page_size) => self.select(self.index)?,
            Enter | Tab if self.page != Page::Note => self.select(self.index)?,
            Enter | Tab => self.reading = !self.reading,
            Char('[' | ']') if matches!(self.page, Page::Note | Page::Linked) => {
                self.find.jump(code == Char(']'));
            }
            Char(',' | '.') if self.page == Page::History => {
                self.active_find().jump(code == Char('.'));
            }
            Char('f') if self.page == Page::Sources && self.changed() => {
                self.full_sources = !self.full_sources;
                self.sources = view::sources(self).into();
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
            Char('c') => self.prompt(Prompt::Write(Writing::Capture)),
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
                    *rev = self.db.latest(key)?;
                }
            }
            Char('e' | 'r') if matches!(self.page, Page::Note | Page::Sources) => {
                self.edit_note(code == Char('r'))?
            }
            Char('E')
                if matches!(self.page, Page::Note | Page::Sources)
                    && let Some(name) = current =>
            {
                return Ok(Some((name, self.page == Page::Sources && self.changed())));
            }
            Char('u') => {
                if let Some((name, rev)) = self.undo.as_ref() {
                    let restored = self.db.undo_library_edit(name, *rev)?;
                    let (name, _) = self.undo.take().unwrap();
                    self.reload(Some(&name))?;
                    self.notice = format!("Restored {name} · v{restored}");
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
            Char('a' | 'w' | 'F' | 'U' | 'A' | 'g') if self.chat.sending.is_some() => {
                self.open_chat()
            }
            Char('a' | 'w' | 'F' | 'U' | 'A') if self.pending.is_some() => {
                self.page = Page::Answer;
                self.reading = true;
                self.scroll = 0;
            }
            Char('a' | 'w' | 'F' | 'U' | 'o') if self.reviewing_article() => {
                self.page = Page::Answer;
                self.reading = true;
                self.scroll = 0;
                self.notice = "Apply or discard this update first.".into();
            }
            Char('E') if let Some(request) = self.editable_request() => {
                let article = request.article.clone();
                self.agent = Agent::load(&self.db, self.agent.name)?;
                self.article_key = article;
                self.prompt(Prompt::Ask);
            }
            Char('A') => self.open_setup()?,
            Char('d') if self.visible_article().is_some() => self.prompt(Prompt::Details),
            Char('U' | 'o') if self.can_refresh() => self.refresh_article(code == Char('o'))?,
            Char('U') => self.notice = "Open the current article to update it.".into(),
            Char('F') if cfg!(target_os = "macos") && self.visible_article().is_some() => {
                self.preview_check()?
            }
            Char('d' | 'F') => self.notice = "Open a saved article or its history first.".into(),
            Char('a' | 'w') if self.selection().next().is_some() => {
                self.agent = Agent::load(&self.db, self.agent.name)?;
                self.article_key = None;
                self.prompt(if code == Char('a') {
                    Prompt::Ask
                } else {
                    Prompt::Article
                });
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
            self.sources = view::sources(self).into();
        }
    }

    fn changed(&self) -> bool {
        self.note.as_ref().is_some_and(notes::Note::stale)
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

#[cfg(test)]
mod tests;
