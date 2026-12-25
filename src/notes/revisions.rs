//! One writer transaction verifies the version the owner saw, then records
//! the text, its dependencies and any associated evidence together.
use super::{Edit, Error, Import, Kind, Notes, Pdf, params};
use rusqlite::{Transaction, TransactionBehavior};

impl Notes {
    #[cfg(target_os = "macos")]
    pub fn save_article(
        &mut self,
        key: &str,
        base: i64,
        body: String,
        inputs: &[(&str, i64)],
        pages: Vec<(String, u32)>,
        provenance: &serde_json::Value,
    ) -> Result<i64, Error> {
        self.commit(
            key,
            base,
            Edit::Save { body, file: None },
            inputs,
            Kind::Article(pages, provenance.to_string()),
        )
    }

    pub fn save_pdf(
        &mut self,
        key: &str,
        base: i64,
        body: String,
        file: Option<Import>,
        inputs: &[(&str, i64)],
        pdf: Pdf,
    ) -> Result<i64, Error> {
        self.commit(key, base, Edit::Save { body, file }, inputs, Kind::Pdf(pdf))
    }

    pub fn edit(
        &mut self,
        key: &str,
        base: i64,
        edit: Edit,
        inputs: &[(&str, i64)],
    ) -> Result<i64, Error> {
        self.commit(key, base, edit, inputs, Kind::Note)
    }

    pub(super) fn commit(
        &mut self,
        key: &str,
        base: i64,
        edit: Edit,
        inputs: &[(&str, i64)],
        kind: Kind<'_>,
    ) -> Result<i64, Error> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let next = Self::write_revision(&tx, key, base, edit, inputs, kind)?;
        tx.commit()?;
        Ok(next)
    }

    pub(super) fn write_revision(
        tx: &Transaction,
        key: &str,
        base: i64,
        edit: Edit,
        inputs: &[(&str, i64)],
        kind: Kind<'_>,
    ) -> Result<i64, Error> {
        kind.verify(tx, key, base, inputs)?;
        let next = base
            .checked_add(1)
            .ok_or(rusqlite::Error::IntegralValueOutOfRange(0, base))?;
        match edit {
            Edit::Save { body, file } => {
                tx.execute(
                    "INSERT INTO revisions (key, revision, body) VALUES (?1, ?2, ?3)",
                    params![key, next, body],
                )?;
                for &(input, observed) in inputs {
                    // Naming the target only adds a guard.
                    if input != key {
                        if base > 0 {
                            super::evidence::independent(tx, key, input, observed)?;
                        }
                        tx.prepare_cached(
                            "INSERT INTO revision_inputs (key, revision, input_key, input_revision)
                             VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
                        )?
                        .execute(params![key, next, input, observed])?;
                    }
                }
                kind.record(tx, key, base, next)?;
                if let Some(file) = file {
                    file.record(tx, key, next, matches!(kind, Kind::Note))?;
                }
            }
            Edit::Restore(from) => {
                let copied = tx.execute(
                    "INSERT INTO revisions (key, revision, body)
                    SELECT key, ?3, body FROM revisions WHERE key=?1 AND revision=?2",
                    params![key, from, next],
                )?;
                if copied == 0 {
                    return Err(Error::Missing);
                }
                copy_metadata(tx, key, from, next, true)?;
            }
        }
        if let Kind::Passage {
            change,
            conversation,
            ..
        } = kind
        {
            tx.execute(
                "INSERT INTO document_edits (key,revision,conversation,details) VALUES (?1,?2,?3,?4)",
                params![key,next,conversation,serde_json::to_string(change).unwrap()],
            )?;
        }
        Ok(next)
    }
}

