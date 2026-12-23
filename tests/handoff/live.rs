//! Opt-in checks of the official macOS clients. Only BRN opens the note store.
use super::{Workspace, handoff};
use serde_json::Value;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug)]
enum Agent {
    Codex,
    Kiro,
    Copilot,
    Antigravity,
}
use Agent::*;

#[derive(Debug, PartialEq)]
enum Failure {
    Denied,
    SignInRequired,
    Failed,
    WrongModel,
    Incomplete,
    Stopped,
    Timeout,
}
const UNAVAILABLE: &str = "brn-invalid-no-such-model";

#[test]
#[ignore = "uses local Codex and Kiro subscriptions"]
fn codex_to_kiro() {
    exercise(Codex, Kiro);
}

#[test]
#[ignore = "uses local Kiro and Codex subscriptions"]
fn kiro_to_codex() {
    exercise(Kiro, Codex);
}

#[test]
#[ignore = "uses local Copilot and Antigravity subscriptions"]
fn copilot_to_antigravity() {
    exercise(Copilot, Antigravity);
}

#[test]
#[ignore = "uses local Antigravity and Copilot subscriptions"]
fn antigravity_to_copilot() {
    exercise(Antigravity, Copilot);
}

fn exercise(first: Agent, second: Agent) {
    let w = Workspace::new();
    handoff(
        &w,
        |report, request| {
            let prompt = format!(
                "Use no tools. Record the owner's decision in one plain sentence. \
                 Copy the confirmed date (day month), exact reason and both references report@1 and request@1. \
                 Omit the rejected date.\nreport@1: {report}.\nrequest@1: {request}.\n\
                 Owner: Keep the confirmed date because the dock is booked."
            );
            first.ask(&w, &prompt)
        },
        |decision| {
            let prompt = format!(
                "Use no tools. Write one brief unsent supplier reply based only on this fictional decision. \
                 Copy the agreed date (day month) and the phrase after 'because' verbatim. \
                 Omit internal references.\nDecision: {decision}"
            );
            second.ask(&w, &prompt)
        },
    );
    let decision = w.run(&["read", "decision"], "", 0);
    let saved = w.run(&["read", "draft"], "", 0);
    for (model, expected) in [
        (UNAVAILABLE, Failure::Denied),
        (first.model(), Failure::Stopped),
    ] {
        let prompt = "Use no tools. Write a 300 word fictional supplier reply about moving delivery to 30 November.";
        let reply = first
            .run(&w, model, prompt, expected == Failure::Stopped)
            .map(|draft| {
                super::save_draft(
                    &w,
                    &saved["revision"].to_string(),
                    &decision["revision"].to_string(),
                    &draft,
                );
            });
        assert_eq!(reply.err(), Some(expected), "{first:?} {model}");
        assert_eq!(w.run(&["read", "draft"], "", 0), saved);
    }
}

