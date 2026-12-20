//! `session_length_reminder`: once per session, when the context first passes 300k tokens, a short reminder to write a
//! handoff and start a new session (the vault's CLAUDE.md caps a session at about 300 to 400k: past 400k a request
//! costs far more). The context size is read from the transcript's last assistant usage (`hook_state::context_tokens`).
//!
//! Runs on UserPromptSubmit: once per prompt, cheap, and the vault's settings.json needs one line for it. PreToolUse
//! would also see long autonomous runs but pays the tail read on every tool call. The answer carries the event name
//! the payload gives, so either works. After a compaction `rearm` clears the marker, so a session that grows again
//! is told again.

use super::hook_state::{context_tokens, first_time, session_id};
use super::pycompat::{context_json, fill};
use super::{text, texts, Out};
use std::path::Path;

const EMBEDDED: &str = include_str!("texts/session_length_reminder.json");
pub const LIMIT: u64 = 300_000;

pub fn run(stdin: &[u8]) -> Out {
    let Ok(data) = serde_json::from_slice::<serde_json::Value>(stdin) else { return Out::quiet() };
    let Some(path) = data["transcript_path"].as_str().filter(|p| !p.is_empty()) else { return Out::quiet() };
    let Some(n) = context_tokens(Path::new(path)).filter(|n| *n > LIMIT) else { return Out::quiet() };
    if !first_time(&session_id(stdin), "session_length_reminder", "300k") { return Out::quiet() }
    let event = data["hook_event_name"].as_str().filter(|e| !e.is_empty()).unwrap_or("UserPromptSubmit");
    let t = texts("session_length_reminder", EMBEDDED);
    Out { stdout: context_json(event, &fill(&text(&t, "reminder"), &[("tokens", &(n / 1000).to_string())]), ""), ..Out::quiet() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cold start: the whole hook from a fresh payload.
    #[test]
    fn long_session_once_cold() {
        let dir = std::env::temp_dir().join(format!("sl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (f, session) = (dir.join("t.jsonl"), format!("sl-cold-{}", std::process::id()));
        let usage = |n: u64| format!("{{\"type\":\"user\"}}\n{{\"type\":\"assistant\",\"message\":{{\"usage\":{{\"input_tokens\":3,\"cache_creation_input_tokens\":1000,\"cache_read_input_tokens\":{n}}}}}}}\n");
        let call = || run(serde_json::json!({"hook_event_name":"UserPromptSubmit","session_id":session,"transcript_path":f,"prompt":"go"}).to_string().as_bytes()).stdout;
        std::fs::write(&f, usage(120_000)).unwrap();
        assert_eq!(call(), "", "below 300k");
        std::fs::write(&f, usage(320_000)).unwrap();
        let first = call();
        assert!(first.contains("UserPromptSubmit") && first.contains("321k"), "{first}");
        assert_eq!(call(), "", "second call is silent");
        super::super::hook_state::rearm(&session);
        assert!(!call().is_empty(), "after a compaction it may speak again");
        super::super::hook_state::rearm(&session);
        assert_eq!(run(b"not json"), Out::quiet());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
