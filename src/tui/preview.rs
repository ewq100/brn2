//! Only the local page log determines what v opens from an answer or article.
use super::{App, Failure, Notes, Page, Path, input_error, storage};
use std::io::Write;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::JoinHandle;

type Viewed = (String, i64, u32);
type Render = JoinHandle<Result<(String, Vec<u8>), Failure>>;

#[derive(Default)]
pub(super) struct Preview {
    files: Vec<tempfile::TempPath>,
    pub answer: Vec<Viewed>,
    pub index: usize,
    cancel: Arc<AtomicBool>,
    pending: Option<Render>,
}

pub(super) fn open(path: &Path) -> std::io::Result<()> {
    let result = std::process::Command::new("/usr/bin/open")
        .args(["-a", "Preview"])
        .arg(path)
        .output()?;
    if !result.status.success() {
        return Err(std::io::Error::other("Could not open Preview."));
    }
    Ok(())
}

impl Preview {
    pub fn record(&mut self, pages: &[serde_json::Value]) {
        self.answer = pages
            .iter()
            .filter_map(|p| {
                Some((
                    p["key"].as_str()?.to_owned(),
                    p["revision"].as_i64()?,
                    u32::try_from(p["page"].as_u64()?).ok()?,
                ))
            })
            .collect();
        self.index = 0;
    }

    fn show(
        &mut self,
        bytes: &[u8],
        suffix: &str,
        open: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Result<(), Failure> {
        let mut file = tempfile::Builder::new()
            .prefix("BRN-")
            .suffix(suffix)
            .tempfile()
            .map_err(input_error)?;
        file.write_all(bytes).map_err(input_error)?;
        let path = file.into_temp_path();
        open(&path).map_err(input_error)?;
        self.files.push(path);
        Ok(())
    }

    pub fn ready(&self) -> bool {
        self.pending.as_ref().is_some_and(JoinHandle::is_finished)
    }

    pub fn finish(
        &mut self,
        open: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Option<Result<String, Failure>> {
        let job = self.pending.take_if(|job| job.is_finished())?;
        Some(
            job.join()
                .unwrap_or_else(|_| Err((2, "pdf", "Page rendering stopped.".into())))
                .and_then(|(label, png)| {
                    self.show(&png, ".png", open)?;
                    Ok(format!("Opened {label}"))
                }),
        )
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        if let Some(job) = self.pending.take() {
            let _ = job.join();
        }
    }
}

impl App<'_> {
    pub(super) fn has_viewed_pages(&self) -> bool {
        match self.page {
            Page::Sources => self
                .note
                .as_ref()
                .is_some_and(|n| n.inputs.iter().any(|i| !i.pages.is_empty())),
            Page::Answer => !self.preview.answer.is_empty(),
            _ => false,
        }
    }

    pub(super) fn next_page(&mut self) -> Option<Viewed> {
        if self.page == Page::Chat {
            let pages = &self.chat.context_turns().last()?.pages;
            let p = pages.get(self.chat.page).or_else(|| pages.first())?;
            let viewed = (
                p["key"].as_str()?.to_owned(),
                p["revision"].as_i64()?,
                u32::try_from(p["page"].as_u64()?).ok()?,
            );
            self.chat.page = (self.chat.page + 1) % pages.len();
            return Some(viewed);
        }
        let items;
        let pages = match self.page {
            Page::Sources => {
                items = self
                    .note
                    .as_ref()?
                    .inputs
                    .iter()
                    .flat_map(|i| i.pages.iter().map(|&page| (i.key.clone(), i.used, page)))
                    .collect::<Vec<_>>();
                &items
            }
            Page::Answer => &self.preview.answer,
            _ => return None,
        };
        let page = pages.get(self.preview.index).or_else(|| pages.first())?;
        self.preview.index = (self.preview.index + 1) % pages.len();
        Some(page.clone())
    }

    pub(super) fn rendering_page(&mut self) -> bool {
        if self.preview.pending.is_some() {
            self.notice = "Rendering a page…".into();
            return true;
        }
        false
    }

    pub(super) fn render_page(
        &mut self,
        key: String,
        revision: i64,
        page: usize,
    ) -> Result<(), Failure> {
        let dir = self.dir.to_owned();
        let cancel = self.preview.cancel.clone();
        let label = format!("{key} · v{revision} · page {page}");
        self.notice = format!("Rendering {label}…");
        let hint = if self.page == Page::Chat {
            "Ctrl+G  Next inspected page"
        } else if matches!(self.page, Page::Answer | Page::Sources) {
            "v  Next inspected page"
        } else {
            "p  Choose page"
        };
        self.preview.pending = Some(
            std::thread::Builder::new()
                .name("brn-preview".into())
                .spawn(move || {
                    let mut db = Notes::open(&dir).map_err(storage)?;
                    let note = db.read(&key, Some(revision)).map_err(storage)?;
                    let png = crate::pdf::render(&mut db, &note, page, &cancel)?;
                    Ok((format!("{label} · {hint}"), png))
                })
                .map_err(input_error)?,
        );
        Ok(())
    }

    pub(super) fn preview_pdf(
        &mut self,
        open: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> Result<(), Failure> {
        if matches!(self.page, Page::Answer | Page::Sources | Page::Chat) {
            if self.rendering_page() {
                return Ok(());
            }
            let Some((key, revision, page)) = self.next_page() else {
                self.notice = "No inspected pages here.".into();
                return Ok(());
            };
            return self.render_page(key, revision, page as usize);
        }
        let note = match self.page {
            Page::History => self.history.as_ref(),
            Page::Linked => self.trail.last().map(|visit| &visit.note),
            _ => self.note.as_ref(),
        };
        let Some(note) = note.filter(|note| note.pdf.is_some()) else {
            self.notice = "Choose a PDF note to open in Preview.".into();
            return Ok(());
        };
        let bytes = crate::pdf::document(&mut self.db, note)?;
        self.preview.show(&bytes, ".pdf", open)?;
        self.notice = format!("Opened PDF v{} in Preview · temporary copy", note.revision);
        Ok(())
    }
}
