use super::{App, Failure, Page, PathBuf};
use crate::inbox::Batch;
use std::fmt::Write;

impl App<'_> {
    pub(super) fn queue_import(&mut self, text: &str) -> Result<(), Failure> {
        let path = if text.is_empty() {
            self.inbox.clone()
        } else {
            // Terminal drag-and-drop quotes spaces. Never pass the result to a shell.
            let unquoted = text
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
                .or_else(|| text.strip_prefix('"').and_then(|s| s.strip_suffix('"')))
                .unwrap_or(text)
                .replace("\\ ", " ");
            if let Some(rest) = unquoted.strip_prefix("~/") {
                PathBuf::from(std::env::var_os("HOME").ok_or_else(crate::usage)?).join(rest)
            } else {
                PathBuf::from(unquoted)
            }
        };
        let stopped = || (2, "input", "Inbox worker stopped. Reopen BRN.".into());
        self.imports
            .as_ref()
            .ok_or_else(stopped)?
            .requests
            .send(path)
            .map_err(|_| stopped())?;
        self.notice = "Processing files…".into();
        Ok(())
    }

    pub(super) fn check_inbox(&mut self) -> bool {
        let Some(result) = self
            .imports
            .as_ref()
            .and_then(|w| w.updates.try_recv().ok())
        else {
            return false;
        };
        if let Err((_, _, message)) = result.and_then(|batch| self.imported(batch)) {
            self.last_import = message;
            self.notice = "Inbox error   I  Details".into();
        }
        true
    }

    pub(super) fn imported(&mut self, batch: Batch) -> Result<(), Failure> {
        let mut report = String::new();
        let docs = &batch.processing.documents;
        let problems = batch.failed.len() + batch.processing.warnings.len();
        let _ = writeln!(
            report,
            "{} imported · {} unchanged · {} issues",
            batch.imported.len(),
            batch.unchanged,
            problems
        );
        for (key, (_, _, message)) in batch.failed {
            let _ = writeln!(report, "Failed   {key}   {message}");
        }
        for warning in batch.processing.warnings {
            let _ = writeln!(report, "Warning   {warning}");
        }
        for (key, rev) in &batch.imported {
            let _ = writeln!(report, "Saved   {key} · v{rev}");
        }
        for pdf in docs {
            let _ = writeln!(
                report,
                "PDF   {} · {} pages",
                pdf["key"].as_str().unwrap_or("?"),
                pdf["pages"]
            );
            if let Some(pages) = pdf["without_text"].as_array()
                && !pages.is_empty()
            {
                let _ = writeln!(
                    report,
                    "No text on pages {}. Inspect the images.",
                    pdf["without_text"]
                );
            }
        }
        self.last_import = report;
        let changed = !batch.imported.is_empty() || docs.iter().any(|d| d["changed"] == true);
        // Keep a draft, evidence selection or open history in place while files arrive.
        let idle = self.prompt.is_none()
            && self.picker.is_none()
            && self.pending.is_none()
            && self.page == Page::Note
            && !self.reading
            && self.query.is_none();
        self.inbox_changed |= changed;
        if idle && changed {
            let current = self.key().map(str::to_owned);
            self.reload(current.as_deref())?;
        }
        if self.prompt.is_none() && self.picker.is_none() && self.warning.is_none() {
            self.notice = if problems > 0 {
                format!("Inbox · {problems} issues   I  Details")
            } else if changed && !idle {
                "Inbox updated   R  Reload   I  Details".into()
            } else if changed {
                format!(
                    "Inbox · {} imported · {} PDFs   I  Details",
                    batch.imported.len(),
                    docs.len()
                )
            } else {
                "Inbox up to date   I  Details".into()
            }
        }
        Ok(())
    }
}
