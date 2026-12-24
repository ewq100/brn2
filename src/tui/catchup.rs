//! Catch up shares the chat composer. The list stays frozen while its
//! evidence is on screen, even across a trip to a PDF, My work or a link.
use super::*;
use notes::catchup::{Period, Report};

#[derive(Clone, Copy)]
pub(super) enum Action {
    Show(Period),
    Inspect(usize),
    Jump(usize),
    Find,
    Saves,
    Open(bool),
    Quote,
    Work,
    Mark,
    Undo,
}

pub(super) struct CatchUp {
    pub period: Period,
    pub report: Report,
    pub clock: Option<(i64, u64, String)>,
    pub index: usize,
    pub detail: Option<Detail>,
    pub scroll: usize,
}

pub(super) struct Detail {
    pub lines: ratatui::text::Text<'static>,
    pub quote: Option<String>,
}

// Quote the displayed diff, never a later save or unchanged context. Leave
// large comparisons for the reader to select a passage rather than clipping.
fn quote(item: &notes::catchup::Item, lines: &ratatui::text::Text) -> Option<String> {
    let before = item.previous?;
    let mut text = format!(
        "\n> BRN comparison of {:?} (v{before} → v{})",
        item.key, item.revision
    );
    let start = text.len();
    for line in &lines.lines {
        let Some(span) = line.spans.first() else {
            continue;
        };
        if span.content.starts_with("− ") || span.content.starts_with("+ ") {
            if text.len() + span.content.len() + 3 > 8192 {
                return None;
            }
            text.push_str("\n> ");
            text.push_str(&span.content);
        }
    }
    (text.len() > start).then_some(text)
}

impl CatchUp {
    pub fn additions(&self) -> Option<usize> {
        let rows = &self.report.items;
        if self.period != Period::New || rows.is_empty() {
            return None;
        }
        let split = rows.partition_point(|r| !r.new_note());
        (split > 0 && split < rows.len()).then_some(split)
    }

    pub fn focus(&self) -> Option<&notes::catchup::Item> {
        self.detail
            .as_ref()
            .and_then(|_| self.report.items.get(self.index))
    }

    pub fn can_mark(&self) -> bool {
        self.period == Period::New
            && self.detail.is_none()
            && (!self.report.items.is_empty() || self.report.last_check.is_none())
    }

    fn move_by(&mut self, down: bool, rows: usize) {
        let max = self.report.items.len().saturating_sub(1);
        let (position, limit) = if self.detail.is_some() {
            (&mut self.scroll, usize::MAX)
        } else {
            (&mut self.index, max)
        };
        *position = if down {
            position.saturating_add(rows).min(limit)
        } else {
            position.saturating_sub(rows)
        };
    }

    pub fn wheel(&mut self, down: bool) {
        self.move_by(down, if self.detail.is_some() { 3 } else { 1 });
    }
}

