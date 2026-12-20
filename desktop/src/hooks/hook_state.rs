//! Per-session memory for the reminder hooks, and the long-session check.
//!
//! The reminders (writing style, primary log, file location, biz neutral, training run, slide layout) used to inject
//! their full text on every matching edit; 82 to 90% of those were repeats within one session. `first_time` lets a
//! hook say its text once per (session, hook, class) and stay quiet after. Only informational context goes through
//! it: a deny (new-file gate, star limit, review gate) is never deduped.
//!
//! State: one empty marker file per (hook, class) in `<temp>/exopulse_hook_seen/<md5(session)>/`. Session folders
//! untouched for a week are removed whenever a new one is made, so the folder cannot grow for ever.
//!
//! Compaction and /clear: the reminder text is gone from the context afterwards, so the SessionStart hook
//! (`skills_registry_reminder`, which Claude Code runs with `source` = startup, resume, clear or compact) calls
//! `rearm`, which deletes that session's markers. Limit: a hook run is only seen through the vault's settings.json;
//! if the vault does not run a SessionStart hook, a compaction is not seen and the reminders stay silent until the
//! next new session.
//!
//! `context_tokens` reads the last assistant message's usage from the transcript tail, for `session_length_reminder`.

use super::writing_style_reminder::{gettempdir, md5_hex};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const ROOT: &str = "exopulse_hook_seen";
const KEEP: Duration = Duration::from_secs(7 * 24 * 3600);

fn root() -> Option<PathBuf> { gettempdir().ok().map(|t| Path::new(&t).join(ROOT)) }
fn session_dir(root: &Path, session: &str) -> PathBuf { root.join(md5_hex(session.as_bytes())) }

/// True the first time this (session, hook, class) asks, and records it. True also when there is no session id or
/// the temp folder cannot be written: saying a reminder twice is better than losing it.
pub fn first_time(session: &str, hook: &str, class: &str) -> bool {
    if session.is_empty() { return true }
    let Some(root) = root() else { return true };
    let dir = session_dir(&root, session);
    if !dir.exists() {
        if std::fs::create_dir_all(&dir).is_err() { return true }
        prune(&root, &dir);
    }
    let marker = dir.join(md5_hex(format!("{hook}:{class}").as_bytes()));
    if marker.exists() { return false }
    let _ = std::fs::File::create(&marker);
    true
}

/// Forgets what this session has been told: its reminders are out of the context now.
pub fn rearm(session: &str) {
    if session.is_empty() { return }
    if let Some(root) = root() { let _ = std::fs::remove_dir_all(session_dir(&root, session)); }
}

/// Removes session folders nobody touched for a week, except `keep`.
fn prune(root: &Path, keep: &Path) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d > KEEP);
        if old && e.path() != keep { let _ = std::fs::remove_dir_all(e.path()); }
    }
}

/// The session id in a hook payload.
pub fn session_id(stdin: &[u8]) -> String {
    serde_json::from_slice::<serde_json::Value>(stdin).ok().and_then(|v| v["session_id"].as_str().map(String::from)).unwrap_or_default()
}

