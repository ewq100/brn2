mod common;
use common::Workspace;
use serde_json::Value;
use std::process::Command;

fn user(home: &Workspace, args: &[&str], code: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .env("HOME", home.dir.path())
        .env("PATH", home.dir.path())
        .current_dir(home.dir.path())
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?} {output:?}");
    serde_json::from_slice(if code == 0 {
        &output.stdout
    } else {
        &output.stderr
    })
    .unwrap()
}

#[test]
fn init_uses_a_private_home_and_doctor_never_creates_a_library() {
    let w = Workspace::new();
    let info = user(&w, &["doctor"], 0);
    assert_eq!(info["initialized"], false);
    assert_eq!(info["pdf"]["ready"], false);
    assert!(info["pdf"]["hint"].as_str().unwrap().contains("Poppler"));
    assert_eq!(w.dir.path().read_dir().unwrap().count(), 0);
    user(&w, &["resume"], 4);
    let init = user(&w, &["init"], 0);
    let dir = std::path::Path::new(init["directory"].as_str().unwrap());
    assert!(dir.starts_with(w.dir.path()) && dir != w.dir.path());
    assert!(dir.join("brn2.sqlite3").is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(dir.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
    let inbox = std::path::Path::new(init["inbox"].as_str().unwrap());
    std::fs::write(inbox.join("Teams - Planning - e1.md"), "Delivery moved").unwrap();
    assert_eq!(user(&w, &["inbox"], 0)["imported"][0]["key"], "teams-e1");
    assert_eq!(user(&w, &["doctor"], 0)["initialized"], true);
    user(&w, &["init"], 0);
    assert_eq!(user(&w, &["read", "teams-e1"], 0)["text"], "Delivery moved");
    assert!(!w.dir.path().join("brn2.sqlite3").exists());
}

#[test]
fn a_recovered_library_is_ready_for_the_next_capture() {
    let w = Workspace::new();
    let root = w.dir.path();
    user(&w, &["init"], 0);
    user(&w, &["backup", "Snapshot"], 0);
    assert!(!root.join("Snapshot/Inbox").exists());
    user(&w, &["--data-dir", "Recovered", "recover", "Snapshot"], 0);
    let inbox = root.join("Recovered/Inbox");
    assert!(inbox.is_dir());
    #[cfg(unix)]
    for path in [root.join("Snapshot"), root.join("Recovered"), inbox.clone()] {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
    std::fs::write(inbox.join("Teams - Planning - e1.md"), "New booking").unwrap();
    let scan = user(&w, &["--data-dir", "Recovered", "inbox"], 0);
    assert_eq!(scan["imported"][0]["key"], "teams-e1");
    let saved = user(&w, &["--data-dir", "Recovered", "read", "teams-e1"], 0);
    assert_eq!(saved["text"], "New booking");
}

#[test]
fn recovery_preserves_existing_files_and_fails_before_publication_if_inbox_is_blocked() {
    let w = Workspace::new();
    let root = w.dir.path();
    user(&w, &["init"], 0);
    user(&w, &["backup", "Snapshot"], 0);
    let restore = ["--data-dir", "Recovered", "recover", "Snapshot"];
    std::fs::create_dir(root.join("Recovered")).unwrap();
    let inbox = root.join("Recovered/Inbox");
    std::fs::write(&inbox, "keep").unwrap();
    user(&w, &restore, 1);
    assert!(!root.join("Recovered/brn2.sqlite3").exists());
    assert_eq!(std::fs::read_to_string(&inbox).unwrap(), "keep");
    std::fs::remove_file(&inbox).unwrap();
    std::fs::create_dir(&inbox).unwrap();
    std::fs::write(inbox.join("pending.md"), "queued").unwrap();
    user(&w, &restore, 0);
    assert_eq!(
        std::fs::read_to_string(inbox.join("pending.md")).unwrap(),
        "queued"
    );
    user(&w, &restore, 1);
}

#[test]
fn a_mistyped_workspace_cannot_look_like_empty_search_results() {
    let w = Workspace::new();
    for args in [
        &["read", "missing"][..],
        &["search", "anything"],
        &["resume"],
        &["sources", "missing"],
        &["attention"],
    ] {
        assert_eq!(w.run(args, "", 4)["error"], "missing");
        assert!(!w.dir.path().join("brn2.sqlite3").exists());
    }
}

#[test]
fn version_works_without_a_home_or_database() {
    let output = Command::new(env!("CARGO_BIN_EXE_brn2"))
        .env_clear()
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("brn2 {}", env!("CARGO_PKG_VERSION"))
    );
}
