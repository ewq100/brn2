//! First run is local. Checking dependencies never opens a database or signs in.
use crate::{Failure, Notes, input_error, usage};
use serde_json::{Value, json};
use std::env;
use std::path::{Path, PathBuf};

pub fn home() -> Result<PathBuf, Failure> {
    let home = PathBuf::from(env::var_os("HOME").ok_or_else(usage)?);
    if !home.is_absolute() {
        return Err(usage());
    }
    #[cfg(target_os = "macos")]
    return Ok(home.join("Library/Application Support/BRN2"));
    #[cfg(not(target_os = "macos"))]
    Ok(home.join(".local/share/brn2"))
}

pub fn private_dir(path: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

pub fn init(dir: &Path) -> Result<Value, Failure> {
    let inbox = dir.join("Inbox");
    private_dir(&inbox).map_err(input_error)?;
    Notes::open(dir)?;
    Ok(json!({"directory":dir,"inbox":inbox}))
}

pub fn executable(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(name))
        .find(|file| {
            let Ok(meta) = file.metadata() else {
                return false;
            };
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o111 == 0 {
                    return false;
                }
            }
            meta.is_file()
        })
}

pub fn doctor(dir: &Path) -> Value {
    let text = executable("pdftotext");
    let page = executable("pdftoppm");
    let ready = text.is_some() && page.is_some();
    let mut pdf = json!({"ready":ready,"pdftotext":text,"pdftoppm":page});
    if !ready {
        pdf["hint"] = json!(
            "Install Poppler (Homebrew or MacPorts on macOS) and put pdftotext and pdftoppm on PATH. Retry stored originals with brn2 process KEY."
        );
    }
    json!({"version":env!("CARGO_PKG_VERSION"),"build_revision":env!("BRN_BUILD_REVISION"),
        "directory":dir,"initialized":dir.join("brn2.sqlite3").is_file(),
        "inbox":dir.join("Inbox"),"pdf":pdf,"agents":{"supported":cfg!(target_os="macos"),
        "codex":executable("codex"),"kiro":executable("kiro-cli")}})
}
