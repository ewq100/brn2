//! Terminal setup, external editor handoff and event loop. Clicks and
//! keyboard input use the same commands and the same app state.
use super::*;
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyEventKind,
    },
    execute,
    terminal::{EnterAlternateScreen, enable_raw_mode},
};
use std::io::{IsTerminal, stdout};

impl App {
    fn target(&self, event: MouseEvent) -> Option<(ratatui::layout::Rect, view::Target)> {
        self.targets
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains((event.column, event.row).into()))
            .cloned()
    }

    pub(super) fn hover_target(&self, event: MouseEvent) -> Option<ratatui::layout::Rect> {
        use view::Target::*;
        if !self.mouse {
            return None;
        }
        let (rect, action) = self.target(event)?;
        match action {
            Reader | Library | AnswerBody | Editor(..) | Work(work::Action::Focus(..)) => None,
            Navigate(to) if self.destination() == to && self.page != Page::Linked => None,
            Navigate(navigation::Destination::CatchUp)
                if self.chat.history.scope.keys().is_some() || self.pending.is_some() =>
            {
                None
            }
            Navigate(navigation::Destination::Work) if self.pending.is_some() => None,
            Chat('d') if self.chat.has_drafts() => None,
            Chat(_) if self.pending.is_some() => None,
            _ => Some(rect),
        }
    }

    pub(super) fn mouse_event(&mut self, event: MouseEvent) -> Result<Option<KeyEvent>, Failure> {
        use MouseEventKind::{ScrollDown, ScrollUp};
        use view::Target;
        let (hit, target) = self.target(event).unzip();
        let down = event.kind == ScrollDown;
        if matches!(event.kind, ScrollDown | ScrollUp) {
            if matches!(target, Some(Target::AnswerBody))
                || (self.inspecting_answer()
                    && matches!(target, Some(Target::Citation(Some(_), ..))))
            {
                self.scroll_answer(down);
                return Ok(None);
            }
            if let Some(panel) = self.comparison.as_mut() {
                scroll_key(&mut panel.scroll, if down { PageDown } else { PageUp }, 3);
                return Ok(None);
            }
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
            if self.page == Page::Chat && self.prompt.is_none() {
                if let Some(c) = &mut self.chat.catchup {
                    c.wheel(down);
                    self.chat.focus = chat::Focus::Changes;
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
                self.active_find().follow = false;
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
                Some(
                    Target::Editor(..)
                        | Target::Work(work::Action::Focus(..))
                        | Target::ResumeQuestion
                )
            )
        {
            let resume = matches!(target, Some(Target::ResumeQuestion));
            if let (Some(rect), Some(Target::Work(action))) = (hit, target) {
                self.work_action(action, event.column - rect.x)?;
            }
            if let Some(text) = clipboard::paste() {
                if resume {
                    self.open_chat();
                }
                self.paste(&text);
            } else {
                self.notice = "No clipboard text · try Cmd+V".into();
            }
        } else if event.kind == MouseEventKind::Down(MouseButton::Left) {
            self.chat.focus = match target {
                Some(Target::Editor(..) | Target::Key(Enter) | Target::ResumeQuestion)
                    if self.chat_editor() && self.picker.is_none() && !self.in_work() =>
                {
                    chat::Focus::Draft
                }
                _ => self.chat.default_focus(),
            };
            match target {
                Some(Target::Navigate(to)) => self.navigate(to)?,
                Some(Target::Chat(command)) => self.chat_command(command)?,
                Some(Target::Key(key)) => return Ok(Some(key.into())),
                Some(Target::Catch(action)) => self.catch_action(action)?,
                Some(Target::Work(action)) => {
                    self.work_action(action, event.column - hit.unwrap().x)?
                }
                Some(Target::WorkSource { entry, proof }) => self.inspect_work(proof, entry)?,
                Some(Target::Control(c)) => {
                    return Ok(Some(KeyEvent::new(Char(c), KeyModifiers::CONTROL)));
                }
                Some(Target::Editor(start, end)) => {
                    let col = event.column - hit.unwrap().x;
                    let field = if let Some(p) = self.picker.as_mut() {
                        &mut p.filter
                    } else if let Some(review) = &mut self.review {
                        review.input_mut()
                    } else if self.chat_editor() {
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
                Some(Target::Citation(turn, index, words)) => {
                    if turn.is_some() && self.inspecting_answer() {
                        self.open_chat();
                    }
                    self.citation(turn, index, words.as_deref())?
                }
                Some(Target::SuggestionReview(index)) => self.review_proposal(Some(index))?,
                Some(Target::ResumeQuestion) => self.open_chat(),
                Some(Target::ScrollAnswer(down)) => self.scroll_answer(down),
                Some(Target::AnswerSources(index)) => self.answer_sources(index)?,
                Some(Target::CopyAnswer(index)) => {
                    self.notice = clipboard::copy(&self.chat.history.turns[index].answer);
                }
                Some(Target::Keep(index)) => self.keep_answer(index),
                Some(Target::Words(index)) => self.keep_words(Some(index)),
                Some(Target::Remembered(index)) => {
                    if let Some(source) = &self.chat.history.turns[index].memory {
                        self.follow_source(
                            self.opened_link(&source.key, source.revision)?,
                            Some(index),
                            None,
                        )?;
                    }
                }
                Some(Target::Starter(i)) => self.activate_starter(i)?,
                Some(Target::Read(name)) => self.follow_current(&name)?,
                Some(Target::Note(index)) => self.select(index)?,
                Some(Target::Reader) => self.reading = true,
                Some(Target::Library) if !self.keys.is_empty() => self.select(self.index)?,
                _ => {}
            }
        }
        Ok(None)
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
        let result = shell::edit(&mut self.db, &self.dir, &name, review, None);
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
}

pub fn start(dir: &Path, inbox: Option<&Path>) -> Result<(), Failure> {
    if !std::io::stdin().is_terminal() || !stdout().is_terminal() {
        return Err((2, "input", "Open tui in an interactive terminal.".into()));
    }
    let mut terminal = ratatui::try_init().map_err(input_error)?;
    let result = visit(dir, inbox, &mut terminal, false);
    let _ = execute!(stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    result
}

// The original session stays live on the stack, including its cursor and draft.
fn visit(
    dir: &Path,
    inbox: Option<&Path>,
    terminal: &mut ratatui::DefaultTerminal,
    recovered: bool,
) -> Result<(), Failure> {
    if recovered && !dir.join("brn2.sqlite3").is_file() {
        return Err((4, "missing", "The recovered library has moved.".into()));
    }
    let mut app = App::open(dir)?;
    app.recovered = recovered;
    if let Some(folder) = inbox {
        if !folder.is_dir() {
            return Err((2, "input", "Choose an existing inbox folder.".into()));
        }
        app.inbox = folder.to_owned();
    }
    app.imports = Some(crate::inbox::watch::Watch::start(dir, app.inbox.clone())?);
    let result = run(&mut app, terminal);
    if let Some(turn) = app.pending {
        app.progress.cancel.store(true, Ordering::Relaxed);
        let _ = turn.join();
    }
    result.map_err(input_error)
}

fn run(app: &mut App, terminal: &mut ratatui::DefaultTerminal) -> std::io::Result<()> {
    execute!(stdout(), EnableBracketedPaste, EnableMouseCapture)?;
    let mut drag: Option<clipboard::Drag> = None;
    let mut copied = None;
    let mut hover = None;
    loop {
        if app.finish() {
            hover = None;
            copied = None;
            drag = None;
        }
        #[cfg(target_os = "macos")]
        if let Some(result) = app.preview.finish(preview::open) {
            drag = None;
            app.notice = result.unwrap_or_else(|(_, _, message)| message);
        }
        if app.check_inbox() {
            hover = None;
            copied = None;
            drag = None;
        }
        let frame = terminal.draw(|frame| {
            view::draw(frame, app);
            if let Some(rect) = hover {
                view::hover(frame, app, rect);
            }
            if let Some(selection) = drag.as_ref().or(copied.as_ref()) {
                if app.targets.iter().any(|(rect, target)| {
                    *rect == selection.area && matches!(target, view::Target::Reader)
                }) {
                    view::highlight(frame, app, selection);
                } else {
                    drag = None;
                    copied = None;
                }
            }
        })?;
        let event = loop {
            let busy = app.pending.is_some() || app.copying();
            let timeout = if busy { 100 } else { 350 };
            if !event::poll(Duration::from_millis(timeout))? {
                #[cfg(target_os = "macos")]
                if app.preview.ready() {
                    break None;
                }
                if app.check_inbox() || app.check_work() {
                    hover = None;
                    copied = None;
                    drag = None;
                    break None;
                }
                if busy {
                    break None;
                }
                continue;
            }
            let event = event::read()?;
            if let Event::Mouse(mouse) = event
                && mouse.kind == MouseEventKind::Moved
            {
                let next = app.hover_target(mouse);
                if drag.is_some() || hover == next {
                    continue;
                }
                hover = next;
                break None;
            }
            hover = None;
            copied = None;
            if let Event::Mouse(mouse) = event {
                match mouse.kind {
                    MouseEventKind::Drag(MouseButton::Left) if let Some(selection) = &mut drag => {
                        selection.extend(mouse.column, mouse.row);
                        break None;
                    }
                    MouseEventKind::Up(MouseButton::Left)
                        if let Some(mut selection) = drag.take() =>
                    {
                        selection.extend(mouse.column, mouse.row);
                        if selection.anchor == selection.end {
                            // Route a click through the same handler as every
                            // other button. A drag copies without activating it.
                            break Some(Event::Mouse(MouseEvent {
                                kind: MouseEventKind::Down(MouseButton::Left),
                                ..mouse
                            }));
                        }
                        let text = selection.text(frame.buffer);
                        if !text.trim().is_empty() {
                            app.notice = clipboard::copy(&text);
                            // Keep the copied range visible until the next interaction.
                            copied = Some(selection);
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
                                        | view::Target::Editor(..)
                                        | view::Target::Catch(catchup::Action::Inspect(_))
                                        | view::Target::WorkSource { .. }
                                        | view::Target::Citation(..)
                                        | view::Target::SuggestionReview(_)
                                        | view::Target::AnswerBody
                                        | view::Target::AnswerSources(_)
                                        | view::Target::CopyAnswer(_)
                                        | view::Target::Keep(_)
                                        | view::Target::Words(_)
                                        | view::Target::Remembered(_)
                                ))
                            )
                            && let Some((rect, _)) = app.targets.iter().find(|(rect, t)| {
                                matches!(t, view::Target::Reader)
                                    && rect.contains((mouse.column, mouse.row).into())
                            }) =>
                    {
                        // Defer focus until release. Focusing can hide the sidebar
                        // and reflow the document under the pointer.
                        drag = Some(clipboard::Drag::new(*rect, mouse.column, mouse.row));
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
            Ok(Some((name, review))) => app.edit(terminal, name, review)?,
            Ok(None) => {}
            Err((_, _, message)) => app.notice = message,
        }
        if let Some(folder) = app.open_recovered() {
            app.notice = match visit(&folder, None, terminal, true) {
                Ok(()) => "Back in the original library.".into(),
                Err((_, _, message)) => message,
            };
        } else if mouse == app.mouse {
            continue;
        }
        if app.mouse {
            execute!(stdout(), EnableMouseCapture)?;
        } else {
            execute!(stdout(), DisableMouseCapture)?;
        }
    }
}