#[test]
fn rejects_partial_replies_model_changes_and_sign_in_failures() {
    let message =
        r#"{"type":"assistant.message","data":{"model":"gpt-5.6-sol","content":"Draft"}}"#;
    assert_eq!(Copilot.reply(message, ""), Err(Failure::Incomplete));
    let complete = format!("{message}\n{}", r#"{"type":"result","exitCode":0}"#);
    assert_eq!(Copilot.reply(&complete, "").unwrap(), "Draft");
    assert_eq!(
        Copilot.reply(&complete.replace("gpt-5.6-sol", "auto"), ""),
        Err(Failure::WrongModel)
    );
    assert_eq!(
        failure("Error: Not logged in. Run codex login.", Codex.model()),
        Failure::SignInRequired
    );
    assert_eq!(
        failure("Failed to load models", Copilot.model()),
        Failure::Failed
    );
    assert_eq!(
        failure("Model test is not available", "test"),
        Failure::Denied
    );
    assert_eq!(
        failure("Model test\nNetwork not available", "test"),
        Failure::Failed
    );
}

#[test]
fn rejects_missing_or_truncated_results() {
    assert_eq!(
        Codex.reply("", "model: gpt-6.3-astra"),
        Err(Failure::Incomplete)
    );
    let event = r#"{"type":"runFinished","data":{"status":"success","stopReason":"end_turn","finalTextTruncated":true,"finalText":"Partial"}}"#;
    assert_eq!(Kiro.reply(event, ""), Err(Failure::Incomplete));
    let event = r#"{"event":"result","result":{"status":"ERROR","response":"Partial"}}"#;
    assert_eq!(Antigravity.reply(event, ""), Err(Failure::Incomplete));
}

#[test]
fn stop_discards_partial_output() {
    let w = Workspace::new();
    let mut cmd = isolated(&w, "sh");
    cmd.args([
        "-c",
        r#"echo '{"type":"turn.started"}'; echo 'partial reply'; exec sleep 5"#,
    ]);
    assert_eq!(capture(cmd, Some(Codex)), Err(Failure::Stopped));
}

#[test]
fn clients_cannot_open_the_workspace() {
    let w = Workspace::new();
    let path = w.dir.path().join("private");
    std::fs::write(&path, "other note").unwrap();
    let output = isolated(&w, "cat").arg(&path).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Operation not permitted"));
    let output = isolated(&w, "touch")
        .arg(w.dir.path().join("other"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("Operation not permitted"));
    assert_eq!(std::fs::read_to_string(path).unwrap(), "other note");
}

fn isolated(w: &Workspace, program: &str) -> Command {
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

impl Agent {
    fn model(self) -> &'static str {
        match self {
            Codex => "gpt-6.3-astra",
            Kiro => "claude-opus-5.5",
            Copilot => "gpt-5.6-sol",
            Antigravity => "gemini-helium-low",
        }
    }

    fn command(self, w: &Workspace, model: &str, stop: bool) -> Command {
        let (program, flags) = match self {
            Codex => (
                "codex",
                "exec --ignore-user-config --ephemeral --skip-git-repo-check --sandbox read-only --no-subagents --disable shell_tool",
            ),
            Kiro => (
                "kiro-cli",
                "chat --no-interactive --workspace-trust untrusted --v3 --trust-tools= --output-format stream-json --effort medium",
            ),
            Copilot => (
                "copilot",
                "--output-format json --no-ask-user --no-auto-update --no-custom-instructions --disable-builtin-mcps --sync-session=off --available-tools= --deny-tool=shell --deny-tool=write",
            ),
            Antigravity => (
                "agy",
                "--no-server --disable-slash-commands --print-timeout 60s --output-format stream-json",
            ),
        };
        let mut cmd = isolated(w, program);
        cmd.args(flags.split_whitespace()).args(["--model", model]);
        // Codex reports its model in the text banner and turn starts in JSON mode.
        if matches!(self, Codex) && stop {
            cmd.arg("--json");
        }
        if matches!(self, Antigravity) {
            cmd.args(["--settings", r#"{"permissions":{"deny":["*"]}}"#]);
        }
        if matches!(self, Copilot | Antigravity) {
            cmd.arg("-p");
        }
        cmd
    }

    fn ask(self, w: &Workspace, prompt: &str) -> String {
        self.run(w, self.model(), prompt, false)
            .unwrap_or_else(|e| panic!("{self:?} {}: {e:?}", self.model()))
    }

    fn run(self, w: &Workspace, model: &str, prompt: &str, stop: bool) -> Result<String, Failure> {
        eprintln!("{self:?} {model} stop={stop}");
        let empty = tempfile::tempdir().unwrap();
        let mut cmd = self.command(w, model, stop);
        cmd.current_dir(empty.path()).arg(prompt);
        let (ok, out, err) = capture(cmd, stop.then_some(self))?;
        if !ok {
            return Err(failure(&format!("{err}\n{out}"), model));
        }
        if stop {
            return Err(Failure::Incomplete); // The process finished before we could stop it.
        }
        if model != self.model() {
            return Err(Failure::WrongModel); // An unavailable selection must never succeed.
        }
        self.reply(&out, &err)
    }

    fn active(self, line: &str) -> bool {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return false;
        };
        match self {
            Codex => event["type"] == "turn.started",
            Kiro => event["data"]["update"]["sessionUpdate"] == "agent_message_chunk",
            Copilot => event["type"] == "model.call_start",
            Antigravity => {
                event["step_update"]["state"] == "ACTIVE"
                    && event["step_update"]["step_type"] == "agent_response"
            }
        }
    }

    fn reply(self, out: &str, err: &str) -> Result<String, Failure> {
        let events: Vec<Value> = out
            .lines()
            .filter_map(|s| serde_json::from_str(s).ok())
            .collect();
        let last = events.last().unwrap_or(&Value::Null);
        let (model, text) = match self {
            Codex => (
                err.lines().find_map(|s| s.strip_prefix("model: ")),
                Some(out),
            ),
            Kiro => {
                let data = &last["data"];
                if last["type"] != "runFinished"
                    || data["status"] != "success"
                    || data["stopReason"] != "end_turn"
                    || data["finalTextTruncated"] != false
                {
                    return Err(Failure::Incomplete);
                }
                let model = events.iter().rev().find_map(|e| {
                    e["data"]["update"]["configOptions"]
                        .as_array()?
                        .iter()
                        .find(|o| o["id"] == "model")?["currentValue"]
                        .as_str()
                });
                (model, data["finalText"].as_str())
            }
            Copilot => {
                if last["type"] != "result" || last["exitCode"] != 0 {
                    return Err(Failure::Incomplete);
                }
                let message = events
                    .iter()
                    .rev()
                    .find(|e| e["type"] == "assistant.message")
                    .ok_or(Failure::Incomplete)?;
                (
                    message["data"]["model"].as_str(),
                    message["data"]["content"].as_str(),
                )
            }
            Antigravity => {
                if last["event"] != "result" || last["result"]["status"] != "SUCCESS" {
                    return Err(Failure::Incomplete);
                }
                (
                    events[0]["init"]["model"].as_str(),
                    last["result"]["response"].as_str(),
                )
            }
        };
        if model != Some(self.model()) {
            return Err(Failure::WrongModel);
        }
        text.map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .ok_or(Failure::Incomplete)
    }
}

fn failure(log: &str, model: &str) -> Failure {
    let log = log.to_ascii_lowercase();
    if [
        "sign in",
        "not logged in",
        "unauthorized",
        "authentication required",
        "please login",
        "not authenticated",
        "please log in",
    ]
    .iter()
    .any(|s| log.contains(s))
    {
        Failure::SignInRequired
    } else if log.lines().any(|line| {
        line.contains(model)
            && ["not supported", "not available", "not recognized"]
                .iter()
                .any(|s| line.contains(s))
    }) {
        Failure::Denied
    } else {
        Failure::Failed
    }
}

// Temporary files keep both streams draining without logging private client diagnostics.
fn capture(mut cmd: Command, stop: Option<Agent>) -> Result<(bool, String, String), Failure> {
    let out = NamedTempFile::new().unwrap();
    let err = NamedTempFile::new().unwrap();
    let mut child = cmd
        .stdout(out.reopen().unwrap())
        .stderr(err.reopen().unwrap())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut stream = out.reopen().unwrap();
    let mut pending = Vec::new();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return Ok((
                status.success(),
                std::fs::read_to_string(out.path()).unwrap(),
                std::fs::read_to_string(err.path()).unwrap(),
            ));
        }
        let stopped = stop.is_some_and(|agent| {
            std::io::Read::read_to_end(&mut stream, &mut pending).unwrap();
            let Some(end) = pending.iter().rposition(|b| *b == b'\n') else {
                return false;
            };
            let active = String::from_utf8_lossy(&pending[..end])
                .lines()
                .any(|line| agent.active(line));
            pending.drain(..=end);
            active
        });
        if stopped || start.elapsed() > Duration::from_secs(90) {
            let killed = Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", child.id())])
                .status()
                .unwrap();
            let status = child.wait().unwrap();
            assert!(killed.success() && !status.success(), "missed active turn");
            return Err(if stopped {
                Failure::Stopped
            } else {
                Failure::Timeout
            });
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
