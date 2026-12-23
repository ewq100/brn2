//! Every call launches the shipped binary, so no in-memory state survives a command.
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Stdio};
use tempfile::TempDir;

pub struct Workspace {
    pub dir: TempDir,
}

impl Workspace {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    pub fn run(&self, args: &[&str], input: &str, status: i32) -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_brn2"))
            .env_clear()
            // An unset PATH still searches /usr/bin on some systems. Keep
            // optional processors out of the account-free fixture commands.
            .env("PATH", self.dir.path().join("no-tools"))
            .current_dir(self.dir.path())
            .args(["--data-dir", "."])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        eprintln!(
            "brn2 {args:?} -> {} {}{}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(status), "{args:?}");
        let (payload, empty) = if status == 0 {
            (&out.stdout, &out.stderr)
        } else {
            (&out.stderr, &out.stdout)
        };
        assert!(empty.is_empty());
        serde_json::from_slice(payload).expect("one JSON result")
    }
}