impl App<'_> {
    fn show_changes(&mut self, period: Period) -> Result<(), Failure> {
        if self.chat.history.scope.keys().is_some() {
            self.notice = "Catch up is available in All library notes.".into();
            return Ok(());
        }
        if self.pending.is_some() {
            self.notice = "Finish or stop the active question first.".into();
            return Ok(());
        }
        let previous = self.work.clock.clone();
        self.work.reload(&self.db, None)?;
        self.inbox_changed |= previous != self.work.clock;
        let report = self.db.catch_up(period).map_err(storage)?;
        self.chat.catchup = Some(CatchUp {
            period,
            report,
            clock: self.work.clock.clone(),
            index: 0,
            detail: None,
            scroll: 0,
        });
        self.notice.clear();
        Ok(())
    }

    pub(super) fn catch_action(&mut self, action: Action) -> Result<(), Failure> {
        self.notice.clear();
        if let Action::Show(period) = action {
            return self.show_changes(period);
        }
        let Some(c) = self.chat.catchup.as_mut() else {
            return Ok(());
        };
        let items = &c.report.items;
        match action {
            Action::Jump(index) if index < items.len() => c.index = index,
            Action::Find if !items.is_empty() => {
                let labels = items
                    .iter()
                    .map(|r| {
                        let mut label = r.key.clone();
                        if r.title != r.key && !r.title.is_empty() {
                            label.push_str(&format!("   {}", r.title));
                        }
                        if let Some(preview) = r.preview.as_ref().filter(|s| **s != r.title) {
                            label.push_str(&format!("   {preview}"));
                        }
                        label
                    })
                    .collect();
                self.picker = Some(Picker::notes(Kind::Changes, labels));
            }
            Action::Mark if c.can_mark() => {
                let Some(token) = &c.report.mark else {
                    return Ok(());
                };
                self.db.mark_reviewed(token)?;
                self.show_changes(Period::New)?;
                if self.work.unseen {
                    self.notice = "Reviewed. More changes arrived.".into();
                }
            }
            Action::Undo if c.period == Period::New && c.detail.is_none() => {
                if let Some(last) = &c.report.last_check {
                    self.db.undo_review(last.id)?;
                    self.show_changes(Period::New)?;
                    self.notice = "Review undone. Your work is unchanged.".into();
                }
            }
            Action::Inspect(index) if index < items.len() => {
                let lines = view::change_detail(&mut self.db, &items[index])?;
                c.detail = Some(Detail {
                    quote: quote(&items[index], &lines),
                    lines,
                });
                c.index = index;
                c.scroll = 0;
            }
            Action::Quote => {
                if let Some(text) = c.detail.as_ref().and_then(|d| d.quote.as_ref()) {
                    self.notice = if self.chat.draft.toggle_quote(text) {
                        "Quote added to draft. Nothing sent."
                    } else {
                        "Quote removed."
                    }
                    .into();
                } else {
                    self.notice = "Select the lines you want to copy.".into();
                }
            }
            Action::Open(before) => {
                let Some(row) = items.get(c.index) else {
                    return Ok(());
                };
                let revision = if before {
                    let Some(v) = row.previous else { return Ok(()) };
                    v
                } else {
                    row.revision
                };
                let key = row.key.clone();
                self.follow(self.opened_link(&key, revision)?)?;
            }
            Action::Saves => {
                if let Some(item) = items.get(c.index).filter(|r| r.saves > 1) {
                    let day = (c.period != Period::New).then_some(c.report.day.as_str());
                    let (versions, choices) = self
                        .db
                        .saves(item, day)
                        .map_err(storage)?
                        .into_iter()
                        .map(|(v, at)| (v, format!("v{v}   {at}")))
                        .unzip();
                    self.picker = Some(Picker::notes(
                        Kind::Saves(item.key.clone(), versions),
                        choices,
                    ));
                }
            }
            Action::Work => {
                if let Some(item) = items.get(c.index).filter(|r| r.work_status.is_some()) {
                    let key = item.key.clone();
                    self.open_work(Some(key))?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    // Ordinary typing, paste and editing always belong to the question.
    // Page keys and the mouse can still browse with an unsent draft.
    pub(super) fn catch_key(&mut self, code: KeyCode) -> Result<bool, Failure> {
        if code == F(3) {
            if self.chat.catchup.take().is_none() {
                self.show_changes(Period::New)?;
            }
            return Ok(true);
        }
        let Some(c) = self.chat.catchup.as_mut() else {
            return Ok(false);
        };
        let blank = self.chat.draft.text.is_empty();
        let detail = c.detail.is_some();
        let action = match code {
            Esc if detail => {
                c.detail = None;
                return Ok(true);
            }
            Esc => {
                self.chat.catchup = None;
                return Ok(true);
            }
            Enter if blank && c.report.items.is_empty() => {
                self.chat.catchup = None;
                return Ok(true);
            }
            F(4) => Action::Mark,
            F(5) => Action::Show(c.period),
            F(6) => Action::Undo,
            F(7) if detail => Action::Open(true),
            F(8) if detail => Action::Open(false),
            F(7) => Action::Find,
            F(8) => Action::Jump(c.additions().filter(|&i| c.index < i).unwrap_or(0)),
            F(9) if detail => Action::Saves,
            F(10) if detail => Action::Quote,
            Enter if blank && detail => Action::Open(false),
            Enter if blank => Action::Inspect(c.index),
            Left | Right if blank && detail => {
                let i = if code == Left {
                    c.index.saturating_sub(1)
                } else {
                    c.index + 1
                };
                Action::Inspect(i)
            }
            Left | Right if blank => Action::Show(match (c.period, code) {
                (Period::New, Right) | (Period::Yesterday, Left) => Period::Today,
                (Period::Today, Right) | (Period::New, Left) => Period::Yesterday,
                _ => Period::New,
            }),
            Up | Down if blank => {
                c.move_by(code == Down, 1);
                return Ok(true);
            }
            Home | End if blank => {
                c.move_by(code == End, usize::MAX);
                return Ok(true);
            }
            PageUp | PageDown => {
                c.move_by(code == PageDown, usize::from(self.page_size).max(1));
                return Ok(true);
            }
            _ => return Ok(false),
        };
        self.catch_action(action)?;
        Ok(true)
    }
}
