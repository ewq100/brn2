use super::{
    App, Failure, Input, Page, catchup, links,
    notes::{self, Link},
};
use ratatui::crossterm::event::{KeyCode, KeyCode::*, KeyEvent};
use std::collections::BTreeSet;

pub(super) enum Selection {
    Project(Option<String>),
    Pins,
    Sources(std::collections::BTreeMap<String, i64>),
}

pub(super) enum Kind {
    Commands,
    ChatActions,
    Client,
    Effort,
    Scope(Vec<super::projects::Choice>),
    Members,
    Checklist(Selection, BTreeSet<String>),
    ProjectName(Vec<String>),
    ForgetProject(String),
    Memories(Vec<notes::memory::Memory>),
    ForgetMemory(notes::Source),
    Chats {
        locations: Vec<(i64, usize)>,
        quote_in: Option<notes::ChatScope>,
        words: bool,
    },
    Documents,
    WorkNote(Vec<notes::Source>),
    WorkVersion(Vec<i64>),
    Saves(String, Vec<i64>),
    Changes,
    Updates(Vec<String>),
    FindWork(Vec<String>),
    Passages {
        key: String,
        revision: i64,
        ranges: Vec<std::ops::Range<usize>>,
    },
    Suggestions(Vec<usize>),
    Open,
    Sort,
    Matches(Vec<notes::Source>, Vec<String>),
    Evidence,
    Links(Vec<Link>, Option<usize>),
    UsedBy(String, Vec<super::notes::Dependent>),
}

pub(super) struct Picker {
    pub kind: Kind,
    pub filter: Input,
    entries: Vec<(String, Option<char>)>,
    pub matches: Vec<usize>,
    pub selected: usize,
}

fn chat_terms(input: &str, words: bool) -> Vec<String> {
    if words {
        input.split_whitespace().map(str::to_owned).collect()
    } else if input.trim().is_empty() {
        vec![]
    } else {
        vec![input.trim().into()]
    }
}

impl Picker {
    pub fn show_routes(&self) -> bool {
        matches!(self.kind, Kind::Commands | Kind::ChatActions) && self.filter.text.is_empty()
    }

    pub fn effort(app: &App) -> Self {
        let current = app.input.text.split_whitespace().nth(1);
        let levels = app.agent.efforts().split_whitespace();
        let index = levels.clone().position(|e| Some(e) == current);
        let mut picker = Self::notes(Kind::Effort, levels.map(str::to_owned).collect());
        picker.selected = index.unwrap_or(0);
        picker
    }

    pub fn work_actions(app: &App) -> Self {
        let mut actions = vec![
            ('n', "Add a task"),
            ('/', "Find tasks"),
            ('R', "Refresh tasks"),
        ];
        if let Some(item) = app.work.current() {
            use crate::notes::work::Status;
            if item.status != Status::Cancelled {
                actions.push(('d', "Record completion"));
            }
            if matches!(item.status, Status::Mine | Status::Waiting) {
                actions.push(('e', "Edit task"));
            } else {
                actions.push(('r', "Reopen task"));
            }
            actions.push(('h', "Task history"));
            if item.outstanding() {
                actions.push(('x', "Cancel task"));
            }
        }
        Self::actions(Kind::Commands, actions)
    }

