//! Pick a scope without submitting the question or changing library marks.
use super::{
    App, Failure, Kind, Picker,
    chat::Chat,
    notes::{ChatScope, Conversation, Project},
    storage,
};
use std::collections::BTreeSet;

pub(super) enum Choice {
    Use(ChatScope),
    Members,
    Create,
    Edit(Project),
    Forget(String),
}

impl App<'_> {
    pub(super) fn pick_scope(&mut self) -> Result<(), Failure> {
        let projects = self.db.projects().map_err(storage)?;
        let mut choices = vec![("All library notes".into(), Choice::Use(ChatScope::Library))];
        if !self.marked.is_empty() {
            choices.push((
                format!("Marked only · {}", self.marked.len()),
                Choice::Use(ChatScope::Notes(self.marked.keys().cloned().collect())),
            ));
        }
        let current = self.chat.history.scope.project_name();
        if let Some(keys) = self.chat.history.scope.keys() {
            choices.push((
                format!("View notes in this chat · {}", keys.len()),
                Choice::Members,
            ));
        }
        if let Some(p) = projects.iter().find(|p| Some(p.name.as_str()) == current) {
            choices.push((
                format!("Edit project · {}", p.name),
                Choice::Edit(p.clone()),
            ));
            choices.push((
                format!("Forget project · {}", p.name),
                Choice::Forget(p.name.clone()),
            ));
        }
        choices.push(("+ New project".into(), Choice::Create));
        for p in projects {
            choices.push((
                format!("{} · Project ({})", p.name, p.keys.len()),
                Choice::Use(ChatScope::Project(p)),
            ));
        }
        let (mut entries, items): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
        entries.extend(self.db.keys().map_err(storage)?);
        self.picker = Some(Picker::notes(Kind::Scope(items), entries));
        Ok(())
    }

    pub(super) fn choose_scope(&mut self, choice: Choice) -> Result<(), Failure> {
        match choice {
            Choice::Use(scope) => self.set_scope(scope),
            Choice::Members => {
                if let Some(keys) = self.chat.history.scope.keys() {
                    self.picker = Some(Picker::notes(Kind::Members, keys.to_vec()));
                }
            }
            Choice::Forget(name) => {
                self.picker = Some(Picker::notes(
                    Kind::ForgetProject(name),
                    vec!["Cancel".into(), "Forget · Keep notes and chats".into()],
                ));
            }
            Choice::Create | Choice::Edit(_) => {
                let (name, keys): (_, BTreeSet<_>) = match choice {
                    Choice::Edit(p) => (Some(p.name), p.keys.into_iter().collect()),
                    _ => (None, self.marked.keys().cloned().collect()),
                };
                let mut entries = self.db.keys().map_err(storage)?;
                if entries.is_empty() {
                    self.notice = "Capture or import a note before creating a project.".into();
                    return Ok(());
                }
                entries.sort_by_key(|k| !keys.contains(k));
                self.picker = Some(Picker::notes(Kind::Project { name, keys }, entries));
            }
        }
        Ok(())
    }

    pub(super) fn finish_project(&mut self) -> Result<(), Failure> {
        let Some(picker) = &self.picker else {
            return Ok(());
        };
        let Kind::Project { name, keys } = &picker.kind else {
            return Ok(());
        };
        if keys.is_empty() {
            return Ok(());
        }
        let keys = keys.iter().cloned().collect();
        if let Some(name) = name {
            let project = self.db.save_project(name, keys)?;
            self.picker = None;
            self.set_scope(ChatScope::Project(project));
        } else {
            self.picker = Some(Picker::notes(
                Kind::ProjectName(keys),
                vec!["Save and open".into()],
            ));
        }
        Ok(())
    }

    pub(super) fn set_scope(&mut self, scope: ChatScope) {
        if self.chat.history.scope != scope {
            let draft = std::mem::take(&mut self.chat.draft);
            self.chat = Chat::new(Conversation {
                scope,
                temporary: self.chat.history.temporary,
                ..Conversation::default()
            });
            self.chat.draft = draft;
            self.notice = "New scope · starting fresh".into();
        }
    }
}
