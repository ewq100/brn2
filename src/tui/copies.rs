//! Use the same verified snapshot as the CLI. Keep the current library
//! and the owner's unsaved question open while inspecting a recovered copy.
use super::*;

pub(super) enum Task {
    Backup,
    From,
    Recover(PathBuf),
}

pub(super) enum Step {
    Choose,
    Copying(JoinHandle<Result<PathBuf, String>>),
    Verified(PathBuf),
}

pub(super) struct Transfer {
    pub task: Task,
    pub step: Step,
    pub suggested: String,
    settings: Input,
    open: bool,
}

impl Transfer {
    pub fn editable(&self) -> bool {
        matches!(self.step, Step::Choose)
    }
}

impl App<'_> {
    pub(super) fn start_transfer(&mut self, recover: bool) -> Result<(), Failure> {
        let folder = if recover { "Recovered" } else { "Backups" };
        self.transfer = Some(Transfer {
            task: if recover { Task::From } else { Task::Backup },
            step: Step::Choose,
            suggested: format!("~/BRN {folder}/{}", self.db.local_timestamp()?),
            settings: std::mem::take(&mut self.input),
            open: false,
        });
        Ok(())
    }

    pub(super) fn copying(&self) -> bool {
        matches!(
            self.transfer.as_ref().map(|t| &t.step),
            Some(Step::Copying(_))
        )
    }

    pub(super) fn transfer_key(&mut self, key: KeyEvent, width: u16) -> Result<(), Failure> {
        let Some(t) = &mut self.transfer else {
            return Ok(());
        };
        match (&t.step, key.code) {
            (Step::Copying(_), _) => {}
            (Step::Verified(_), Enter) if matches!(t.task, Task::Recover(_)) => t.open = true,
            (Step::Verified(path), Char('y')) => {
                self.notice = clipboard::copy(&path.to_string_lossy());
            }
            (_, Esc) | (Step::Verified(_), Enter) => {
                self.input = std::mem::take(&mut t.settings);
                self.transfer = None;
            }
            (Step::Choose, Enter) if matches!(t.task, Task::From) => {
                let mut source = imports::folder_or_file(&self.input.text)?;
                if source.ends_with("brn2.sqlite3") && source.is_file() {
                    source = source.parent().unwrap_or(Path::new(".")).to_owned();
                }
                if self.input.text.trim().is_empty() || !source.join("brn2.sqlite3").is_file() {
                    self.notice = "Choose a folder with brn2.sqlite3.".into();
                } else {
                    t.task = Task::Recover(source);
                    self.input = Input::default();
                }
            }
            (Step::Choose, Enter) => {
                let dest = imports::folder_or_file(if self.input.text.trim().is_empty() {
                    &t.suggested
                } else {
                    &self.input.text
                })?;
                let dest = std::path::absolute(dest).map_err(input_error)?;
                let (source, recover) = match &t.task {
                    Task::Recover(path) => (path.clone(), true),
                    _ => (self.dir.to_owned(), false),
                };
                t.step = Step::Copying(std::thread::spawn(move || {
                    crate::backup::copy(&source, &dest, recover)
                        .map(|()| dest)
                        .map_err(|e| e.to_string())
                }));
            }
            (Step::Choose, _) => {
                self.input.key(key, (width - 4).into());
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn finish_copy(&mut self) -> bool {
        let Some(t) = &mut self.transfer else {
            return false;
        };
        if !matches!(&t.step, Step::Copying(job) if job.is_finished()) {
            return false;
        }
        let Step::Copying(job) = std::mem::replace(&mut t.step, Step::Choose) else {
            unreachable!()
        };
        match job.join() {
            Ok(Ok(folder)) => t.step = Step::Verified(folder),
            Ok(Err(message)) => self.notice = message,
            Err(_) => self.notice = "Copy interrupted. Please try again.".into(),
        }
        true
    }

    pub(super) fn open_recovered(&mut self) -> Option<PathBuf> {
        let t = self.transfer.as_mut()?;
        if std::mem::take(&mut t.open)
            && let Step::Verified(folder) = &t.step
        {
            return Some(folder.clone());
        }
        None
    }
}