    pub fn chat_actions(app: &App) -> Self {
        let mut actions = vec![('m', "My work · tasks and follow-ups")];
        if !app.chat.draft.text.is_empty() {
            actions.push(('U', "Clear draft · all lines and quote"));
        } else if app.chat.cleared.is_some() {
            actions.push(('J', "Undo clear · restore draft"));
        }
        if app.chat.catchup.is_none() && app.first_note() {
            actions.insert(
                0,
                (
                    's',
                    if app.chat.draft.text.is_empty() {
                        "New note"
                    } else {
                        "Review first note"
                    },
                ),
            );
            actions.extend([
                ('f', "Import a file"),
                ('1', "Setup · clients, model and effort"),
                ('R', "Chats · resume a saved conversation"),
                ('A', "Choose agent · Codex or Kiro"),
                ('K', "Review updates · notes with changed evidence"),
            ]);
            return Self::actions(Kind::ChatActions, actions);
        }
        if app.chat.catchup.is_none() {
            actions.push(('4', "Find in notes · current scope"));
        }
        if let Some(c) = &app.chat.catchup {
            if !c.report.items.is_empty() {
                actions.push(('4', "Find a change · names, titles and previews"));
            }
            if c.can_mark() {
                actions.insert(0, ('M', "Mark reviewed · entire New list"));
            }
            actions.push(('5', "Refresh changes"));
            if c.period == notes::catchup::Period::New && c.report.last_check.is_some() {
                actions.push(('6', "Undo review"));
            }
        }
        if let Some(c) = &app.chat.catchup
            && let Some(detail) = &c.detail
        {
            if let Some(q) = &detail.quote {
                actions.push((
                    '0',
                    if app.chat.has_quote() && app.chat.draft.text.ends_with(&q.text) {
                        "Remove quote from question"
                    } else {
                        "Quote change in question"
                    },
                ));
            }
            if c.focus().is_some_and(|item| item.saves > 1) {
                actions.push(('9', "All saves in this change"));
            }
        }
        if app.pending.is_none() && app.chat.history.scope.keys().is_none() {
            actions.push(('K', "Review updates · notes with changed evidence"));
            actions.push(('P', "Pinned notes · Library questions"));
            actions.push(('B', "Memories · review or forget"));
            actions.push((
                '3',
                if app.chat.catchup.is_some() {
                    "Back to conversation"
                } else {
                    "Catch up · what changed since I last checked?"
                },
            ));
        }
        if app
            .chat
            .catchup
            .as_ref()
            .is_some_and(|c| c.detail.is_some())
        {
            actions.push(('l', "Used by · what relies on this source?"));
        } else if !app.chat.history.turns.is_empty() {
            actions.push(('l', "Inspect opened sources"));
        }
        if !app.chat.history.turns.is_empty() {
            actions.push(('b', "Scroll to latest reply"));
        }
        if app.pending.is_some() {
            actions.push(('x', "Stop agent"));
        } else {
            if app.chat.other_draft() {
                actions.push(('7', "Other draft · switch without sending"));
            }
            if app.chat.catchup.is_none() && !app.chat.own_draft().is_empty() {
                actions.push(('9', "Save draft as a note"));
            }
            if app.chat.catchup.is_none() && !app.chat.history.turns.is_empty() {
                actions.push(('8', "Save my words as a note"));
                actions.push(('6', "Recheck the answer · draft a follow-up"));
            }
            if cfg!(target_os = "macos")
                && app.chat.catchup.is_none()
                && app
                    .chat
                    .context_turns()
                    .last()
                    .is_some_and(|t| !t.opened.is_empty())
            {
                actions.push(('5', "Keep answer as a cited article"));
            }
            if app.chat.history.turns.iter().any(|t| t.pending()) {
                actions.push(('q', "Review suggestions"));
            }
            if app.chat.history.undoable().is_some() {
                actions.push(('z', "Review undo of last edit"));
            }
            if app.chat.has_quote() {
                actions.push(('r', "Remove quote from draft"));
            }
            actions.extend([
                ('A', "Choose agent · Codex or Kiro"),
                ('e', "Edit a document"),
                ('o', "Choose scope · starts fresh"),
                (
                    'R',
                    if app.chat.draft.text.is_empty() {
                        "Chats · resume a saved conversation"
                    } else {
                        "Chats · quote an earlier answer in this scope"
                    },
                ),
                ('d', "New chat"),
                (
                    't',
                    if app.chat.history.temporary {
                        "New saved conversation"
                    } else {
                        "New temporary conversation"
                    },
                ),
                ('f', "Import a file"),
                ('s', "Capture a note"),
                ('1', "Setup · clients, model and effort"),
            ]);
        }
        #[cfg(target_os = "macos")]
        if let Some(turn) = app.chat.context_turns().last() {
            actions.push((
                'y',
                if app.chat.recall.is_some() {
                    "Copy selected answer"
                } else {
                    "Copy last answer"
                },
            ));
            if !turn.pages.is_empty() {
                actions.push(('g', "View inspected PDF pages"));
            }
        }
        Self::actions(Kind::ChatActions, actions)
    }

