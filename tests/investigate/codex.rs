use super::{Library, SCOPE, client};
use serde_json::Value;
use std::{
    io::Write,
    process::{Command, Stdio},
};

const QUESTION: &str = "Investigate the Larch delivery. What date did the owner commit to,
why, and what change did the supplier later request? Find and open the current evidence.
You have 12 tool calls. Return only a single JSON object, starting with { and ending with }, without Markdown. Use fields confirmed and requested (day month),
reason (exact words after 'because' without punctuation), sources (array of key@revision
strings for just the decision, confirming report and later request), and draft (one
unsent supplier sentence confirming only the agreed date with the exact reason).";

#[test]
#[ignore = "uses local Codex subscription"]
fn structured() {
    investigate("codex", "gpt-6.3-astra", "chatgpt");
}

#[test]
#[ignore = "uses local Kiro subscription"]
fn kiro_structured() {
    investigate("kiro", "claude-opus-5.5", "kiro-cli");
}

fn investigate(agent: &str, model: &str, route: &str) {
    let mut lib = Library::new();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_brn2"));
    cmd.env_clear()
        .current_dir(lib.w.dir.path())
        .args(["--data-dir", ".", "ask", agent])
        .args(SCOPE);
    for key in ["HOME", "PATH", "USER", "LANG", "TMPDIR"] {
        if let Some(value) = std::env::var_os(key) {
            cmd.env(key, value);
        }
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{QUESTION}").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["agent"], agent);
    assert_eq!(report["route"], route);
    assert_eq!(report["model"], model);
    assert_eq!(
        report["effort"],
        if agent == "codex" {
            "persistent"
        } else {
            "medium"
        }
    );
    for item in report["opened"].as_array().unwrap() {
        let key = item["key"].as_str().unwrap();
        assert!(SCOPE.contains(&key));
        lib.scope
            .tools
            .opened
            .insert(key.to_owned(), item["revision"].as_i64().unwrap());
    }
    assert_eq!(lib.w.run(&["read", "draft"], "", 0)["revision"], 1);
    lib.verify(serde_json::from_str(report["answer"].as_str().unwrap()).unwrap());
}

#[test]
#[ignore = "interrupts a live Codex turn"]
fn stop() {
    let lib = Library::new();
    let saved = lib.w.run(&["read", "draft"], "", 0);
    let answer = client::turn(
        lib.w.dir.path(),
        ("gpt-6.3-astra", "persistent"),
        QUESTION,
        &std::sync::atomic::AtomicBool::new(false),
        crate::scope::tools(false).to_vec(),
        |_, _| None,
        |_| {},
    )
    .unwrap();
    assert!(answer.is_none());
    assert_eq!(lib.w.run(&["read", "draft"], "", 0), saved);
}