/// Tokens the session sends per request now: input + cache_creation_input + cache_read_input of the last assistant
/// message that has usage. Reads only the tail of the transcript (256 KB, then 4 MB when no usage is in it).
pub fn context_tokens(transcript: &Path) -> Option<u64> {
    let mut f = std::fs::File::open(transcript).ok()?;
    let len = f.metadata().ok()?.len();
    for window in [256 << 10, 4 << 20] {
        let start = len.saturating_sub(window);
        f.seek(SeekFrom::Start(start)).ok()?;
        let mut buf = vec![];
        f.by_ref().take(window).read_to_end(&mut buf).ok()?;
        let text = String::from_utf8_lossy(&buf);
        // the first line may be cut in half when the read did not start at the file's start
        let lines: Vec<&str> = text.lines().skip(usize::from(start > 0)).collect();
        for line in lines.iter().rev().filter(|l| l.contains("\"usage\"")) {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
            if v["type"] != "assistant" || v["isSidechain"] == true { continue }
            let u = &v["message"]["usage"];
            let n: u64 = ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"].iter().map(|k| u[*k].as_u64().unwrap_or(0)).sum();
            if n > 0 { return Some(n) }
        }
        if start == 0 { break }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sid(tag: &str) -> String { format!("hs-{tag}-{}-{}", std::process::id(), SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos())) }

    #[test]
    fn once_per_session_hook_and_class() {
        let (a, b) = (sid("a"), sid("b"));
        assert!(first_time(&a, "writing_style_reminder", "summary"));
        assert!(!first_time(&a, "writing_style_reminder", "summary"), "same class again");
        assert!(first_time(&a, "writing_style_reminder", "slide"), "another class");
        assert!(first_time(&a, "primary_log_reminder", "summary"), "another hook");
        assert!(first_time(&b, "writing_style_reminder", "summary"), "another session");
        rearm(&a);
        assert!(first_time(&a, "writing_style_reminder", "summary"), "after a compaction");
        assert!(first_time("", "x", "y") && first_time("", "x", "y"), "no session id: always");
        rearm(&a); rearm(&b);
    }

    #[test]
    fn context_from_the_transcript_tail() {
        let dir = std::env::temp_dir().join(sid("tr"));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("t.jsonl");
        let line = |i: u64, c: u64, r: u64| format!("{{\"type\":\"assistant\",\"message\":{{\"usage\":{{\"input_tokens\":{i},\"cache_creation_input_tokens\":{c},\"cache_read_input_tokens\":{r},\"output_tokens\":9}}}}}}\n");
        let big = format!("{{\"type\":\"user\",\"message\":{{\"content\":\"{}\"}}}}\n", "x".repeat(600_000));   // longer than the first window
        std::fs::write(&f, format!("{}{}{}{}", line(1, 2, 3), big, line(5, 100, 299_000), "{\"type\":\"user\"}\n")).unwrap();
        assert_eq!(context_tokens(&f), Some(299_105));
        std::fs::write(&f, format!("{}{}", line(1, 2, 3), big)).unwrap();
        assert_eq!(context_tokens(&f), Some(6), "found in the wider window");
        assert_eq!(context_tokens(&dir.join("none")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Cold start: each reminder hook from a fresh stdin payload, twice in one session.
    #[test]
    fn reminders_speak_once_per_session_and_class_cold() {
        use serde_json::json;
        let s = sid("cold");
        let edit = |sess: &str, f: &str| super::super::writing_style_reminder::run(json!({"hook_event_name":"PreToolUse","session_id":sess,"cwd":"/tmp","tool_name":"Edit","tool_input":{"file_path":f,"old_string":"a","new_string":"b"}}).to_string().as_bytes()).stdout;
        assert!(edit(&s, "/tmp/vault/A_Summary.md").contains("additionalContext"));
        assert_eq!(edit(&s, "/tmp/vault/B_Summary.md"), "", "same session, same class");
        assert!(edit(&s, "/tmp/vault/A_Slide.md").contains("additionalContext"), "another class");
        assert!(edit(&s, "/tmp/vault/_Log.md").contains("additionalContext"), "primary log is its own class");
        assert!(edit(&sid("other"), "/tmp/vault/A_Summary.md").contains("additionalContext"), "another session");
        // a deny is never held back, however often it comes
        let long = format!("> **\u{2605} x**\u{ff1a}{}", "\u{5b57}".repeat(130));
        let star = || super::super::writing_style_reminder::run(json!({"session_id":s,"cwd":"/tmp","tool_name":"Edit","tool_input":{"file_path":"/tmp/vault/C_Summary.md","old_string":"x","new_string":long}}).to_string().as_bytes()).stdout;
        assert!(star().contains("\"deny\"") && star().contains("\"deny\""));
        // a compaction (SessionStart, source compact) lets the reminders speak again; startup does not
        let start = |source: &str| super::super::skills_registry_reminder::run(json!({"hook_event_name":"SessionStart","session_id":s,"source":source}).to_string().as_bytes());
        start("startup");
        assert_eq!(edit(&s, "/tmp/vault/B_Summary.md"), "");
        start("compact");
        assert!(edit(&s, "/tmp/vault/B_Summary.md").contains("additionalContext"));

        let bash = |run: fn(&[u8]) -> super::super::Out, sess: &str, c: &str| run(json!({"hook_event_name":"PreToolUse","session_id":sess,"tool_name":"Bash","tool_input":{"command":c}}).to_string().as_bytes()).stdout;
        let loc = super::super::file_location_reminder::run;
        assert!(bash(loc, &s, "x > ~/run.log").contains("additionalContext") && bash(loc, &s, "x > ~/run2.log").is_empty());
        let train = super::super::training_run_reminder::run;
        assert!(bash(train, &s, "python -m deprl.main a").contains("additionalContext"));
        assert!(bash(train, &s, "python -m deprl.main a").is_empty(), "the same text again");
        assert!(bash(train, &s, "python -m deprl.main v15a").contains("additionalContext"), "another fixture is news");
        let slide = |sess: &str| super::super::slide_layout_reminder::run(json!({"session_id":sess,"tool_input":{"file_path":"/tmp/none/A_Slide.md"}}).to_string().as_bytes()).stdout;
        assert!(slide(&s).contains("additionalContext") && slide(&s).is_empty() && !slide(&sid("o")).is_empty());
        let plog = |sess: &str| super::super::primary_log_reminder::run(json!({"session_id":sess,"tool_name":"Edit","tool_input":{"file_path":"/tmp/none/_Log.md","old_string":"a","new_string":"b"}}).to_string().as_bytes()).stdout;
        assert!(plog(&s).contains("additionalContext") && plog(&s).is_empty() && !plog(&sid("p")).is_empty());
        rearm(&s);
    }
}