    pub fn commands(app: &App) -> Self {
        let mut items = vec![
            ('Q', "Resume chat · Ask BRN"),
            ('W', "My work · tasks and follow-ups"),
            ('K', "Review updates · notes with changed evidence"),
            ('P', "Pinned notes · Library questions"),
            ('B', "Memories · review or forget"),
            ('@', "Open a note"),
            (
                '/',
                if matches!(app.page, Page::Linked | Page::History) {
                    "Find here · inside this revision"
                } else {
                    "Search all text"
                },
            ),
            ('c', "Capture a note"),
            ('i', "Import a file or scan a folder"),
            ('I', "Inbox location and processing results"),
            ('n', "New note in external editor"),
        ];
        if cfg!(target_os = "macos") && app.copy_body().is_some() {
            items.push((
                'y',
                if app.page == Page::Answer {
                    "Copy answer"
                } else {
                    "Copy note"
                },
            ));
        }
        if app.can_search_past() {
            items.push(('z', "Sort results or choose a save date"));
            items.push(('H', "Find this wording in past versions"));
        }
        if app.editable_request().is_some() {
            items.push(('E', "Edit request"));
        }
        if app.can_compare() {
            items.push(('C', "Compare saved versions"));
        }
        if app.can_quote_passage() {
            items.push(('J', "Quote passage in chat"));
        }
        if app.page == Page::Answer && !app.opened.is_empty() {
            items.push(('l', "Browse notes opened by the agent"));
        }
        if app.older_link() {
            items.push(('N', "Newest version of this source"));
        }
        if app.page == Page::Answer && app.reviewing_article() {
            items.extend([
                ('S', "Apply article update"),
                ('D', "Discard article update"),
            ]);
        }
        if app.page == Page::Answer && app.response.as_ref().is_some_and(|r| r.follow_up.is_some())
        {
            items.push(('f', "Follow up in a temporary conversation"));
        }
        if app.note.is_some() || app.page == Page::Linked {
            if app.page == Page::Note {
                items.push(('f', "Find here · inside this note"));
                items.push((
                    '*',
                    if app.is_pinned() {
                        "Unpin from Library questions"
                    } else {
                        "Pin for Library questions"
                    },
                ));
            }
            if app.reader_note().is_some() {
                items.push((
                    'l',
                    if app.reader_note().is_some_and(notes::Note::is_email) {
                        "Browse email replies and links"
                    } else {
                        "Browse links and backlinks"
                    },
                ));
                items.push(('L', "Used by · what relies on this source?"));
                items.push(('T', "Tasks for this document"));
            }
            if cfg!(target_os = "macos") && app.reader_note().is_some_and(|n| n.pdf.is_some()) {
                items.push(('v', "View PDF in Preview"));
            }
            if app.pdf_pages().is_some() {
                items.push(('p', "Open PDF page in Preview"));
            }
            items.extend([
                (
                    '1',
                    if app
                        .trail
                        .first()
                        .is_some_and(|visit| visit.from == Page::Answer)
                    {
                        "Return to agent response"
                    } else if app.page == Page::Linked {
                        "Return to starting note"
                    } else {
                        "Read current note"
                    },
                ),
                ('s', "Compare sources"),
                ('h', "Revision history"),
                (' ', "Mark or unmark evidence"),
            ]);
            if app.reader_note().is_some_and(|n| n.work_status.is_some()) {
                items.push(('e', "View task in My work"));
            } else if matches!(app.page, Page::Note | Page::Sources) {
                if app.note.as_ref().is_some_and(|note| note.editable()) {
                    items.push(('e', "Edit note in BRN"));
                }
                items.extend([
                    ('E', "Edit in external editor"),
                    ('r', "Review evidence and revise"),
                ]);
            }
        }
        #[cfg(target_os = "macos")]
        if app.has_viewed_pages() {
            items.push(('v', "View inspected page in Preview"));
        }
        if app.pending.is_some() {
            items.push(('x', "Stop agent"));
        } else {
            items.push(('A', "Agent settings · setup, model and effort"));
            if app.page != Page::History && app.selection().next().is_some() {
                items.extend([
                    (
                        'a',
                        if app.paused_question() {
                            "Resume question"
                        } else {
                            "Ask a question"
                        },
                    ),
                    ('w', "Write a cited article from selected notes"),
                ]);
            }
        }
        if app.visible_article().is_some() {
            if app.can_refresh() {
                items.push(('U', "Update article from current sources"));
                items.push(('o', "Choose sources for this article"));
            }
            items.push(('d', "Writing details · version and instructions"));
            if cfg!(target_os = "macos") && app.pending.is_none() {
                items.push(('F', "Check facts against original sources"));
            }
        }
        if !app.answer.is_empty() {
            items.push(('g', "Latest agent response"));
        }
        if app.undo.is_some() {
            items.push(('u', "Undo last revision"));
        }
        if app.page == Page::Sources {
            if app.note.as_ref().is_some_and(|n| !n.inputs.is_empty()) {
                items.push(('l', "Browse evidence · recorded and latest versions"));
            }
            if app.changed() {
                items.push(('f', "Toggle full evidence"));
            }
        }
        items.extend([
            ('b', "Toggle sidebar"),
            ('m', "Toggle Markdown preview"),
            ('t', "Switch light / dark theme"),
            ('M', "Toggle mouse support"),
            ('R', "Reload workspace"),
            ('?', "Keyboard shortcuts"),
        ]);
        if app.page == Page::Linked {
            items.retain(|(key, _)| super::links::reader_key(*key));
            if app.edit_from_link() {
                items.push(('e', "Edit a passage"));
            }
        }
        Self::actions(Kind::Commands, items)
    }

