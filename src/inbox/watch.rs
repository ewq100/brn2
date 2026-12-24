//! Poll only the selected directory while the terminal is open. The worker
//! owns its SQLite connection, so a PDF cannot block typing or an agent turn.
use super::{Batch, capture, capture_key, files};
use crate::{Failure, Notes, input_error, storage};
use std::collections::BTreeMap;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

#[derive(Default)]
struct Changes(BTreeMap<PathBuf, (FileState, bool)>);

#[derive(PartialEq)]
struct FileState {
    modified: SystemTime,
    size: u64,
    // Copies can preserve both the size and modification date. A replacement
    // changes the inode and an in-place edit changes the metadata timestamp.
    #[cfg(unix)]
    identity: (u64, i64, i64),
}

impl Changes {
    // A file must be stable on two consecutive passes. A change or a
    // delete-and-recreate starts a new observation, including after a failure.
    fn ready(&mut self, dir: &Path) -> Result<Vec<(String, PathBuf)>, Failure> {
        let mut next = BTreeMap::new();
        let mut ready = vec![];
        for (key, path) in files(dir)? {
            let metadata = match path.symlink_metadata() {
                Ok(m) if m.is_file() => m,
                Ok(_) => continue,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(input_error(e)),
            };
            let state = FileState {
                modified: metadata.modified().map_err(input_error)?,
                size: metadata.len(),
                #[cfg(unix)]
                identity: (metadata.ino(), metadata.ctime(), metadata.ctime_nsec()),
            };
            let last = self.0.get(&path);
            let stable = last.is_some_and(|(previous, _)| previous == &state);
            next.insert(path.clone(), (state, stable));
            if stable && matches!(last, Some((_, false))) {
                ready.push((key, path));
            }
        }
        self.0 = next;
        Ok(ready)
    }
}

fn selected(path: PathBuf) -> Result<Vec<(String, PathBuf)>, Failure> {
    if path.is_dir() {
        return files(&path);
    }
    let invalid = || {
        (
            2,
            "input",
            "Choose a PDF, EML, Markdown or text file, or an inbox folder.".into(),
        )
    };
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(invalid)?;
    let key = capture_key(name)
        .or_else(|| {
            let (stem, ext) = name.rsplit_once('.')?;
            (matches!(ext.to_ascii_lowercase().as_str(), "txt" | "md") && !stem.trim().is_empty())
                .then(|| stem.to_owned())
        })
        .ok_or_else(invalid)?;
    Ok(vec![(key, path)])
}

pub struct Watch {
    pub updates: mpsc::Receiver<Result<Batch, Failure>>,
    pub requests: mpsc::Sender<PathBuf>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Watch {
    pub fn start(library: &Path, dir: PathBuf) -> Result<Self, Failure> {
        let mut db = Notes::open(library).map_err(storage)?;
        let (send, updates) = mpsc::channel();
        let (requests, queue) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let worker = std::thread::Builder::new()
            .name("brn-inbox".into())
            .spawn(move || {
                // Retry from the private library once per launch, even if the
                // inbox was emptied before a previous extraction finished.
                let retry = crate::pdf::unfinished(&mut db, &cancel);
                if !retry
                    .as_ref()
                    .is_ok_and(|p| p.documents.is_empty() && p.warnings.is_empty())
                {
                    let _ = send.send(retry.map(|processing| Batch {
                        processing,
                        ..Batch::default()
                    }));
                }
                let mut changes = Changes::default();
                let mut previous_error = None;
                loop {
                    let request = match queue.recv_timeout(Duration::from_millis(850)) {
                        Ok(path) => Some(path),
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                    };
                    if cancel.load(Ordering::Acquire) {
                        break;
                    }
                    let automatic = request.is_none();
                    let result = if let Some(path) = request {
                        selected(path)
                    } else {
                        match changes.ready(&dir) {
                            Ok(ready) => {
                                previous_error = None;
                                if ready.is_empty() {
                                    continue;
                                }
                                Ok(ready)
                            }
                            Err(e) if previous_error.as_ref() == Some(&e) => continue,
                            Err(e) => {
                                previous_error = Some(e.clone());
                                Err(e)
                            }
                        }
                    };
                    let result = result.map(|files| capture(&mut db, files, &cancel));
                    // A scan with no changes should not clear a useful retry report.
                    if automatic
                        && result.as_ref().is_ok_and(|batch| {
                            batch.imported.is_empty()
                                && batch.failed.is_empty()
                                && batch.processing.warnings.is_empty()
                                && !batch
                                    .processing
                                    .documents
                                    .iter()
                                    .any(|d| d["changed"] == true)
                        })
                    {
                        continue;
                    }
                    if send.send(result).is_err() {
                        break;
                    }
                }
            })
            .map_err(input_error)?;
        Ok(Self {
            updates,
            requests,
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.requests.send(PathBuf::new());
        if let Some(job) = self.worker.take() {
            let _ = job.join();
        }
    }
}

#[cfg(unix)]
#[test]
fn observe_an_atomic_replacement_even_when_the_size_and_date_are_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.eml");
    let mut changes = Changes::default();
    std::fs::write(&file, "old").unwrap();
    let modified = file.metadata().unwrap().modified().unwrap();
    assert!(changes.ready(dir.path()).unwrap().is_empty());
    assert_eq!(changes.ready(dir.path()).unwrap().len(), 1);
    let replacement = dir.path().join(".temporary");
    std::fs::write(&replacement, "new").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&replacement)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    std::fs::rename(replacement, &file).unwrap();
    assert!(changes.ready(dir.path()).unwrap().is_empty());
    assert_eq!(changes.ready(dir.path()).unwrap().len(), 1);
    assert!(changes.ready(dir.path()).unwrap().is_empty());
}

#[test]
fn wait_for_stable_captures_and_ignore_unrelated_files() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("test.eml");
    let mut changes = Changes::default();
    std::fs::write(&file, b"half").unwrap();
    std::fs::write(dir.path().join("owner.md"), b"private").unwrap();
    std::fs::write(dir.path().join(".staging.pdf"), b"incoming").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&file, dir.path().join("link.pdf")).unwrap();
    assert!(changes.ready(dir.path()).unwrap().is_empty());
    std::fs::write(&file, b"complete").unwrap();
    assert!(changes.ready(dir.path()).unwrap().is_empty());
    assert_eq!(
        changes.ready(dir.path()).unwrap(),
        [("email-test".into(), file.clone())]
    );
    assert!(changes.ready(dir.path()).unwrap().is_empty());
    std::fs::remove_file(&file).unwrap();
    assert!(changes.ready(dir.path()).unwrap().is_empty());
    std::fs::write(&file, b"complete").unwrap();
    assert!(changes.ready(dir.path()).unwrap().is_empty());
    assert_eq!(changes.ready(dir.path()).unwrap().len(), 1);
}
