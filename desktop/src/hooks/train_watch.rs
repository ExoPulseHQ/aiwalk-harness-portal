//! `train_watch`: tells the Claude session that started a training on a lab machine when that machine runs low on
//! memory (RAM below 20% available: warn, once; below 10%: alert, on every prompt until it drops) and when its run
//! died. Since 2026-11-27, when a training on horse was killed by the OOM killer and the session that started it
//! never found out. The machine side is `exo train watch` (hosts/exo); see handoffs/2026-12-20_trainguard/DESIGN.md.
//!
//! A hook cannot push a message, so this one speaks on the two events it gets: UserPromptSubmit, and PostToolUse of
//! the Bash call that launched a run. It never waits on ssh: a per-machine cache answers (stale-while-revalidate),
//! and an out-of-date cache starts a detached `aiwalk-setup hook train_watch --refresh DEST UNITS` that asks the
//! machine and writes the cache for the next time.
//!
//! State, under `~/.cache/aiwalk-setup/train_watch/`:
//!   `<session>.json`            { "runs": [{dest, unit, started}], "notified": { dest: "ok"|"warn"|"alert"|"old" } }
//!   `cache/<dest>__<session>.json`  { "checked_at": epoch s, "result": <`exo train watch` output> }
//!   `cache/<dest>__<session>.lock`  its mtime = the last refresh start (no new refresh for 2 minutes)
//! The cache is per session because `--units` is, and one machine's cache must not hide another session's units.

use super::git_discipline_reminder as gd;
use super::pycompat::{context_json, fill};
use super::{text, texts, Out};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const EMBEDDED: &str = include_str!("texts/train_watch.json");
/// A cache older than this is refreshed (seconds).
const STALE: u64 = 300;
/// No second refresh for a machine inside this (seconds).
const LOCK: u64 = 120;
const SSH_TIMEOUT: u64 = 45;

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// The app's cache folder for this hook.
fn root() -> PathBuf { crate::home().join(".cache").join("aiwalk-setup").join("train_watch") }

/// A name safe as a file name.
fn safe(s: &str) -> String { s.chars().map(|c| if c.is_ascii_alphanumeric() || "_.@-".contains(c) { c } else { '_' }).collect() }

/// The (dest, unit) a PostToolUse input started: an ssh `exo train launch` to a lab machine whose stdout holds a JSON
/// line with `"ok": true` and `"unit"`.
pub fn launched(input: &Value, hosts: &[String]) -> Option<(String, String)> {
    if input["tool_name"] != "Bash" { return None }
    let cmd = input["tool_input"]["command"].as_str()?;
    if !cmd.contains("exo train launch") { return None }
    let host = gd::lab_host(cmd, hosts)?;
    let dest = gd::dest(cmd, &host);
    let r = &input["tool_response"];
    let out = r["stdout"].as_str().or_else(|| r.as_str()).or_else(|| r["output"].as_str())?;
    let unit = out.lines().find_map(|l| {
        let v: Value = serde_json::from_str(l.trim()).ok()?;
        (v["ok"] == true).then(|| v["unit"].as_str().map(String::from)).flatten()
    })?;
    Some((dest, unit))
}

/// Whether a refresh should be started: no cache, or one older than STALE, and no refresh started inside LOCK.
/// `checked_at` is the cache's time, `lock_at` the last refresh start.
pub fn needs_refresh(checked_at: Option<u64>, lock_at: Option<u64>, now: u64) -> bool {
    let stale = checked_at.map_or(true, |c| now.saturating_sub(c) > STALE);
    let locked = lock_at.map_or(false, |l| now.saturating_sub(l) < LOCK);
    stale && !locked
}

fn pct(v: &Value) -> String { v.as_f64().map_or("?".into(), |x| format!("{x:.0}")) }