    fn actions(kind: Kind, items: Vec<(char, &str)>) -> Self {
        Self::new(
            kind,
            items
                .into_iter()
                .map(|(key, name)| (name.to_owned(), Some(key)))
                .collect(),
        )
    }

    pub fn passages(hits: Vec<crate::search::Preview>, terms: Vec<String>) -> Self {
        let (sources, labels) = hits
            .into_iter()
            .map(|hit| {
                (
                    notes::Source {
                        key: hit.key,
                        revision: hit.revision,
                    },
                    hit.preview,
                )
            })
            .unzip();
        Self::notes(Kind::Matches(sources, terms), labels)
    }

    pub fn links(links: Vec<Link>) -> Self {
        Self::source_list(links, None)
    }

    pub fn source_list(links: Vec<Link>, turn: Option<usize>) -> Self {
        let entries = links.iter().map(|link| (link.key.clone(), None)).collect();
        Self::new(Kind::Links(links, turn), entries)
    }

    pub fn link_at(&self, row: usize) -> Option<&Link> {
        match &self.kind {
            Kind::Links(links, _) => links.get(*self.matches.get(row)?),
            _ => None,
        }
    }

    pub fn notes(kind: Kind, keys: Vec<String>) -> Self {
        Self::new(kind, keys.into_iter().map(|name| (name, None)).collect())
    }

    pub fn checklist(goal: Selection, keys: BTreeSet<String>, mut entries: Vec<String>) -> Self {
        entries.sort_by_key(|k| match &goal {
            Selection::Sources(replies) if replies.contains_key(k) => 0,
            _ if keys.contains(k) => 1,
            _ => 2,
        });
        Self::notes(Kind::Checklist(goal, keys), entries)
    }

    fn new(kind: Kind, entries: Vec<(String, Option<char>)>) -> Self {
        Self {
            kind,
            filter: Input::default(),
            matches: (0..entries.len()).collect(),
            entries,
            selected: 0,
        }
    }

    pub fn entry(&self, row: usize) -> Option<&(String, Option<char>)> {
        self.matches.get(row).map(|&i| &self.entries[i])
    }

    pub fn keys(self) -> Vec<String> {
        self.entries.into_iter().map(|(name, _)| name).collect()
    }

