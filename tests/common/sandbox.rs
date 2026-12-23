use crate::common::Workspace;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

pub fn isolated(w: &Workspace, program: &str) -> Command {
    let root = w.dir.path().canonicalize().unwrap();
    let mut cmd = Command::new("/usr/bin/sandbox-exec");
    cmd.arg("-D")
        .arg(format!("ROOT={}", root.display()))
        .args([
            "-p",
            r#"(version 1)(allow default)(deny file-read* file-write* (subpath (param "ROOT")))"#,
            program,
        ])
        .env_clear()
        .stdin(Stdio::null())
        .process_group(0);
    for key in ["HOME", "PATH", "USER", "TMPDIR", "LANG"] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    cmd
}
