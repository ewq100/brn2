//! Full-screen owner workspace. Same notes, editor and agent calls as the CLI.
mod view;
use crate::{Edit, Failure, Notes, input_error, notes, shell, storage};
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode::*, KeyEvent,
        KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{EnterAlternateScreen, enable_raw_mode},
};
use std::{
    collections::BTreeSet,
    io::{IsTerminal, stdout},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

#[derive(PartialEq, Copy, Clone)]
enum Page {
    Note,
    Sources,
    Answer,
    Help,
}

#[derive(PartialEq, Copy, Clone)]
enum Prompt {
    Search,
    Create,
    Article,
    Ask,
}

type Turn = Result<serde_json::Value, Failure>;

struct App<'a> {
    dir: &'a Path,
    db: Notes,
    keys: Vec<String>,
    attention: usize,
    query: Option<String>,
    index: usize,
    note: Option<notes::Note>,
    page: Page,
    reading: bool,
    scroll: u16,
    prompt: Option<Prompt>,
    input: String,
    notice: String,
    undo: Option<(String, i64)>,
    marked: BTreeSet<String>,
    agent: &'static str,
    pending: Option<JoinHandle<Turn>>,
    cancel: Arc<AtomicBool>,
    answer: String,
    article_key: Option<String>,
    #[cfg(target_os = "macos")]
    article: Option<crate::knowledge::Article>,
}