impl Kind<'_> {
    fn verify(
        &self,
        tx: &Transaction,
        key: &str,
        base: i64,
        inputs: &[(&str, i64)],
    ) -> Result<(), Error> {
        let guards = match self {
            Kind::Passage { guards, .. } => *guards,
            _ => &[],
        };
        // New tasks follow the document going forward. Check the version
        // shown in the form without making an open task stale on every edit.
        let link = match self {
            Kind::Work(work, Some(head)) if work.completion.is_none() => {
                work.document.as_deref().map(|name| (name, *head))
            }
            _ => None,
        };
        // A work record and its readable note share a revision. An ordinary
        // note write must never silently discard the delivery history.
        if base > 0
            && tx
                .prepare_cached("SELECT 1 FROM work_records WHERE key=?1 AND revision=?2")?
                .exists(params![key, base])?
                != matches!(self, Kind::Work(..))
        {
            return Err(Error::ManagedWork);
        }
        // Recheck the new evidence through its ancestry. The target's own
        // old sources may be stale precisely because we are updating it.
        let check_sources = match self {
            Kind::Passage { change, .. } => !change.undo,
            #[cfg(target_os = "macos")]
            Kind::Article(..) => true,
            _ => false,
        };
        let mut latest =
            tx.prepare_cached("SELECT coalesce(max(revision), 0) FROM revisions WHERE key = ?1")?;
        for (note, expected) in std::iter::once((key, base))
            .chain(link)
            .chain(inputs.iter().copied())
            .chain(guards.iter().map(|s| (s.key.as_str(), s.revision)))
        {
            let current: i64 = latest.query_row([note], |row| row.get(0))?;
            // A receipt may intentionally cover an older document. Guard the
            // version the owner saw, but pin the version actually delivered.
            let observed = match self {
                Kind::Work(work, Some(head)) if work.document.as_deref() == Some(note) => *head,
                _ => expected,
            };
            if observed != current {
                return Err(Error::Stale(note.to_owned()));
            }
            if check_sources
                && note != key
                && tx
                    .prepare_cached("SELECT 1 FROM inputs WHERE key=?1 AND revision=?2 AND stale")?
                    .exists(params![note, expected])?
            {
                return Err(Error::Stale(note.to_owned()));
            }
        }
        Ok(())
    }

    fn record(&self, tx: &Transaction, key: &str, base: i64, next: i64) -> Result<(), Error> {
        match self {
            Kind::Note => (),
            Kind::Pin => Notes::add_pin(tx, key)?,
            Kind::Work(work, _) => {
                if base == 0
                    && let Some((id, turn)) = work.suggested_in
                {
                    let mut saved = tx.prepare_cached(
                        "SELECT 1 FROM work_records WHERE revision=1
                                 AND json_extract(data,'$.suggested_in[0]')=?1
                                 AND json_extract(data,'$.suggested_in[1]')=?2",
                    )?;
                    if saved.exists(params![id, turn as i64])? {
                        return Err(Error::Stale("task suggestion".into()));
                    }
                }
                tx.execute(
                            "INSERT INTO work_records (key,revision,data,recorded_at)
                             SELECT key,revision,?3,recorded_at FROM revision_log WHERE key=?1 AND revision=?2",
                            params![key, next, serde_json::to_string(work).unwrap()],
                        )?;
            }
            Kind::Passage { comparison, .. } => {
                // Preserve the inspected pages but keep the earlier writer's
                // instructions with the revision they actually wrote.
                copy_metadata(tx, key, base, next, false)?;
                if let Some(through) = Notes::article_through(tx, key, base)? {
                    let mut details = serde_json::json!({"origin":"passage","previous_revision":base,
                                "build_revision":env!("BRN_BUILD_REVISION"),
                                "app_version":env!("CARGO_PKG_VERSION"),"evidence_through":through});
                    if let Some(quote) = comparison {
                        details["comparison"] = serde_json::json!(quote);
                    }
                    tx.execute(
                        "INSERT INTO article_provenance VALUES (?1,?2,?3)",
                        params![key, next, details.to_string()],
                    )?;
                }
            }
            #[cfg(target_os = "macos")]
            Kind::Article(pages, details) => {
                tx.execute("INSERT INTO articles VALUES (?1, ?2)", params![key, next])?;
                tx.execute(
                    "INSERT INTO article_provenance VALUES (?1,?2,?3)",
                    params![key, next, details],
                )?;
                for (source, page) in pages {
                    tx.prepare_cached("INSERT INTO inspected_pages VALUES (?1,?2,?3,?4)")?
                        .execute(params![key, next, source, page])?;
                }
            }
            Kind::Pdf(pdf) => {
                tx.execute(
                    "INSERT INTO pdf_documents VALUES (?1,?2,?3,?4,?5)",
                    params![
                        key,
                        next,
                        pdf.attachment.map(|n| n as i64),
                        pdf.pages as i64,
                        pdf.automatic
                    ],
                )?;
            }
        }

        Ok(())
    }
}

impl Import {
    fn record(&self, tx: &Transaction, key: &str, next: i64, email: bool) -> Result<(), Error> {
        tx.execute(
            "INSERT INTO imports (key, revision, path) VALUES (?1, ?2, ?3)",
            params![key, next, self.path],
        )?;
        tx.execute(
            "INSERT INTO last_import VALUES (?1,?2)
                         ON CONFLICT(key) DO UPDATE SET revision=excluded.revision",
            params![key, next],
        )?;
        if let (Some(hash), Some(data)) = (self.hash(), &self.original) {
            tx.execute(
                "INSERT INTO originals VALUES (?1, ?2) ON CONFLICT(hash) DO NOTHING",
                params![hash, data],
            )?;
            tx.execute(
                "INSERT INTO mail_sources VALUES (?1, ?2, ?3)",
                params![key, next, hash],
            )?;
            if email {
                brn2::mail::index(tx, hash, data)?;
            }
        }

        Ok(())
    }
}

// Restore in foreign-key order. An edit carries forward article and
// page links only. A manual restore opts out of automatic PDF replacement.
fn copy_metadata(
    tx: &Transaction,
    key: &str,
    from: i64,
    next: i64,
    restore: bool,
) -> Result<(), Error> {
    let copy = |table: &str, fields: &str| {
        tx.execute(
            &format!("INSERT INTO {table} SELECT key, ?3{fields} FROM {table} WHERE key=?1 AND revision=?2"),
            params![key,from,next],
        )
    };
    copy("articles", "")?;
    if restore {
        copy("article_provenance", ", details")?;
        copy("imports", ", path")?;
        copy("mail_sources", ", hash")?;
        copy("revision_inputs", ", input_key, input_revision")?;
        copy("pdf_documents", ", attachment, pages, 0")?;
    }
    copy("inspected_pages", ", input_key, page")?;
    Ok(())
}