    fn edit(&mut self, key: KeyEvent, db: &super::Notes) -> Result<(), super::Failure> {
        if key.code == F(4)
            && let Kind::Chats { words, .. } = &mut self.kind
        {
            *words = !*words;
            return self.refilter(db);
        }
        let last = self.matches.len().saturating_sub(1);
        match key.code {
            Home if self.filter.text.is_empty() => self.selected = 0,
            End if self.filter.text.is_empty() => self.selected = last,
            Up => self.selected = self.selected.checked_sub(1).unwrap_or(last),
            Down | Tab => {
                self.selected = if self.selected >= last {
                    0
                } else {
                    self.selected + 1
                }
            }
            PageUp => self.selected = self.selected.saturating_sub(6),
            PageDown => self.selected = (self.selected + 6).min(last),
            _ => {
                if self.filter.key(key, 60) {
                    self.refilter(db)?;
                }
            }
        }
        Ok(())
    }

    pub fn refilter(&mut self, db: &super::Notes) -> Result<(), super::Failure> {
        self.selected = 0;
        if matches!(self.kind, Kind::ProjectName(_)) {
            self.entries[0].0 = if db.project(self.filter.text.trim()).is_ok() {
                "Name taken · Choose another".into()
            } else {
                "Save and open".into()
            };
            return Ok(());
        }
        let needle = crate::text::fold(self.filter.text.trim());
        if let Kind::Chats {
            locations,
            quote_in,
            words,
        } = &mut self.kind
        {
            (*locations, self.entries) = db
                .recall(&chat_terms(&self.filter.text, *words), quote_in.as_ref())?
                .into_iter()
                .map(|hit| {
                    let preview = hit.preview.split_whitespace().collect::<Vec<_>>().join(" ");
                    let label = if needle.is_empty() && quote_in.is_none() {
                        preview
                    } else {
                        format!("{preview}  ·  #{} / {}", hit.id, hit.turn)
                    };
                    ((hit.id, hit.turn - 1), (label, None))
                })
                .unzip();
            self.matches = (0..locations.len()).collect();
            return Ok(());
        }
        let mut scored = vec![];
        for (i, (name, _)) in self.entries.iter().enumerate() {
            let lower = match &self.kind {
                Kind::Matches(hits, _) => crate::text::fold(&format!("{} {}", hits[i].key, name)),
                Kind::Memories(items) => crate::text::fold(&format!("{} {}", items[i].key, name)),
                _ => crate::text::fold(name),
            };
            // Prefer exact names, prefixes and substrings over scattered letters.
            let score = if lower == needle {
                (0, 0)
            } else if lower.starts_with(&needle) {
                (1, 0)
            } else if let Some(at) = lower.find(&needle) {
                (2, at)
            } else {
                let mut letters = lower.char_indices();
                let mut end = 0;
                if !needle.chars().all(|c| {
                    letters.find(|(_, b)| *b == c).is_some_and(|(i, _)| {
                        end = i;
                        true
                    })
                }) {
                    continue;
                }
                (3, end)
            };
            scored.push((score, i));
        }
        scored.sort_unstable();
        self.matches = scored.into_iter().map(|(_, i)| i).collect();
        Ok(())
    }
}

impl App {
    pub(super) fn is_pinned(&self) -> bool {
        self.key()
            .is_some_and(|key| self.pins.iter().any(|k| k == key))
    }

    pub(super) fn show_memories(&mut self) -> Result<(), Failure> {
        let items = self.db.memories()?;
        let labels = items.iter().map(|m| m.words.clone()).collect();
        self.picker = Some(Picker::notes(Kind::Memories(items), labels));
        Ok(())
    }

    pub(super) fn manage_pins(&mut self) -> Result<(), Failure> {
        self.pins = self.db.pins()?;
        let entries = self.db.keys()?;
        if entries.is_empty() {
            self.notice = "Save a note first to pin it.".into();
        } else {
            self.picker = Some(Picker::checklist(
                Selection::Pins,
                self.pins.iter().cloned().collect(),
                entries,
            ));
        }
        Ok(())
    }