impl<'a> App<'a> {
    fn open(dir: &'a Path) -> Result<Self, Failure> {
        let mut app = Self {
            dir,
            db: Notes::open(dir).map_err(storage)?,
            keys: vec![],
            attention: 0,
            query: None,
            index: 0,
            note: None,
            page: Page::Note,
            reading: false,
            scroll: 0,
            prompt: None,
            input: String::new(),
            notice: String::new(),
            undo: None,
            marked: BTreeSet::new(),
            agent: "codex",
            pending: None,
            cancel: Arc::default(),
            answer: String::new(),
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

    fn reload(&mut self, prefer: Option<&str>) -> Result<(), Failure> {
        let (keys, count) = if let Some(q) = &self.query {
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
        self.note = None;
        if let Some(key) = self.keys.get(self.index) {
            self.note = Some(self.db.read(key, None).map_err(storage)?);
        }
        Ok(())
    }

    fn scope(&self) -> Vec<String> {
        if self.marked.is_empty() {
            self.key().map(str::to_owned).into_iter().collect()
        } else {
            self.marked.iter().cloned().collect()
        }
    }

    fn ask(&mut self, question: String) -> Result<(), Failure> {
        #[cfg(target_os = "macos")]
        {
            let keys = self.scope();
            let agent = self.agent;
            let dir = self.dir.to_owned();
            self.answer = format!("{agent}  ·  {}\n\n{question}\n\n", keys.join(", "));
            self.article = self
                .article_key
                .take()
                .map(|key| crate::knowledge::Article::prepare(&mut self.db, &key, &keys, &question))
                .transpose()?;
            let question = self
                .article
                .as_ref()
                .map(|article| article.prompt.clone())
                .unwrap_or(question);
            self.page = Page::Answer;
            self.reading = true;
            self.scroll = 0;
            self.cancel.store(false, Ordering::Relaxed);
            let stop = Arc::clone(&self.cancel);
            self.pending = Some(std::thread::spawn(move || {
                crate::investigation::ask_cancellable(&dir, agent, &keys, &question, &stop)
            }));
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = question;
            self.notice = "Agents require macOS.".into();
        }
        Ok(())
    }

    fn finish(&mut self) {
        if let Some(turn) = self.pending.take_if(|job| job.is_finished()) {
            let result = turn
                .join()
                .unwrap_or_else(|_| Err((5, "agent", "Agent stopped unexpectedly.".into())));
            #[cfg(target_os = "macos")]
            let article = self.article.take();
            if self.cancel.load(Ordering::Relaxed) {
                self.answer.push_str("Stopped.");
            } else {
                #[cfg(target_os = "macos")]
                let result = match article {
                    Some(article) => result.and_then(|reply| article.save(&mut self.db, reply)),
                    None => result,
                };
                match result {
                    Ok(reply) => {
                        if let Some(key) = reply["key"].as_str() {
                            if reply["changed"] == true {
                                let rev = reply["revision"].as_i64().unwrap();
                                self.undo = (rev > 1).then(|| (key.to_owned(), rev));
                                self.answer.push_str(&format!("Saved {key}  ·  v{rev}\n\n"));
                                if self.page == Page::Answer && self.prompt.is_none() {
                                    self.query = None;
                                    if let Err((_, _, message)) = self.reload(Some(key)) {
                                        self.notice = message;
                                    }
                                    self.page = Page::Answer;
                                    self.reading = true;
                                }
                            } else {
                                self.answer.push_str("No change saved.\n");
                            }
                        }
                        if let (Some(model), Some(route)) =
                            (reply["model"].as_str(), reply["route"].as_str())
                        {
                            self.answer.push_str(&format!("{model}  ·  {route}\n"));
                        }
                        if let Some(opened) = reply["opened"].as_array() {
                            self.answer.push_str("Opened");
                            for n in opened {
                                self.answer.push_str(&format!(
                                    "  {}@{}",
                                    n["key"].as_str().unwrap_or("?"),
                                    n["revision"]
                                ));
                            }
                        }
                        self.answer.push_str("\n\n");
                        self.answer
                            .push_str(reply["answer"].as_str().unwrap_or("No answer."));
                    }
                    Err((_, _, message)) => self.answer.push_str(&message),
                }
            }
            if self.page != Page::Answer {
                self.notice = "Agent finished   g  View answer".into();
            }
        }
    }

    fn prompt(&mut self, mode: Prompt) {
        self.input.clear();
        self.prompt = Some(mode);
        self.scroll = 0;
    }

    fn handle(&mut self, key: KeyEvent, height: u16) -> Result<Option<(String, bool)>, Failure> {
        self.notice.clear();
        if let Some(prompt) = self.prompt {
            match key.code {
                Esc => {
                    self.prompt = None;
                    self.article_key = None;
                }
                Down | PageDown if prompt == Prompt::Ask => {
                    self.scroll = self.scroll.saturating_add(1)
                }
                Up | PageUp if prompt == Prompt::Ask => self.scroll = self.scroll.saturating_sub(1),
                Char(c) => self.input.push(c),
                Backspace => {
                    self.input.pop();
                }
                Tab if prompt == Prompt::Ask => {
                    self.agent = if self.agent == "codex" {
                        "kiro"
                    } else {
                        "codex"
                    }
                }
                Enter => {
                    let text = self.input.trim().to_owned();
                    if text.is_empty() && prompt != Prompt::Search {
                        return Ok(None);
                    }
                    self.prompt = None;
                    match prompt {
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
                    }
                }
                _ => {}
            }
            return Ok(None);
        }
        let current = self.key().map(str::to_owned);
        match key.code {
            Esc if self.reading || self.page != Page::Note => self.select(self.index)?,
            Esc if self.query.is_some() => {
                self.query = None;
                self.reload(current.as_deref())?;
            }
            Esc => self.marked.clear(),
            PageDown | PageUp => {
                let step = height.saturating_sub(9).max(1);
                self.scroll = if key.code == PageDown {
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
            End if self.reading => self.scroll = u16::MAX,
            Home => self.select(0)?,
            End => self.select(usize::MAX)?,
            Enter | Tab if self.page != Page::Note => self.select(self.index)?,
            Enter | Tab => self.reading = !self.reading,
            Char('/') => self.prompt(Prompt::Search),
            Char('n') => self.prompt(Prompt::Create),
            Char('R') => self.reload(current.as_deref())?,
            Char('e' | 'r')
                if matches!(self.page, Page::Note | Page::Sources)
                    && let Some(name) = current =>
            {
                return Ok(Some((name, key.code == Char('r'))));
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
                if !self.marked.remove(&name) {
                    self.marked.insert(name);
                }
            }
            Char('x') if self.pending.is_some() => {
                self.cancel.store(true, Ordering::Relaxed);
                self.notice = "Stopping agent…".into();
            }
            Char('a' | 'w') if self.pending.is_some() => {
                self.page = Page::Answer;
                self.reading = true;
                self.scroll = 0;
            }
            Char('a') if !self.scope().is_empty() => {
                self.article_key = None;
                self.prompt(Prompt::Ask);
            }
            Char('w') if !self.scope().is_empty() => self.prompt(Prompt::Article),
            Char('g') if !self.answer.is_empty() => self.show(Page::Answer),
            Char('s') if self.note.is_some() => self.show(Page::Sources),
            Char('?') => self.show(Page::Help),
            _ => {}
        }
        Ok(None)
    }

    fn show(&mut self, page: Page) {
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
        execute!(stdout(), DisableBracketedPaste)?;
        ratatui::try_restore()?;
        let result = shell::edit(&mut self.db, self.dir, &name, review, None);
        enable_raw_mode()?;
        execute!(stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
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

pub fn start(dir: &Path) -> Result<(), Failure> {
    if !std::io::stdin().is_terminal() || !stdout().is_terminal() {
        return Err((2, "input", "Open tui in an interactive terminal.".into()));
    }
    let mut app = App::open(dir)?;
    let result = run(&mut app);
    let _ = execute!(stdout(), DisableBracketedPaste);
    ratatui::restore();
    if let Some(turn) = app.pending {
        app.cancel.store(true, Ordering::Relaxed);
        let _ = turn.join();
    }
    result.map_err(input_error)
}

fn run(app: &mut App) -> std::io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    execute!(stdout(), EnableBracketedPaste)?;
    loop {
        app.finish();
        terminal.draw(|frame| view::draw(frame, app))?;
        if app.pending.is_some() && !event::poll(Duration::from_millis(250))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if (key.code == Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
                    || (key.code == Char('q') && app.prompt.is_none())
                {
                    return Ok(());
                }
                let size = terminal.size()?;
                if size.width < 42 || size.height < 10 {
                    app.prompt = None;
                    continue;
                }
                match app.handle(key, size.height) {
                    Ok(Some((name, review))) => app.edit(&mut terminal, name, review)?,
                    Ok(None) => {}
                    Err((_, _, message)) => app.notice = message,
                }
            }
            Event::Paste(text) if app.prompt.is_some() => {
                app.input.push_str(&text.replace(['\n', '\r'], " "))
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
