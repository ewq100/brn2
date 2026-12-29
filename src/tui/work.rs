//! The work list sits above the conversation or library. Opening a document
//! uses the same pinned reader as citations. Going back never sends a question.
use super::*;
use notes::{
    Source,
    work::{Completion, Record, Status, Work},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Mode {
    Add,
    Edit,
    Complete,
    Cancel,
    Reopen,
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Add,
    Filter(usize),
    Select(usize),
    Focus(usize, usize, usize),
    Date(i32),
    Clear(usize),
    Pick(usize),
    Inspect(bool),
    Start(usize),
}

#[derive(Default)]
pub(super) struct Group {
    pub rows: Vec<usize>,
    pub longest: usize,
}

#[derive(Default)]
pub(super) struct Desk {
    pub clock: Option<(i64, u64, String)>,
    pub unseen: bool,
    pub captures: std::collections::BTreeSet<String>,
    pub depth: Option<usize>,
    pub items: Vec<Record>,
    groups: std::cell::OnceCell<[Group; 5]>,
    pub related: Option<String>,
    pub filter: usize,
    pub selected: usize,
    pub detail: bool,
    pub scroll: usize,
    pub history: Option<Vec<Record>>,
    pub form: Option<Form>,
    pub today: String,
    pub tomorrow: String,
}

pub(super) struct Form {
    pub mode: Mode,
    pub turn: Option<usize>,
    pub item: Option<Record>,
    pub focus: usize,
    pub fields: [Input; 3],
    pub document: Option<String>,
    pub version: Option<i64>,
    pub evidence: Option<Source>,
    pub evidence_label: String,
    pub changed: bool,
}

impl Form {
    pub fn can_confirm(&self) -> bool {
        self.mode == Mode::Complete
            && self.document.is_none()
            && self.evidence.is_none()
            && self.fields[0].text.trim().is_empty()
            && self
                .item
                .as_ref()
                .is_some_and(|r| r.work.completion.is_none())
    }

    pub fn count(&self) -> usize {
        match self.mode {
            Mode::Add | Mode::Edit => 4,
            Mode::Complete => {
                if self.document.is_some() {
                    4
                } else {
                    3
                }
            }
            _ => 1,
        }
    }

    pub fn input(&mut self) -> Option<&mut Input> {
        if self.mode == Mode::Complete && self.focus >= 2 {
            return None;
        }
        self.fields.get_mut(self.focus)
    }

    pub fn paste(&mut self, text: &str) {
        if let Some(input) = self.input() {
            input.insert(&text.replace(['\r', '\n', '\t'], " "));
            self.changed = true;
        }
    }

    fn value(&self) -> Work {
        let field = |i: usize| {
            let text = self.fields[i].text.trim();
            (!text.is_empty()).then(|| text.to_owned())
        };
        let mut work = self
            .item
            .as_ref()
            .map(|r| r.work.clone())
            .unwrap_or_default();
        work.completion = None;
        work.cancelled = false;
        work.reason = None;
        match self.mode {
            Mode::Add | Mode::Edit => {
                work.step = field(0).unwrap_or_default();
                work.waiting_for = field(1);
                work.by = field(2);
                work.document = self.document.clone();
            }
            Mode::Complete => {
                work.completion = Some(Completion {
                    on: field(1).unwrap_or_default(),
                    note: field(0),
                    evidence: self.evidence.clone(),
                    version: self.version,
                });
            }
            Mode::Cancel | Mode::Reopen => {
                work.cancelled = self.mode == Mode::Cancel;
                work.reason = field(0);
            }
        }
        work
    }
}

impl Desk {
    pub fn dirty(&self) -> bool {
        self.form.as_ref().is_some_and(|f| f.changed)
    }

    pub fn reload(&mut self, db: &Notes, prefer: Option<&str>) -> Result<(), Failure> {
        let clock = db.work_clock()?;
        if self.clock.as_ref() != Some(&clock) {
            let items = db.work_list()?;
            self.unseen = db.has_changes(&items, &clock.2, &self.captures)?;
            self.tomorrow = db.local_date(1)?;
            self.today = clock.2.clone();
            self.items = items;
            self.clock = Some(clock);
            self.groups.take();
        }
        let preferred = prefer.and_then(|key| self.items.iter().position(|r| r.key == key));
        if let Some(i) = preferred {
            if !self.in_context(&self.items[i]) {
                self.relate(None);
            }
            if !self.visible().contains(&i) {
                self.filter = if self.items[i].outstanding() { 0 } else { 4 };
            }
        } else if self.depth.is_none() {
            return Ok(());
        }
        let visible = self.visible();
        self.selected = preferred
            .and_then(|i| visible.iter().position(|&row| row == i))
            .unwrap_or(self.selected.min(visible.len().saturating_sub(1)));
        Ok(())
    }

    fn relate(&mut self, document: Option<String>) {
        if self.related != document {
            self.related = document;
            self.groups.take();
        }
    }

    fn in_context(&self, r: &Record) -> bool {
        self.related.is_none() || self.related == r.work.document
    }

    // Built only when My work opens. Movement and resizing reuse the
    // same order, counts and title widths until the records or scope change.
    pub fn groups(&self) -> &[Group; 5] {
        self.groups.get_or_init(|| {
            let mut groups: [Group; 5] = Default::default();
            for (i, record) in self
                .items
                .iter()
                .enumerate()
                .filter(|(_, r)| self.in_context(r))
            {
                let tab = match record.status {
                    Status::Mine => 1,
                    Status::Waiting => 2,
                    Status::Review => 3,
                    Status::Done | Status::Cancelled => 4,
                };
                let width = ratatui::text::Span::raw(&record.work.step).width();
                let add = |group: &mut Group| {
                    group.rows.push(i);
                    group.longest = group.longest.max(width);
                };
                add(&mut groups[tab]);
                if record.outstanding() {
                    add(&mut groups[0]);
                }
            }
            // Stable sorting retains due order within a person.
            groups[2].rows.sort_by_cached_key(|&i| {
                self.items[i]
                    .work
                    .waiting_for
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
            });
            groups
        })
    }

    pub fn visible(&self) -> &[usize] {
        &self.groups()[self.filter].rows
    }
    pub fn current(&self) -> Option<&Record> {
        self.visible().get(self.selected).map(|&i| &self.items[i])
    }
    fn switch(&mut self, tab: usize) {
        self.filter = tab;
        self.selected = 0;
        self.detail = false;
        self.history = None;
        self.scroll = 0;
    }
}

impl App {
    pub(super) fn check_work(&mut self) -> bool {
        // Keep the displayed revision pinned, but refresh its status while reading.
        if self.page == Page::Linked && !self.in_work() {
            if let Some(visit) = self.trail.last_mut()
                && let Ok(latest) = self.db.latest(&visit.link.key)
                && latest != visit.link.current
            {
                visit.link.current = latest;
                self.chat.checks = Default::default();
                return true;
            }
            return false;
        }
        if self.picker.is_some()
            || self.pending.is_some()
            || self.work.form.is_some()
            || self.work.history.is_some()
            || !(self.in_work() || self.page == Page::Chat)
            || self.work.clock == self.db.work_clock().ok()
        {
            return false;
        }
        self.inbox_changed = true;
        let changed = if self.in_work() {
            let key = self.work.current().map(|r| r.key.clone());
            self.work.reload(&self.db, key.as_deref())
        } else {
            self.refresh_home()
        };
        if let Err((_, _, message)) = changed {
            self.notice = message;
        }
        true
    }

    pub(super) fn in_work(&self) -> bool {
        self.work.depth == Some(self.trail.len())
    }

    pub(super) fn open_work(&mut self, key: Option<String>) -> Result<(), Failure> {
        if self.pending.is_some() {
            self.notice = "Finish or stop the active question first.".into();
            return Ok(());
        }
        if self.work.depth.is_some() {
            return Ok(());
        }
        let key = key.or_else(|| {
            self.reader_note()
                .filter(|n| n.work_status.is_some())
                .and_then(|_| self.reader_revision().map(|p| p.0))
        });
        self.work.switch(0);
        self.work.reload(&self.db, key.as_deref())?;
        self.work.depth = Some(self.trail.len());
        self.work.detail = key.is_some();
        self.notice.clear();
        Ok(())
    }

    pub(super) fn related_work(&mut self) -> Result<(), Failure> {
        let Some((key, _)) = self.reader_revision() else {
            return Ok(());
        };
        self.open_work(None)?;
        if !self.in_work() || self.reader_note().is_some_and(|n| n.work_status.is_some()) {
            return Ok(());
        }
        self.work.relate(Some(key));
        if self.work.visible().is_empty() {
            if !self.work.groups()[4].rows.is_empty() {
                self.work.switch(4);
            } else {
                self.begin_work(Mode::Add)?;
            }
        }
        Ok(())
    }

    pub(super) fn leave_work(&mut self) -> Result<(), Failure> {
        self.work.depth = None;
        self.work.relate(None);
        self.work.history = None;
        self.work.form = None;
        if self.inbox_changed
            && self.trail.is_empty()
            && matches!(self.page, Page::Chat | Page::Note)
        {
            if self.page == Page::Chat {
                return self.refresh_home();
            }
            let name = self.key().map(str::to_owned);
            let position = (self.reading, self.scroll, self.find.pause());
            let revision = self.reader_revision();
            self.reload(name.as_deref())?;
            if revision == self.reader_revision() {
                (self.reading, self.scroll, self.find) = position;
            }
        }
        Ok(())
    }

    pub(super) fn select_work(&mut self, key: &str) -> Result<(), Failure> {
        self.work.reload(&self.db, Some(key))?;
        self.work.detail = true;
        self.work.scroll = 0;
        Ok(())
    }

    fn begin_work(&mut self, mode: Mode) -> Result<(), Failure> {
        let mut fields = [Input::default(), Input::default(), Input::default()];
        let item = if mode == Mode::Add {
            None
        } else {
            let Some(current) = self.work.current() else {
                return Ok(());
            };
            let fresh = self.db.work_record(&current.key)?;
            if fresh.revision != current.revision
                || fresh.status != current.status
                || fresh.document_revision != current.document_revision
            {
                self.work.reload(&self.db, Some(&fresh.key))?;
                self.notice = "This item changed. Check the update first.".into();
                return Ok(());
            }
            if (mode == Mode::Edit && (fresh.work.completion.is_some() || fresh.work.cancelled))
                || (mode == Mode::Complete && fresh.work.cancelled)
                || (mode == Mode::Cancel && !fresh.outstanding())
                || (mode == Mode::Reopen && matches!(fresh.status, Status::Mine | Status::Waiting))
            {
                return Ok(());
            }
            Some(fresh)
        };
        if mode == Mode::Edit {
            let work = &item.as_ref().unwrap().work;
            fields[0].insert(&work.step);
            fields[1].insert(work.waiting_for.as_deref().unwrap_or(""));
            fields[2].insert(work.by.as_deref().unwrap_or(""));
        } else if mode == Mode::Complete {
            fields[1].insert(&self.db.local_date(0)?);
        }
        let (document, version) = if let Some(row) = &item {
            (row.work.document.clone(), row.document_revision)
        } else if let Some(key) = &self.work.related {
            (Some(key.clone()), Some(self.db.evidence_status(key, 1)?.0))
        } else {
            (None, None)
        };
        self.work.form = Some(Form {
            mode,
            turn: None,
            item,
            focus: 0,
            fields,
            document,
            version,
            evidence: None,
            evidence_label: String::new(),
            changed: false,
        });
        Ok(())
    }

    pub(super) fn review_task(&mut self, index: usize) -> Result<(), Failure> {
        let turn = &self.chat.history.turns[index];
        if let Some(key) = &turn.tracked {
            return self.open_work(Some(key.clone()));
        }
        let draft = turn.task.clone().ok_or_else(crate::usage)?;
        let revision = draft
            .document
            .as_ref()
            .and_then(|key| turn.opened.iter().find(|s| &s.key == key))
            .map(|s| s.revision);
        self.open_work(None)?;
        if !self.in_work() {
            return Ok(());
        }
        self.begin_work(Mode::Add)?;
        let f = self.work.form.as_mut().unwrap();
        f.turn = Some(index);
        f.fields[0].insert(&draft.step);
        f.fields[1].insert(draft.waiting_for.as_deref().unwrap_or(""));
        f.fields[2].insert(draft.by.as_deref().unwrap_or(""));
        f.document = draft.document;
        f.version = revision;
        Ok(())
    }

    fn save_work(&mut self) -> Result<(), Failure> {
        let form = self.work.form.as_ref().unwrap();
        let mut value = form.value();
        let turn = form.turn;
        if let Some(i) = turn
            && !self.chat.history.temporary
        {
            value.suggested_in = self.chat.history.id.map(|id| (id, i + 1));
        }
        let mode = form.mode;
        let (key, base) = if let Some(row) = &form.item {
            (row.key.clone(), row.revision)
        } else {
            (self.db.next_work_key()?, 0)
        };
        let head = match mode {
            Mode::Complete => form.item.as_ref().and_then(|r| r.document_revision),
            Mode::Edit | Mode::Add => form.version,
            _ => None,
        };
        let result = self.db.record_work(&key, base, &value, head);
        let saved = match result {
            Ok(saved) => saved,
            Err((3, _, _)) => {
                self.notice = if let Some(s) = &form.evidence
                    && self.db.evidence_status(&s.key, s.revision)?.0 != s.revision
                {
                    "Receipt changed. Choose evidence again."
                } else if mode == Mode::Complete
                    && let Some((document, v)) = form.document.as_ref().zip(head)
                    && self.db.latest(document)? != v
                    && self.db.latest(&key)? == base
                {
                    return self.pick_work_field(3);
                } else if matches!(mode, Mode::Edit | Mode::Add)
                    && let Some((key, v)) = form.document.as_ref().zip(head)
                    && self.db.evidence_status(key, v)?.0 != v
                {
                    "Document changed. Choose it again."
                } else {
                    "Changed elsewhere. Back to reload."
                }
                .into();
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        self.work.form = None;
        self.work.scroll = 0;
        self.work.reload(&self.db, Some(&key))?;
        self.inbox_changed = true;
        if let Some(i) = turn {
            self.chat.history.turns[i].tracked = Some(key);
            self.leave_work()?;
        }
        self.notice = match (mode, saved.status) {
            (_, Status::Review) => "Evidence needs review. Still open.",
            (Mode::Complete, _) => "Recorded. Nothing was sent.",
            (Mode::Reopen, _) => "Reopened.",
            (Mode::Cancel, _) => "Cancelled. History kept.",
            (Mode::Add, _) => "Added to My work.",
            _ => "Changes saved.",
        }
        .into();
        Ok(())
    }

    fn pick_work_field(&mut self, field: usize) -> Result<(), Failure> {
        let f = self.work.form.as_mut().unwrap();
        f.focus = field;
        if f.mode == Mode::Complete && field == 3 {
            let head = self.db.latest(f.document.as_deref().unwrap())?;
            let versions: Vec<_> = (1..=head).rev().collect();
            let choices = versions
                .iter()
                .map(|v| {
                    format!(
                        "v{v}  ·  {}",
                        if *v == head {
                            "Latest"
                        } else {
                            "Earlier version"
                        }
                    )
                })
                .collect();
            self.picker = Some(Picker::notes(Kind::WorkVersion(versions), choices));
        } else {
            let excluded = if f.mode == Mode::Complete {
                f.document.as_deref()
            } else {
                None
            };
            let (sources, labels): (Vec<_>, Vec<_>) = self
                .db
                .note_previews(excluded)?
                .into_iter()
                .map(|(source, text)| {
                    let mut lines = text.lines().map(str::trim).filter(|s| !s.is_empty());
                    let title = lines.next().unwrap_or("").trim_start_matches('#').trim();
                    let key = &source.key;
                    let label = if let Some(subject) = title.strip_prefix("Subject: ") {
                        let from = lines
                            .next()
                            .and_then(|line| line.strip_prefix("From: "))
                            .unwrap_or("");
                        format!("{subject}   {from}   ·   {key}")
                    } else if title.is_empty() || title == key {
                        key.clone()
                    } else {
                        format!("{key}   ·   {title}")
                    };
                    (source, label)
                })
                .unzip();
            if sources.is_empty() {
                self.notice = "No notes yet. Use Send to BRN to import.".into();
            } else {
                self.picker = Some(Picker::notes(Kind::WorkNote(sources), labels));
            }
        }
        Ok(())
    }

    pub(super) fn choose_work_note(&mut self, source: Source, name: String) {
        let f = self.work.form.as_mut().unwrap();
        if f.mode == Mode::Complete {
            f.evidence_label = name;
            f.evidence = Some(source);
        } else {
            f.document = Some(source.key);
            f.version = Some(source.revision);
        }
        f.changed = true;
    }

    pub(super) fn choose_work_version(&mut self, v: i64, latest: i64) {
        let f = self.work.form.as_mut().unwrap();
        // Confirm only the revision shown in this picker. A subsequent
        // change must still be detected by the write transaction.
        f.item.as_mut().unwrap().document_revision = Some(latest);
        f.version = Some(v);
        f.changed = true;
    }

    pub(super) fn inspect_work(
        &mut self,
        proof: bool,
        entry: Option<usize>,
    ) -> Result<(), Failure> {
        let source = if let Some(f) = &self.work.form {
            if proof {
                f.evidence.clone()
            } else {
                f.document
                    .clone()
                    .zip(f.version)
                    .map(|(key, revision)| Source { key, revision })
            }
        } else if let Some(row) = match entry {
            Some(i) => self.work.history.as_ref().and_then(|rows| rows.get(i)),
            None => self.work.current(),
        } {
            let done = row.work.completion.as_ref();
            if proof {
                done.and_then(|c| c.evidence.clone())
            } else {
                row.work
                    .document
                    .clone()
                    .zip(done.and_then(|c| c.version).or(row.document_revision))
                    .map(|(key, revision)| Source { key, revision })
            }
        } else {
            None
        };
        if let Some(source) = source {
            self.follow(self.opened_link(&source.key, source.revision)?)?;
        }
        Ok(())
    }

    fn work_sources(&mut self) -> Result<(), Failure> {
        let rows = match &self.work.history {
            Some(history) => history.as_slice(),
            None => match self.work.current() {
                Some(row) => std::slice::from_ref(row),
                None => return Ok(()),
            },
        };
        let mut links = vec![];
        for r in rows {
            let done = r.work.completion.as_ref();
            let receipt = done.and_then(|c| c.evidence.clone());
            let document = r
                .work
                .document
                .clone()
                .zip(done.and_then(|c| c.version).or(r.document_revision))
                .map(|(key, revision)| Source { key, revision });
            if r.status == Status::Review {
                let changed = self.db.changed_inputs(&r.key, r.revision)?;
                links.extend(changed.iter().map(notes::Link::from));
            }
            for source in receipt.into_iter().chain(document) {
                links.push(self.opened_link(&source.key, source.revision)?);
            }
        }
        if links.is_empty() {
            self.notice = "No documents or receipts linked yet.".into();
        } else {
            self.picker = Some(Picker::links(links::versions(links)));
        }
        Ok(())
    }

    pub(super) fn work_action(&mut self, action: Action, col: u16) -> Result<(), Failure> {
        self.notice.clear();
        self.warning = None;
        match action {
            Action::Add => {
                self.open_work(None)?;
                self.begin_work(Mode::Add)?;
            }
            Action::Filter(tab) => self.work.switch(tab),
            Action::Start(index) => {
                let key = self.work.items[index].key.clone();
                self.open_work(Some(key))?;
            }
            Action::Select(index) => {
                self.work.selected = index;
                self.work.detail = true;
                self.work.scroll = 0;
            }
            Action::Focus(i, start, end) => {
                let f = self.work.form.as_mut().unwrap();
                f.focus = i;
                f.fields[i].place(start..end, col.saturating_sub(1));
            }
            Action::Date(days) => {
                let f = self.work.form.as_mut().unwrap();
                let i = if f.mode == Mode::Complete { 1 } else { 2 };
                f.fields[i] = Input::default();
                f.fields[i].insert(&self.db.local_date(days)?);
                f.focus = i;
                f.changed = true;
            }
            Action::Clear(i) => {
                let f = self.work.form.as_mut().unwrap();
                if i == 3 {
                    f.document = None;
                    f.version = None;
                } else if f.mode == Mode::Complete && i == 2 {
                    f.evidence = None;
                } else {
                    f.fields[i] = Input::default();
                }
                f.changed = true;
            }
            Action::Pick(i) => self.pick_work_field(i)?,
            Action::Inspect(proof) => self.inspect_work(proof, None)?,
        }
        Ok(())
    }

    pub(super) fn work_key(
        &mut self,
        key: KeyEvent,
        width: u16,
        warning: Option<Warning>,
    ) -> Result<(), Failure> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let code = key.code;
        if let Some(form) = self.work.form.as_mut() {
            if matches!(code, Esc | F(2)) {
                if form.changed && warning != Some(Warning::Discard) {
                    self.warning = Some(Warning::Discard);
                    self.notice = "Back again to discard your changes.".into();
                } else {
                    if form.turn.is_some() {
                        return self.leave_work();
                    }
                    let selected = form.item.as_ref().map(|r| r.key.clone());
                    self.work.form = None;
                    self.work.reload(&self.db, selected.as_deref())?;
                }
                return Ok(());
            }
            let i = form.focus;
            let count = form.count();
            match code {
                F(5) | Enter if form.can_confirm() && (code == F(5) || i == 0) => {
                    form.fields[0] = Input::default();
                    form.fields[0].insert("Confirmed by owner");
                    form.changed = true;
                    self.save_work()?;
                }
                Char('s') if ctrl => self.save_work()?,
                Char('l') if ctrl => self.inspect_work(true, None)?,
                Char('o') if ctrl => self.inspect_work(false, None)?,
                Tab | Down => form.focus = (i + 1) % count,
                BackTab | Up => form.focus = (i + count - 1) % count,
                Enter if form.input().is_none() => self.pick_work_field(i)?,
                Enter => self.save_work()?,
                _ => {
                    if let Some(input) = form.input() {
                        let w = usize::from(width.saturating_sub(6)).max(1);
                        form.changed |= input.key(key, w);
                    } else if matches!(code, Backspace | Delete)
                        && !(form.mode == Mode::Complete && i == 3)
                    {
                        self.work_action(Action::Clear(i), 0)?;
                    }
                }
            }
            return Ok(());
        }
        if (self.work.history.is_some() || matches!(code, PageUp | PageDown))
            && scroll_key(&mut self.work.scroll, code, self.page_size)
        {
            return Ok(());
        }
        match code {
            F(2) | Char('q') => return self.leave_work(),
            Char('p' | '?') if (ctrl || code == Char('?')) && self.work.history.is_none() => {
                self.picker = Some(Picker::work_actions(self));
            }
            Esc | Backspace if self.work.history.is_some() => {
                self.work.history = None;
                self.work.scroll = 0;
            }
            Esc | Backspace if self.work.detail => {
                self.work.detail = false;
                self.work.scroll = 0;
            }
            Esc | Backspace => return self.leave_work(),
            Char('l') => self.work_sources()?,
            _ if self.work.history.is_some() => (),
            Tab | Right => self.work.switch((self.work.filter + 1) % 5),
            BackTab | Left => self.work.switch((self.work.filter + 4) % 5),
            _ if scroll_key(&mut self.work.selected, code, self.page_size) => {
                let last = self.work.visible().len().saturating_sub(1);
                self.work.selected = self.work.selected.min(last);
                self.work.scroll = 0;
            }
            Enter if self.work.current().is_some() => self.work.detail = !self.work.detail,
            Char('n' | '+') => self.begin_work(Mode::Add)?,
            Char('e') => self.begin_work(Mode::Edit)?,
            Char('d') => self.begin_work(Mode::Complete)?,
            Char('r') => self.begin_work(Mode::Reopen)?,
            Char('x') => self.begin_work(Mode::Cancel)?,
            Char('v') => self.inspect_work(false, None)?,
            Char('p') => self.inspect_work(true, None)?,
            Char('h') => {
                if let Some(row) = self.work.current() {
                    self.work.history = Some(self.db.work_history(&row.key)?);
                    self.work.scroll = 0;
                }
            }
            Char('/') | F(4) => {
                let (keys, labels) = self
                    .work
                    .items
                    .iter()
                    .filter(|r| self.work.in_context(r))
                    .map(|r| {
                        (
                            r.key.clone(),
                            format!(
                                "{}  {}",
                                r.work.step,
                                r.work.waiting_for.as_deref().unwrap_or("")
                            ),
                        )
                    })
                    .unzip();
                self.picker = Some(Picker::notes(Kind::FindWork(keys), labels));
            }
            Char('R') => {
                let key = self.work.current().map(|r| r.key.clone());
                self.work.reload(&self.db, key.as_deref())?;
                self.notice = "Up to date.".into();
            }
            _ => (),
        }
        Ok(())
    }
}