    fn finish_checklist(&mut self) -> Result<(), Failure> {
        let Kind::Checklist(goal, keys) = &self.picker.as_ref().unwrap().kind else {
            return Ok(());
        };
        if keys.is_empty() && !matches!(goal, Selection::Pins) {
            return Ok(());
        }
        match goal {
            Selection::Pins => {
                // Change only what the owner toggled. Another open window
                // might have added a different pin in the meantime.
                let remove = self
                    .pins
                    .iter()
                    .filter(|k| !keys.contains(*k))
                    .map(|k| (k.as_str(), false));
                let add = keys
                    .iter()
                    .filter(|k| !self.pins.contains(k))
                    .map(|k| (k.as_str(), true));
                self.db.change_pins(remove.chain(add))?;
                self.picker = None;
                if self.page == Page::Note {
                    self.pins = self.db.pins()?;
                }
                self.notice = "Pins saved for Library questions.".into();
            }
            Selection::Sources(replies) => {
                self.source_choice = keys
                    .iter()
                    .map(|k| {
                        let revision = match replies.get(k) {
                            Some(&pinned) => pinned,
                            None => self.db.latest(k)?,
                        };
                        Ok((k.clone(), revision))
                    })
                    .collect::<Result<_, notes::Error>>()?;
                self.picker = None;
                self.scroll = 0;
            }
            Selection::Project(name) => {
                self.finish_project(name.clone(), keys.iter().cloned().collect())?
            }
        }
        Ok(())
    }

    // All pickers consume their input. Only the library command palette
    // returns a shortcut to dispatch after it closes.
    pub(super) fn picker_key(&mut self, key: KeyEvent) -> Result<Option<KeyCode>, Failure> {
        let picker = self.picker.as_mut().unwrap();
        match key.code {
            Char(c)
                if picker.show_routes()
                    && let Some((_, _, to)) = super::navigation::TABS
                        .into_iter()
                        .find(|(k, _, _)| *k == c) =>
            {
                self.picker = None;
                self.navigate(to)?;
            }
            F(5) if let Kind::Memories(items) = &picker.kind => {
                if let Some(&i) = picker.matches.get(picker.selected) {
                    let m = &items[i];
                    self.picker = Some(Picker::notes(
                        Kind::ForgetMemory(notes::Source {
                            key: m.key.clone(),
                            revision: m.revision,
                        }),
                        vec![
                            format!("Keep {}", m.key),
                            "Forget · keep chat and history".into(),
                        ],
                    ));
                }
            }
            F(5) => self.finish_checklist()?,
            Enter => return self.choose(),
            Esc => self.picker = None,
            _ => picker.edit(key, &self.db)?,
        }
        Ok(None)
    }

