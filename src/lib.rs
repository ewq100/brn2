//! Search, references and client boundaries shared by BRN and its live evaluations.
#[cfg(target_os = "macos")]
pub mod codex;
pub mod mail;
pub mod references;
#[cfg(target_os = "macos")]
pub mod sandbox;
pub mod scope;
pub mod search;
pub mod storage;
pub mod text;

/// Transient display events. Only the completed final answer is returned.
#[cfg(target_os = "macos")]
pub enum Preview<'a> {
    Ready,
    Reasoning,
    Summary(&'a str),
    Answer(&'a str),
}

/// Retain only explicit provider counters. Missing usage stays unknown.
#[cfg(target_os = "macos")]
pub fn with_usage(mut turn: serde_json::Value, usage: &serde_json::Value) -> serde_json::Value {
    if usage.is_object() {
        turn["tokens"] = serde_json::json!(usage["totalTokens"].as_u64());
        turn["usage"] = serde_json::json!({"input":usage["inputTokens"].as_u64(),
            "cached":usage["cachedInputTokens"].as_u64(),"output":usage["outputTokens"].as_u64()});
    }
    turn
}