/// What to say about one machine, from its `exo train watch` result; changes `st` (what was said, runs that ended).
pub fn decide(st: &mut Value, dest: &str, result: &Value, t: &Value) -> Vec<String> {
    let mut out = vec![];
    let runs: Vec<Value> = st["runs"].as_array().cloned().unwrap_or_default();
    let mine: Vec<String> = runs.iter().filter(|r| r["dest"] == dest).filter_map(|r| r["unit"].as_str().map(String::from)).collect();
    if mine.is_empty() { return out }
    let seen = st["notified"][dest].as_str().unwrap_or("").to_string();
    let Some(level) = result["level"].as_str() else {
        // an old exo (no `train watch`, it printed usage or an error object): say so once
        if seen != "old" { out.push(fill(&text(t, "old_exo"), &[("dest", dest)])); st["notified"][dest] = json!("old"); }
        return out;
    };
    let units = mine.join(", ");
    let ram = pct(&result["ram"]["available_pct"]);
    let gpu: String = result["gpus"].as_array().into_iter().flatten().filter(|g| g["level"].as_str().is_some_and(|l| l != "ok"))
        .map(|g| fill(&text(t, "gpu"), &[("index", &g["index"].to_string()), ("free_pct", &pct(&g["free_pct"]))])).collect();
    let lines = |key: &str| -> String {
        let l: Vec<&str> = result[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if l.is_empty() { String::new() } else if key == "alerts" { l.iter().map(|s| format!("- {s}\n")).collect() } else { format!("{}。", l.join("；")) }
    };
    match level {
        "alert" => out.push(fill(&text(t, "alert"), &[("dest", dest), ("ram_pct", &ram), ("gpu", &gpu), ("alerts", lines("alerts").trim_end()), ("units", &units)])),
        "warn" if seen != "warn" => out.push(fill(&text(t, "warn"), &[("dest", dest), ("ram_pct", &ram), ("gpu", &gpu), ("alerts", &lines("warnings")), ("units", &units)])),
        _ => {}
    }
    st["notified"][dest] = json!(level);
    // runs that went inactive: once, then forgotten
    let mut gone = vec![];
    for u in result["units"].as_array().into_iter().flatten() {
        let Some(name) = u["unit"].as_str().filter(|n| mine.iter().any(|m| m == n)) else { continue };
        if u["active"] != false { continue }
        let reason = match u["killed"].as_str() {
            Some("memory limit") => "reason_memory_limit",
            Some("oom") => "reason_oom",
            _ => "reason_ended",
        };
        out.push(fill(&text(t, "ended"), &[("dest", dest), ("unit", name), ("reason", &text(t, reason))]));
        gone.push(name.to_string());
    }
    if !gone.is_empty() {
        let keep: Vec<Value> = runs.into_iter().filter(|r| !(r["dest"] == dest && r["unit"].as_str().is_some_and(|u| gone.iter().any(|g| g == u)))).collect();
        st["runs"] = Value::Array(keep);
    }
    out
}

fn read_json(p: &Path) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok() }

fn write_json(p: &Path, v: &Value) {
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(p, serde_json::to_string_pretty(v).unwrap_or_default());
}