    fn choose(&mut self) -> Result<Option<KeyCode>, Failure> {
        let picker = self.picker.as_ref().unwrap();
        let Some((name, shortcut)) = picker.entry(picker.selected).cloned() else {
            return Ok(None);
        };
        let mut picker = self.picker.take().unwrap();
        let i = picker.matches[picker.selected];
        match picker.kind {
            Kind::Commands => return Ok(shortcut.map(Char)),
            Kind::Client => {
                let agent = super::agents::CLIENTS[i];
                self.agent = crate::agent::Agent::load(&self.db, agent)?;
            }
            Kind::Effort => {
                let model = self
                    .input
                    .text
                    .split_whitespace()
                    .next()
                    .unwrap_or(&self.agent.model);
                let text = format!("{model} {name}");
                self.input = Input::default();
                self.input.insert(&text);
            }
            Kind::ChatActions => {
                if let Some(key) = shortcut {
                    self.chat_command(key)?;
                }
            }
            Kind::Chats {
                locations,
                quote_in,
                words,
            } => {
                let (id, turn) = locations[i];
                let terms = chat_terms(&picker.filter.text, words);
                let needle = crate::text::clues(&terms)
                    .into_iter()
                    .next()
                    .unwrap_or_default();
                if self.in_work() {
                    self.leave_work()?;
                }
                self.open_chat();
                if quote_in.is_some() {
                    self.quote_chat(id, turn, &needle)?;
                } else {
                    self.resume_chat(id, (!needle.is_empty()).then_some((turn, needle)))?;
                }
            }
            Kind::Changes => self.catch_action(catchup::Action::Inspect(i))?,
            Kind::Memories(items) => {
                let m = &items[i];
                self.follow(self.opened_link(&m.key, m.revision)?)?;
            }
            Kind::ForgetMemory(source) => {
                if i == 1 {
                    self.db.forget_memory(&source.key, source.revision)?;
                    if self.page != Page::Chat && self.key() == Some(&source.key) {
                        self.reload(Some(&source.key))?;
                    }
                    self.notice = "Forgot the fact · chat and history kept".into();
                }
            }
            Kind::Updates(keys) => self.open_update(&keys[i])?,
            Kind::Scope(mut choices) => {
                if i < choices.len() {
                    self.choose_scope(choices.swap_remove(i))?;
                } else {
                    self.set_scope(notes::ChatScope::Notes(vec![name]));
                }
            }
            Kind::Members => {
                self.prompt = None;
                self.follow_current(&name)?;
            }
            Kind::Checklist(ref goal, ref mut keys) => {
                if !keys.remove(&name) {
                    if matches!(goal, Selection::Pins) && keys.len() >= brn2::scope::READ_LIMIT {
                        self.picker = Some(picker);
                        return Ok(None);
                    }
                    keys.insert(name);
                }
                self.picker = Some(picker);
            }
            Kind::ProjectName(ref keys) => {
                let name = picker.filter.text.trim();
                if name.is_empty() || self.db.project(name).is_ok() {
                    self.picker = Some(picker);
                } else {
                    let project = self.db.save_project(name, keys.clone())?;
                    self.set_scope(notes::ChatScope::Project(project));
                }
            }
            Kind::ForgetProject(project) => {
                if i == 1 {
                    self.db.forget_project(&project)?;
                    self.notice = "Name removed · Chat scope unchanged".into();
                }
            }
            Kind::Documents => self.choose_passage(name, None)?,
            Kind::WorkNote(sources) => self.choose_work_note(sources[i].clone(), name),
            Kind::WorkVersion(versions) => self.choose_work_version(versions[i], versions[0]),
            Kind::Saves(key, versions) => {
                self.follow(self.opened_link(&key, versions[i])?)?;
            }
            Kind::Sort if i == 3 => self.prompt(super::Prompt::SavedOn),
            Kind::Sort => {
                use super::Order::*;
                let query = self.query.as_mut().unwrap();
                query.order = [Relevance, Newest, Oldest][i];
                query.day = None;
                self.reload(None)?;
            }
            Kind::Matches(ref hits, ref terms) => {
                self.prompt = None;
                let hit = &hits[i];
                self.follow(self.opened_link(&hit.key, hit.revision)?)?;
                self.find = super::view::Find::all(terms);
                self.trail.last_mut().unwrap().results = Some(Box::new(picker));
            }
            Kind::FindWork(keys) => self.select_work(&keys[i])?,
            Kind::Passages {
                key,
                revision,
                ranges,
            } => {
                self.start_passage(key, revision, ranges[i].clone(), &picker.filter.text)?;
            }
            Kind::Suggestions(indices) => self.review_proposal(Some(indices[i]))?,
            Kind::UsedBy(_, items) => {
                let d = &items[i];
                let mut link = self.opened_link(&d.key, d.revision)?;
                link.relation = notes::Relation::Dependent;
                self.follow(link)?;
            }
            Kind::Links(ref entries, turn) => {
                let link = &entries[i];
                if links::available(link) {
                    self.follow_source(link.clone(), turn, None)?;
                } else {
                    self.picker = Some(picker);
                }
            }
            Kind::Open => {
                if !self.keys.contains(&name) {
                    self.keys = picker.keys();
                    self.query = Some(super::Query::default());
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
                        let revision = self.db.latest(&name)?;
                        selected.insert(name, revision);
                    }
                    self.marked = selected;
                }
                self.scroll = 0;
            }
        }
        Ok(None)
    }
}
