//! Top-level destinations share the same chat and draft. A jump never
//! expands the chat's scope or commits a change.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Destination {
    Ask,
    CatchUp,
    Work,
    Library,
}

pub(super) const TABS: [(char, &str, Destination); 4] = [
    ('1', "Ask", Destination::Ask),
    ('2', "Catch up", Destination::CatchUp),
    ('3', "My work", Destination::Work),
    ('4', "Library", Destination::Library),
];

impl App {
    pub(super) fn destination(&self) -> Destination {
        if self.in_work() {
            Destination::Work
        } else if self.page != Page::Chat {
            Destination::Library
        } else if self.chat.catchup.is_some() {
            Destination::CatchUp
        } else {
            Destination::Ask
        }
    }

    pub(super) fn navigate(&mut self, to: Destination) -> Result<(), Failure> {
        use Destination::*;
        self.notice.clear();
        if to == CatchUp && (self.chat.history.scope.keys().is_some() || self.pending.is_some()) {
            self.notice = if self.pending.is_some() {
                "Finish or stop the active question first."
            } else {
                "Catch up is available in All library notes."
            }
            .into();
            return Ok(());
        }
        if self.prompt == Some(Prompt::Ask) {
            self.pause_question();
        }
        if self.destination() == to && !(to == Library && self.page == Page::Linked) {
            return Ok(());
        }
        if self.in_work() {
            self.leave_work()?;
        }
        match to {
            Work => self.open_work(None)?,
            Library => {
                if self.page == Page::Chat || self.page == Page::Linked {
                    self.enter_library()?;
                }
            }
            Ask | CatchUp => {
                self.open_chat();
                if self.page == Page::Chat && (to == CatchUp) != self.chat.catchup.is_some() {
                    self.catch_key(F(3))?;
                }
            }
        }
        Ok(())
    }
}