fn mtime(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// One pass over this session's state in `root`: record a launch, then answer from the caches. `refresh` is called
/// for each machine whose cache is stale (the caller spawns); its arguments are dest and the units there.
fn step(root: &Path, input: &Value, hosts: &[String], now: u64, t: &Value, refresh: &mut dyn FnMut(&str, &[String])) -> Option<String> {
    let session = safe(input["session_id"].as_str().filter(|s| !s.is_empty())?);
    let event = input["hook_event_name"].as_str().unwrap_or("");
    let file = root.join(format!("{session}.json"));
    let mut st = read_json(&file).filter(Value::is_object).unwrap_or_else(|| json!({ "runs": [], "notified": {} }));
    let mut dirty = false;
    if event == "PostToolUse" {
        match launched(input, hosts) {
            Some((dest, unit)) => {
                let mut runs = st["runs"].as_array().cloned().unwrap_or_default();
                runs.retain(|r| !(r["dest"] == dest.as_str() && r["unit"] == unit.as_str()));
                runs.push(json!({ "dest": dest, "unit": unit, "started": now }));
                st["runs"] = Value::Array(runs);
                dirty = true;
            }
            None => return None,   // any other Bash call: nothing to say, nothing to read
        }
    } else if event != "UserPromptSubmit" { return None }
    let runs: Vec<Value> = st["runs"].as_array().cloned().unwrap_or_default();
    let mut dests: Vec<String> = vec![];
    for r in &runs { if let Some(d) = r["dest"].as_str() { if !dests.iter().any(|x| x == d) { dests.push(d.to_string()); } } }
    let mut said = vec![];
    for dest in &dests {
        let base = root.join("cache").join(format!("{}__{session}", safe(dest)));
        let cache = read_json(&base.with_extension("json"));
        let units: Vec<String> = runs.iter().filter(|r| r["dest"] == dest.as_str()).filter_map(|r| r["unit"].as_str().map(String::from)).collect();
        if needs_refresh(cache.as_ref().and_then(|c| c["checked_at"].as_u64()), mtime(&base.with_extension("lock")), now) {
            refresh(dest, &units);
        }
        if let Some(result) = cache.as_ref().map(|c| &c["result"]).filter(|r| r.is_object()) {
            let before = st.clone();
            said.extend(decide(&mut st, dest, result, t));
            dirty |= st != before;
        }
    }
    if st["runs"].as_array().is_some_and(Vec::is_empty) && st["notified"].as_object().is_some_and(|o| o.is_empty()) && !dirty { return None }
    if dirty { write_json(&file, &st); }
    (!said.is_empty()).then(|| context_json(event, &said.join("\n\n"), ""))
}

/// Starts `aiwalk-setup hook train_watch --refresh DEST UNITS SESSION` detached; the lock is written first, so two
/// prompts in a row start one.
fn spawn_refresh(root: &Path, session: &str, dest: &str, units: &[String]) {
    let lock = root.join("cache").join(format!("{}__{}.lock", safe(dest), safe(session)));
    if let Some(d) = lock.parent() { let _ = std::fs::create_dir_all(d); }
    let _ = std::fs::write(&lock, now().to_string());
    let Ok(exe) = std::env::current_exe() else { return };
    let mut c = crate::cmd(exe);
    c.args(["hook", "train_watch", "--refresh", dest, &units.join(","), session])
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    { use std::os::unix::process::CommandExt; c.process_group(0); }
    let _ = c.spawn();
}

fn valid(s: &str) -> bool { !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.@:,-".contains(c)) }

/// The detached side: `--refresh DEST UNITS SESSION` asks the machine and writes the cache. Always exit 0.
pub fn refresh(args: &[String]) -> i32 {
    let [dest, units, session] = args else { return 0 };
    if !valid(dest) || !valid(units) || !valid(session) || dest.starts_with('-') { return 0 }
    let remote = format!("~/.local/bin/exo train watch --units {units}");
    let Some((_, out, _)) = gd::program("ssh", &["-o", "BatchMode=yes", "-o", "ConnectTimeout=15", dest, &remote], SSH_TIMEOUT) else { return 0 };
    // exit 1 is "alert", still an answer; an old exo prints usage (not JSON): recorded as a result without `level`
    let result = out.lines().rev().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok().filter(Value::is_object))
        .or_else(|| (!out.trim().is_empty()).then(|| json!({ "old": true })));
    if let Some(result) = result {
        write_json(&root().join("cache").join(format!("{}__{}.json", safe(dest), safe(session))), &json!({ "checked_at": now(), "result": result }));
    }
    0
}

pub fn run(stdin: &[u8]) -> Out {
    let Ok(input) = serde_json::from_slice::<Value>(stdin) else { return Out::quiet() };
    let t = texts("train_watch", EMBEDDED);
    let root = root();
    let session = input["session_id"].as_str().unwrap_or_default().to_string();
    let mut spawn = |d: &str, u: &[String]| spawn_refresh(&root, &session, d, u);
    match step(&root, &input, &gd::machines(), now(), &t, &mut spawn) {
        Some(stdout) => Out { stdout, ..Out::quiet() },
        None => Out::quiet(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Value { serde_json::from_str(EMBEDDED).unwrap() }
    fn hosts() -> Vec<String> { ["dragon", "horse", "tiger"].map(String::from).to_vec() }
    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("train_watch_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }
    fn launch_input() -> Value {
        json!({ "hook_event_name": "PostToolUse", "session_id": "s1", "tool_name": "Bash",
            "tool_input": { "command": "ssh ntk@horse '~/.local/bin/exo train launch c.yaml l.log --by a --session s1'" },
            "tool_response": { "stdout": "{\"ok\": true, \"unit\": \"exo-train-1.scope\", \"by\": \"a\"}\n" } })
    }
    fn prompt() -> Value { json!({ "hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": "hi" }) }
    fn put_cache(root: &Path, dest: &str, at: u64, result: Value) {
        write_json(&root.join("cache").join(format!("{dest}__s1.json")), &json!({ "checked_at": at, "result": result }));
    }
    fn result(level: &str, pct: u32) -> Value {
        json!({ "ok": level != "alert", "level": level, "ram": { "available_pct": pct }, "gpus": [{ "index": 0, "free_pct": 7, "level": "alert" }],
            "alerts": ["RAM 可用 9%"], "warnings": ["RAM 可用 18%"], "units": [{ "unit": "exo-train-1.scope", "active": true, "killed": null }] })
    }
    fn go(root: &Path, input: &Value, now: u64) -> (Option<String>, Vec<(String, Vec<String>)>) {
        let mut asked = vec![];
        let r = step(root, input, &hosts(), now, &t(), &mut |d, u| asked.push((d.to_string(), u.to_vec())));
        (r, asked)
    }
    fn ctx(s: &Option<String>) -> String {
        let v: Value = serde_json::from_str(s.as_deref().unwrap()).unwrap();
        v["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string()
    }

    #[test]
    fn launch_record_parsed() {
        assert_eq!(launched(&launch_input(), &hosts()), Some(("ntk@horse".into(), "exo-train-1.scope".into())));
        let mut bad = launch_input(); bad["tool_response"]["stdout"] = json!("{\"ok\": false, \"error\": \"no room\"}");
        assert_eq!(launched(&bad, &hosts()), None);
        let mut other = launch_input(); other["tool_input"]["command"] = json!("ssh horse 'ls'");
        assert_eq!(launched(&other, &hosts()), None);
        let mut s = launch_input(); s["tool_response"] = json!("{\"ok\": true, \"unit\": \"u\"}");
        assert_eq!(launched(&s, &hosts()).map(|x| x.1), Some("u".into()));
    }

    #[test]
    fn cold_start_is_quiet() {
        let r = tmp("cold");
        assert_eq!(go(&r, &prompt(), 1000), (None, vec![]));
        assert_eq!(run(b"not json"), Out::quiet());
        assert_eq!(go(&r, &json!({ "hook_event_name": "UserPromptSubmit" }), 1000).0, None, "no session id");
        assert!(!r.join("s1.json").exists(), "a quiet prompt writes nothing");
    }

    #[test]
    fn launch_is_recorded_and_checked() {
        let r = tmp("rec");
        let (out, asked) = go(&r, &launch_input(), 1000);
        assert!(out.is_none());
        assert_eq!(asked, vec![("ntk@horse".to_string(), vec!["exo-train-1.scope".to_string()])]);
        let st = read_json(&r.join("s1.json")).unwrap();
        assert_eq!(st["runs"][0], json!({ "dest": "ntk@horse", "unit": "exo-train-1.scope", "started": 1000 }));
    }

    #[test]
    fn stale_cache_decision() {
        assert!(needs_refresh(None, None, 1000));
        assert!(!needs_refresh(Some(900), None, 1000), "fresh");
        assert!(needs_refresh(Some(600), None, 1000), "stale");
        assert!(!needs_refresh(Some(600), Some(950), 1000), "a refresh started 50 s ago");
        assert!(needs_refresh(Some(600), Some(800), 1000), "lock older than 2 minutes");
        let r = tmp("stale");
        go(&r, &launch_input(), 1000);
        put_cache(&r, "ntk@horse", 100, result("ok", 50));
        assert_eq!(go(&r, &prompt(), 1000).1.len(), 1, "stale cache asks for a refresh");
        put_cache(&r, "ntk@horse", 900, result("ok", 50));
        assert!(go(&r, &prompt(), 1000).1.is_empty(), "fresh cache does not");
    }

    #[test]
    fn warn_once_alert_repeats() {
        let r = tmp("levels");
        go(&r, &launch_input(), 1000);
        put_cache(&r, "ntk@horse", 990, result("ok", 50));
        assert_eq!(go(&r, &prompt(), 1000).0, None);
        put_cache(&r, "ntk@horse", 990, result("warn", 18));
        let w = ctx(&go(&r, &prompt(), 1001).0);
        assert!(w.contains("ntk@horse") && w.contains("18%") && w.contains("exo-train-1.scope"), "{w}");
        assert_eq!(go(&r, &prompt(), 1002).0, None, "warn only once");
        put_cache(&r, "ntk@horse", 990, result("alert", 9));
        for i in 0..3 {
            let a = ctx(&go(&r, &prompt(), 1003 + i).0);
            assert!(a.contains("9%") && a.contains("GPU 0 剩 7%") && a.contains("RAM 可用 9%"), "{a}");
            assert!(a.contains("不要再在") && a.contains("使用者") && a.contains("exo train stop") && a.contains("別人"), "{a}");
        }
        put_cache(&r, "ntk@horse", 990, result("warn", 15));
        assert!(go(&r, &prompt(), 1010).0.is_some(), "alert to warn is a level change");
        put_cache(&r, "ntk@horse", 990, result("ok", 40));
        assert_eq!(go(&r, &prompt(), 1011).0, None);
        put_cache(&r, "ntk@horse", 990, result("warn", 18));
        assert!(go(&r, &prompt(), 1012).0.is_some(), "after ok, warn speaks again");
    }

    #[test]
    fn killed_run_is_said_once_and_dropped() {
        let r = tmp("killed");
        go(&r, &launch_input(), 1000);
        let mut res = result("alert", 30);
        res["units"] = json!([{ "unit": "exo-train-1.scope", "active": false, "killed": "oom" }]);
        put_cache(&r, "ntk@horse", 990, res.clone());
        let a = ctx(&go(&r, &prompt(), 1001).0);
        assert!(a.contains("exo-train-1.scope") && a.contains("oom"), "{a}");
        assert!(read_json(&r.join("s1.json")).unwrap()["runs"].as_array().unwrap().is_empty());
        assert_eq!(go(&r, &prompt(), 1002).0, None, "dropped: nothing more");
        let mut ended = res; ended["level"] = json!("ok"); ended["units"][0]["killed"] = Value::Null;
        let mut st = json!({ "runs": [{ "dest": "d", "unit": "exo-train-1.scope" }], "notified": {} });
        assert!(decide(&mut st, "d", &ended, &t()).join("").contains("ended"));
    }

    #[test]
    fn old_exo_said_once() {
        let r = tmp("old");
        go(&r, &launch_input(), 1000);
        put_cache(&r, "ntk@horse", 990, json!({ "old": true }));
        assert!(ctx(&go(&r, &prompt(), 1001).0).contains("Update host tools"));
        assert_eq!(go(&r, &prompt(), 1002).0, None);
    }

    #[test]
    fn other_sessions_and_bash_calls_are_quiet() {
        let r = tmp("other");
        go(&r, &launch_input(), 1000);
        put_cache(&r, "ntk@horse", 990, result("alert", 5));
        let mut p = prompt(); p["session_id"] = json!("s2");
        assert_eq!(go(&r, &p, 1001).0, None, "another session did not start it");
        let mut ls = launch_input(); ls["tool_input"]["command"] = json!("ls");
        assert_eq!(go(&r, &ls, 1001), (None, vec![]));
    }

    #[test]
    fn refresh_refuses_odd_arguments() {
        assert_eq!(refresh(&["-oProxyCommand=x".into(), "u".into(), "s".into()]), 0);
        assert_eq!(refresh(&["a b".into(), "u".into(), "s".into()]), 0);
        assert_eq!(refresh(&[]), 0);
    }
}
