//! An opt-in Codex App Server turn with only the experiment's dynamic tools.
use super::{Library, sandbox::isolated};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const MODEL: &str = "gpt-6.3-astra";
const QUESTION: &str = "Investigate the Larch delivery. What date did the owner commit to,
why, and what change did the supplier later request? Find and open the current evidence.
You have 12 tool calls. Return only JSON with fields confirmed and requested (day month),
reason (exact words after 'because' without punctuation), sources (array of key@revision
strings for just the decision, confirming report and later request), and draft (one
unsent supplier sentence confirming only the agreed date with the exact reason).";

#[test]
#[ignore = "uses local Codex subscription"]
fn structured() {
    let mut lib = Library::new();
    let answer = investigate(&mut lib, false).unwrap();
    lib.verify(answer);
}

#[test]
#[ignore = "interrupts a live Codex turn"]
fn stop() {
    let mut lib = Library::new();
    let saved = lib.w.run(&["read", "draft"], "", 0);
    assert_eq!(investigate(&mut lib, true), None);
    assert_eq!(lib.w.run(&["read", "draft"], "", 0), saved);
}

fn tool(name: &str, description: &str, field: &str, schema: Value) -> Value {
    json!({"type":"function", "name":name, "description":description,
        "inputSchema":{"type":"object","properties":{(field):schema},
                       "required":[field],"additionalProperties":false}})
}

// Reap the server even when a timeout or failed assertion ends the experiment.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn investigate(lib: &mut Library, stop: bool) -> Option<Value> {
    let empty = tempfile::tempdir().unwrap();
    let child = isolated(&lib.w, "codex")
        .current_dir(empty.path())
        .args(["app-server", "--stdio", "--disable", "shell_tool"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut server = Server(child);
    let mut input = server.0.stdin.take().unwrap();
    let output = server.0.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let started = Instant::now();
    let mut send = |msg: Value| writeln!(input, "{msg}").unwrap();
    send(json!({"id":1,"method":"initialize","params":{
        "clientInfo":{"name":"brn2","version":"0.1.0"},"capabilities":{"experimentalApi":true}
    }}));
    let mut answer = None;
    let mut interrupted = false;
    let mut tokens = Value::Null;
    loop {
        let remaining = Duration::from_secs(90).saturating_sub(started.elapsed());
        let line = rx
            .recv_timeout(remaining)
            .expect("Codex stopped responding");
        let msg: Value = serde_json::from_str(&line).unwrap();
        let p = &msg["params"];
        assert!(
            msg.get("error").is_none(),
            "Codex request failed ({})",
            msg["error"]["code"]
        );
        match (msg["method"].as_str(), msg["id"].as_u64()) {
            (None, Some(1)) => {
                send(json!({"method":"initialized"}));
                send(json!({"id":2,"method":"thread/start","params":{
                    "ephemeral":true,"isolatedDynamicTools":true,"environments":[],"selectedCapabilityRoots":[],
                    "model":MODEL,"allowProviderModelFallback":false,
                    "baseInstructions":"Help the owner inspect fictional notes.",
                    "developerInstructions":"Use only the supplied tools. Cite notes you opened.",
                    "dynamicTools":[
                        tool("search","Find current keys and revisions by case-insensitive substring in key or text.","query", json!({"type":"string"})),
                        tool("read","Open one or more current notes together by exact key.","keys",
                            json!({"type":"array","items":{"type":"string"},"minItems":1,"maxItems":12}))
                    ]
                }}));
            }
            (None, Some(2)) => {
                let r = &msg["result"];
                assert_eq!(r["model"], MODEL);
                assert_eq!(r["modelProvider"], "openai");
                assert_eq!(r["isolatedDynamicTools"], true);
                send(json!({"id":3,"method":"turn/start","params":{
                    "threadId":r["thread"]["id"],"input":[{"type":"text","text":QUESTION}]
                }}));
            }
            (Some("item/tool/call"), _) => {
                if stop {
                    if !interrupted {
                        send(
                            json!({"id":4,"method":"turn/interrupt","params":{"threadId":p["threadId"],"turnId":p["turnId"]}}),
                        );
                        interrupted = true;
                    }
                    continue;
                }
                let name = p["tool"].as_str().unwrap();
                let result = lib.call(name, &p["arguments"]);
                send(json!({"id":msg["id"], "result":{
                    "success":result.get("error").is_none(),
                    "contentItems":[{"type":"inputText","text":result.to_string()}]
                }}));
            }
            (Some("item/completed"), _) if p["item"]["phase"] == "final_answer" => {
                answer = Some(
                    serde_json::from_str(p["item"]["text"].as_str().unwrap())
                        .expect("expected JSON answer"),
                );
            }
            (Some("thread/tokenUsage/updated"), _) => {
                tokens = p["tokenUsage"]["total"]["totalTokens"].clone()
            }
            (Some("turn/completed"), _) => {
                assert_eq!(
                    p["turn"]["status"],
                    if stop { "interrupted" } else { "completed" }
                );
                assert_eq!(interrupted, stop);
                break;
            }
            (Some(method), Some(_)) => panic!("unexpected Codex request {method}"),
            _ => {}
        }
    }
    drop(input);
    drop(server);
    eprintln!(
        "Codex: {} tools, {tokens} tokens, {:?}",
        lib.calls,
        started.elapsed()
    );
    answer
}
