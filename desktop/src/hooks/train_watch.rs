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
use super::pycompat::{context_json, dumps_str, fill};
use super::{text, texts, Out};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const EMBEDDED: &str = include_str!("texts/train_watch.json");
/// A cache older than this is refreshed (seconds).
const STALE: u64 = 300;
/// No second refresh for a machine inside this (seconds).
const LOCK: u64 = 120;
const SSH_TIMEOUT: u64 = 45;
/// A cache older than this is not replayed as current: the hook says nothing until a refresh succeeds.
const TOO_OLD: u64 = 1800;
/// A run is forgotten after this, and the hook's own files are deleted after twice as long as it (seconds).
const RUN_LIFE: u64 = 7 * 86400;
const FILE_LIFE: u64 = 14 * 86400;

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// The app's cache folder for this hook.
fn root() -> PathBuf { crate::home().join(".cache").join("aiwalk-setup").join("train_watch") }

/// A name safe as a file name.
fn safe(s: &str) -> String { s.chars().map(|c| if c.is_ascii_alphanumeric() || "_.@-".contains(c) { c } else { '_' }).collect() }

/// `<root>/cache/<dest>__<session>.<ext>`, built by name (a dot in dest or session must not move the extension).
fn cache_file(root: &Path, dest: &str, session: &str, ext: &str) -> PathBuf {
    root.join("cache").join(format!("{}__{}.{ext}", safe(dest), safe(session)))
}

/// Seconds to wait after the `count`-th failed refresh in a row: 2, 4, 8 ... minutes, at most 60.
pub fn backoff(count: u32) -> u64 { (120u64 << count.saturating_sub(1).min(10)).min(3600) }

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

/// Whether a refresh should be started: no cache, or one older than STALE; no refresh started inside LOCK; and, after
/// failures, not before the backoff is over. `checked_at` is the cache's time, `lock_at` the last refresh start,
/// `fail` the (count, time) of the failures in a row (an expired portal login must not cost an ssh every 2 minutes).
pub fn needs_refresh(checked_at: Option<u64>, lock_at: Option<u64>, fail: Option<(u32, u64)>, now: u64) -> bool {
    let stale = checked_at.map_or(true, |c| now.saturating_sub(c) > STALE);
    let locked = lock_at.map_or(false, |l| now.saturating_sub(l) < LOCK);
    let waiting = fail.map_or(false, |(n, at)| now.saturating_sub(at) < backoff(n));
    stale && !locked && !waiting
}

fn pct(v: &Value) -> String { v.as_f64().map_or("?".into(), |x| format!("{x:.0}")) }

/// What to say about one machine, from its `exo train watch` result; changes `st` (what was said, runs that ended).
/// A run that ended gets its own message and nothing else that time (the level message would repeat it).
pub fn decide(st: &mut Value, dest: &str, result: &Value, t: &Value) -> Vec<String> {
    decide_both(st, dest, result, t).into_iter().map(|m| m.0).collect()
}

/// The reason text of an ended unit.
fn reason_of(u: &Value, t: &Value) -> String {
    text(t, match u["killed"].as_str() { Some("memory limit") => "reason_memory_limit", Some("oom") => "reason_oom", _ => "reason_ended" })
}

/// The one-line text for the person: the level (alert or warn) of a machine with RAM and GPU, and the run units there.
fn user_level(t: &Value, level: &str, dest: &str, result: &Value, units: &str) -> String {
    let gpu = gpu_text(result, t);
    fill(&text(t, if level == "alert" { "user_alert" } else { "user_warn" }), &[("dest", dest), ("ram_pct", &pct(&result["ram"]["available_pct"])), ("gpu", &gpu), ("units", units)])
}

/// "；GPU 0 剩 7%、GPU 1 剩 4%" for the cards that are not ok, or "".
fn gpu_text(result: &Value, t: &Value) -> String {
    let gpus: Vec<String> = result["gpus"].as_array().into_iter().flatten().filter(|g| g["level"].as_str().is_some_and(|l| l != "ok"))
        .map(|g| fill(&text(t, "gpu"), &[("index", &g["index"].to_string()), ("free_pct", &pct(&g["free_pct"]))])).collect();
    if gpus.is_empty() { String::new() } else { format!("；{}", gpus.join("、")) }
}

/// Like `decide`, each message as (for Claude, for the person).
pub fn decide_both(st: &mut Value, dest: &str, result: &Value, t: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let runs: Vec<Value> = st["runs"].as_array().cloned().unwrap_or_default();
    let mine: Vec<String> = runs.iter().filter(|r| r["dest"] == dest).filter_map(|r| r["unit"].as_str().map(String::from)).collect();
    if mine.is_empty() { return out }
    let seen = st["notified"][dest].as_str().unwrap_or("").to_string();
    let Some(level) = result["level"].as_str() else {
        // an old exo (no `train watch`, it printed usage or an error object): say so once
        if seen != "old" { out.push((fill(&text(t, "old_exo"), &[("dest", dest)]), fill(&text(t, "user_old_exo"), &[("dest", dest)]))); st["notified"][dest] = json!("old"); }
        return out;
    };
    // runs that went inactive: once, then forgotten
    let mut gone = vec![];
    for u in result["units"].as_array().into_iter().flatten() {
        let Some(name) = u["unit"].as_str().filter(|n| mine.iter().any(|m| m == n)) else { continue };
        if u["active"] != false { continue }
        let reason = reason_of(u, t);
        out.push((fill(&text(t, "ended"), &[("dest", dest), ("unit", name), ("reason", &reason)]), fill(&text(t, "user_ended"), &[("dest", dest), ("unit", name), ("reason", &reason)])));
        gone.push(name.to_string());
    }
    if !gone.is_empty() {
        let keep: Vec<Value> = runs.into_iter().filter(|r| !(r["dest"] == dest && r["unit"].as_str().is_some_and(|u| gone.iter().any(|g| g == u)))).collect();
        let left = keep.iter().any(|r| r["dest"] == dest);
        st["runs"] = Value::Array(keep);
        if !left { if let Some(o) = st["notified"].as_object_mut() { o.remove(dest); } }
        return out;
    }
    let units = mine.join(", ");
    let ram = pct(&result["ram"]["available_pct"]);
    let gpu = gpu_text(result, t);
    let lines = |key: &str| -> String {
        let l: Vec<&str> = result[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if l.is_empty() { String::new() } else if key == "alerts" { l.iter().map(|s| format!("- {s}\n")).collect() } else { format!("{}。", l.join("；")) }
    };
    match level {
        "alert" => out.push((fill(&text(t, "alert"), &[("dest", dest), ("ram_pct", &ram), ("gpu", &gpu), ("alerts", lines("alerts").trim_end()), ("units", &units)]), user_level(t, "alert", dest, result, &units))),
        "warn" if seen != "warn" => out.push((fill(&text(t, "warn"), &[("dest", dest), ("ram_pct", &ram), ("gpu", &gpu), ("alerts", &lines("warnings")), ("units", &units)]), user_level(t, "warn", dest, result, &units))),
        _ => {}
    }
    st["notified"][dest] = json!(level);
    out
}

/// The state with runs older than RUN_LIFE dropped, and `notified` kept only for machines that still have a run.
fn normalize(st: &mut Value, now: u64) {
    if !st.is_object() { *st = json!({}); }
    let runs: Vec<Value> = st["runs"].as_array().cloned().unwrap_or_default().into_iter()
        .filter(|r| r["started"].as_u64().map_or(true, |s| now.saturating_sub(s) <= RUN_LIFE)).collect();
    let dests: Vec<String> = runs.iter().filter_map(|r| r["dest"].as_str().map(String::from)).collect();
    let notified: serde_json::Map<String, Value> = st["notified"].as_object().cloned().unwrap_or_default().into_iter().filter(|(k, _)| dests.contains(k)).collect();
    st["runs"] = Value::Array(runs);
    st["notified"] = Value::Object(notified);
}

/// The session's state file, normalized; the empty state when there is none.
fn load(file: &Path, now: u64) -> Value {
    let mut st = read_json(file).filter(Value::is_object).unwrap_or_else(|| json!({}));
    normalize(&mut st, now);
    st
}

/// Reads the file fresh, applies `f`, writes it back atomically: a launch that landed meanwhile is kept, since only
/// this change is applied to what is on disk now.
fn update(file: &Path, now: u64, f: impl FnOnce(&mut Value)) {
    let mut st = load(file, now);
    f(&mut st);
    normalize(&mut st, now);
    write_json(file, &st);
}

/// Deletes this hook's files not touched for FILE_LIFE.
fn sweep(root: &Path, now: u64) {
    for dir in [root.to_path_buf(), root.join("cache")] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() && mtime(&p).is_some_and(|m| now.saturating_sub(m) > FILE_LIFE) { let _ = std::fs::remove_file(&p); }
        }
    }
}

fn read_json(p: &Path) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok() }

fn write_json(p: &Path, v: &Value) {
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    // a temporary file and a rename, so a reader never sees half a file
    let tmp = p.with_file_name(format!(".{}.{}.tmp", p.file_name().and_then(|n| n.to_str()).unwrap_or("x"), std::process::id()));
    if std::fs::write(&tmp, serde_json::to_string_pretty(v).unwrap_or_default()).is_ok() { let _ = std::fs::rename(&tmp, p); } else { let _ = std::fs::remove_file(&tmp); }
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
    if event == "PostToolUse" {
        let (dest, unit) = launched(input, hosts)?;   // any other Bash call: nothing to say, nothing to read
        update(&file, now, |st| {
            let mut runs = st["runs"].as_array().cloned().unwrap_or_default();
            runs.retain(|r| !(r["dest"] == dest.as_str() && r["unit"] == unit.as_str()));
            runs.push(json!({ "dest": dest, "unit": unit, "started": now }));
            st["runs"] = Value::Array(runs);
        });
    } else if event != "UserPromptSubmit" { return None }
    let loaded = load(&file, now);
    let mut st = loaded.clone();
    let runs: Vec<Value> = st["runs"].as_array().cloned().unwrap_or_default();
    let mut dests: Vec<String> = vec![];
    for r in &runs { if let Some(d) = r["dest"].as_str() { if !dests.iter().any(|x| x == d) { dests.push(d.to_string()); } } }
    let mut said: Vec<(String, String)> = vec![];
    for dest in &dests {
        let cache = read_json(&cache_file(root, dest, &session, "json"));
        let checked = cache.as_ref().and_then(|c| c["checked_at"].as_u64());
        let fail = read_json(&cache_file(root, dest, &session, "fail")).and_then(|f| Some((f["count"].as_u64()? as u32, f["at"].as_u64()?)));
        let units: Vec<String> = runs.iter().filter(|r| r["dest"] == dest.as_str()).filter_map(|r| r["unit"].as_str().map(String::from)).collect();
        if needs_refresh(checked, mtime(&cache_file(root, dest, &session, "lock")), fail, now) { refresh(dest, &units); }
        // an old answer is not replayed as current
        if checked.is_some_and(|c| now.saturating_sub(c) > TOO_OLD) { continue }
        if let Some(result) = cache.as_ref().map(|c| &c["result"]).filter(|r| r.is_object()) {
            said.extend(decide_both(&mut st, dest, result, t));
        }
    }
    if st != loaded {
        // only this pass's changes go onto what is on disk now
        let ended: Vec<Value> = runs.iter().filter(|r| !st["runs"].as_array().is_some_and(|a| a.contains(*r))).cloned().collect();
        update(&file, now, |disk| {
            let left: Vec<Value> = disk["runs"].as_array().cloned().unwrap_or_default().into_iter().filter(|r| !ended.contains(r)).collect();
            disk["runs"] = Value::Array(left);
            let mut n = disk["notified"].as_object().cloned().unwrap_or_default();
            for d in &dests { match st["notified"].get(d) { Some(v) => { n.insert(d.clone(), v.clone()); } None => { n.remove(d); } } }
            disk["notified"] = Value::Object(n);
        });
    }
    if said.is_empty() { return None }
    // Claude gets the full text as context; the person gets the one-liners as a warning line in the chat
    let user = said.iter().map(|m| m.1.as_str()).collect::<Vec<_>>().join("\n");
    let claude = said.iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join("\n\n");
    Some(context_json(event, &claude, &format!(", \"systemMessage\": {}", dumps_str(&user))))
}

/// Starts `aiwalk-setup hook train_watch --refresh DEST UNITS SESSION` detached; the lock is written first, so two
/// prompts in a row start one.
fn spawn_refresh(root: &Path, session: &str, dest: &str, units: &[String]) {
    let lock = cache_file(root, dest, session, "lock");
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

/// What one `ssh DEST exo train watch` answered: its JSON (exit 1 is "alert", still an answer), or `{"old": true}` when
/// the machine's exo has no `train` (it prints its usage to stderr and exits 2), or None when ssh itself failed (255,
/// a refused login), so a dropped connection is never taken for old host tools.
fn watch_result(code: i32, out: &str, err: &str) -> Option<Value> {
    out.lines().rev().find_map(|l| serde_json::from_str::<Value>(l.trim()).ok().filter(Value::is_object))
        .or_else(|| (code == 2 && err.contains("exo code status")).then(|| json!({ "old": true })))
}

fn valid(s: &str) -> bool { !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "_.@:,-".contains(c)) }

/// What to tell the person on the desktop after a refresh, and what is remembered so it is not told twice.
/// `prev` is the remembered {"level", "ended": [units]}; `units` the runs followed. A level change into alert counts
/// (so alert, then warn, then alert tells twice, and staying in alert does not), and each unit that ended once.
pub fn notify_decision(prev: &Value, result: &Value, units: &[String], dest: &str, t: &Value) -> (Vec<String>, Value) {
    let mut say = vec![];
    let was = prev["level"].as_str().unwrap_or("ok");
    let level = result["level"].as_str().unwrap_or(was);   // an old exo says nothing about the level
    if level == "alert" && was != "alert" { say.push(user_level(t, "alert", dest, result, &units.join(", "))); }
    let mut ended: Vec<String> = prev["ended"].as_array().into_iter().flatten().filter_map(|u| u.as_str().map(String::from)).collect();
    for u in result["units"].as_array().into_iter().flatten() {
        let Some(name) = u["unit"].as_str().filter(|n| units.iter().any(|m| m == n)) else { continue };
        if u["active"] != false || ended.iter().any(|e| e == name) { continue }
        say.push(fill(&text(t, "user_ended"), &[("dest", dest), ("unit", name), ("reason", &reason_of(u, t))]));
        ended.push(name.to_string());
    }
    (say, json!({ "level": level, "ended": ended }))
}

/// A desktop notification, as access.rs does it; a missing notifier is ignored. Windows: none (no toast helper here).
fn notify(text: &str) {
    use std::process::Stdio;
    #[cfg(all(unix, not(target_os = "macos")))]
    { let _ = crate::cmd("notify-send").args(["-a", "aIwalk System Setup", "Training machine", text]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
    #[cfg(target_os = "macos")]
    { let _ = crate::cmd("osascript").args(["-e", &format!("display notification {text:?} with title \"aIwalk System Setup\" subtitle \"Training machine\"")]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
    let _ = text;
}

/// Writes what a refresh got: the answer into the cache (and no failure left), or one more failure in the marker.
fn record_answer(root: &Path, dest: &str, session: &str, units: &[String], answer: Option<Value>, now: u64, t: &Value, notify: &mut dyn FnMut(&str)) {
    let (cache, fail) = (cache_file(root, dest, session, "json"), cache_file(root, dest, session, "fail"));
    match answer {
        Some(result) => {
            let prev = read_json(&cache).map_or(Value::Null, |c| c["notified"].clone());
            let (say, notified) = notify_decision(&prev, &result, units, dest, t);
            for s in &say { notify(s); }
            write_json(&cache, &json!({ "checked_at": now, "result": result, "notified": notified }));
            let _ = std::fs::remove_file(&fail);
        }
        None => {
            let count = read_json(&fail).and_then(|f| f["count"].as_u64()).unwrap_or(0) + 1;
            write_json(&fail, &json!({ "count": count, "at": now }));
        }
    }
}

/// The detached side: `--refresh DEST UNITS SESSION` asks the machine and writes the cache. Always exit 0.
/// No ssh ControlMaster: a persistent master would keep ssh's stdout open and the read would never end.
pub fn refresh(args: &[String]) -> i32 {
    let [dest, units, session] = args else { return 0 };
    if !valid(dest) || !valid(units) || !valid(session) || dest.starts_with('-') { return 0 }
    let remote = format!("~/.local/bin/exo train watch --units {units}");
    // A background check must never open a browser sign-in: ssh to a team machine runs `--ssh-cert`, which opens one
    // when the sign-in kept here cannot be renewed quietly (2026-12-21 Sean got Cloudflare pages in a browser window
    // that was not his signed-in one). Without a quiet sign-in this counts as a failed check and backs off.
    let machine = dest.rsplit('@').next().unwrap_or(dest);
    let quiet = crate::access::sign_in_quiet(&format!("ssh-{machine}{}", crate::access::zone()));
    let answer = if !quiet { None } else { gd::program("ssh", &["-n", "-o", "BatchMode=yes", "-o", "ConnectTimeout=15", "-o", "ControlMaster=no", "-o", "ControlPath=none", dest, &remote], SSH_TIMEOUT)
        .and_then(|(code, out, err)| watch_result(code, &out, &err)) };
    let units: Vec<String> = units.split(',').map(String::from).collect();
    record_answer(&root(), dest, session, &units, answer, now(), &texts("train_watch", EMBEDDED), &mut notify);
    0
}

pub fn run(stdin: &[u8]) -> Out {
    let Ok(input) = serde_json::from_slice::<Value>(stdin) else { return Out::quiet() };
    let t = texts("train_watch", EMBEDDED);
    let root = root();
    sweep(&root, now());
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
    #[test]
    fn what_the_machine_answered() {
        assert_eq!(watch_result(1, "{\"ok\": false, \"level\": \"alert\"}\n", "")
            .unwrap()["level"], "alert", "alert exits 1 and is still an answer");
        // exo VERSION 2 (no train), as horse answered on 2026-12-21
        assert_eq!(watch_result(2, "", "exo: the lab machines' side ...\n    exo code status [--no-fetch] ...\n"), Some(json!({ "old": true })));
        assert_eq!(watch_result(255, "", "ssh: connect to host horse: Connection refused"), None, "ssh failed, not old exo");
        assert_eq!(watch_result(2, "", "bash: exo: No such file"), None);
    }

    fn prompt() -> Value { json!({ "hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": "hi" }) }
    fn put_cache(root: &Path, dest: &str, at: u64, result: Value) {
        write_json(&cache_file(root, dest, "s1", "json"), &json!({ "checked_at": at, "result": result }));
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
        assert!(needs_refresh(None, None, None, 1000));
        assert!(!needs_refresh(Some(900), None, None, 1000), "fresh");
        assert!(needs_refresh(Some(600), None, None, 1000), "stale");
        assert!(!needs_refresh(Some(600), Some(950), None, 1000), "a refresh started 50 s ago");
        assert!(needs_refresh(Some(600), Some(800), None, 1000), "lock older than 2 minutes");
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
        assert!(!a.contains("🚨") && !a.contains("\n\n"), "one message, not alert plus ended: {a}");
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
    fn writes_are_atomic_and_merge() {
        let r = tmp("atomic");
        let f = r.join("s1.json");
        write_json(&f, &json!({ "runs": [] }));
        assert!(std::fs::read_dir(&r).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")), "no temp file left");
        // two launches whose state was read before either wrote: each is applied to what is on disk
        let (a, b) = (json!({ "dest": "ntk@horse", "unit": "a", "started": 5 }), json!({ "dest": "ntk@tiger", "unit": "b", "started": 5 }));
        update(&f, 10, |s| s["runs"] = json!([a]));
        update(&f, 10, |s| { let mut v = s["runs"].as_array().cloned().unwrap(); v.push(b.clone()); s["runs"] = json!(v); });
        assert_eq!(read_json(&f).unwrap()["runs"].as_array().unwrap().len(), 2);
        // a pass that read [a] and ends a does not wipe b, which landed meanwhile
        let ended = vec![a.clone()];
        update(&f, 10, |d| { let left: Vec<Value> = d["runs"].as_array().cloned().unwrap().into_iter().filter(|x| !ended.contains(x)).collect(); d["runs"] = json!(left); });
        assert_eq!(read_json(&f).unwrap()["runs"], json!([b]));
    }

    #[test]
    fn failures_back_off_and_success_resets() {
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 20].map(backoff), [120, 240, 480, 960, 1920, 3600, 3600, 3600]);
        assert!(!needs_refresh(None, None, Some((1, 1000)), 1100), "2 min not over");
        assert!(needs_refresh(None, None, Some((1, 1000)), 1121));
        assert!(!needs_refresh(None, None, Some((3, 1000)), 1400), "third failure waits 8 min");
        let r = tmp("fail");
        record_answer(&r, "d", "s1", &[], None, 1000, &t(), &mut |_| {});
        record_answer(&r, "d", "s1", &[], None, 1200, &t(), &mut |_| {});
        assert_eq!(read_json(&cache_file(&r, "d", "s1", "fail")).unwrap(), json!({ "count": 2, "at": 1200 }));
        record_answer(&r, "d", "s1", &[], Some(json!({ "level": "ok" })), 1300, &t(), &mut |_| {});
        assert!(!cache_file(&r, "d", "s1", "fail").exists());
        assert_eq!(read_json(&cache_file(&r, "d", "s1", "json")).unwrap()["checked_at"], 1300);
        // the hook honours the marker: failed 1 min ago, so no refresh although there is no cache
        record_answer(&r, "d", "s1", &[], None, 2000, &t(), &mut |_| {});
        std::fs::remove_file(cache_file(&r, "d", "s1", "json")).unwrap();
        write_json(&r.join("s1.json"), &json!({ "runs": [{ "dest": "d", "unit": "u", "started": 1990 }] }));
        assert!(go(&r, &prompt(), 2060).1.is_empty());
        assert_eq!(go(&r, &prompt(), 2130).1.len(), 1);
    }

    #[test]
    fn old_cache_is_not_replayed() {
        let r = tmp("toold");
        go(&r, &launch_input(), 1000);
        put_cache(&r, "ntk@horse", 1000, result("alert", 5));
        assert!(go(&r, &prompt(), 1000 + TOO_OLD).0.is_some());
        assert_eq!(go(&r, &prompt(), 1001 + TOO_OLD).0, None, "older than 30 minutes: quiet");
    }

    #[test]
    fn old_runs_dropped_and_old_files_swept() {
        let r = tmp("life");
        write_json(&r.join("s1.json"), &json!({ "runs": [{ "dest": "ntk@horse", "unit": "u", "started": 100 }], "notified": { "ntk@horse": "warn" } }));
        put_cache(&r, "ntk@horse", 100, result("alert", 5));
        let late = 100 + RUN_LIFE + 1;
        assert_eq!(go(&r, &prompt(), late), (None, vec![]), "a week-old run is forgotten, no ssh for it");
        let old = r.join("cache").join("x__y.json");
        write_json(&old, &json!({}));
        let t = std::time::SystemTime::now() - std::time::Duration::from_secs(FILE_LIFE + 100);
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(t).unwrap();
        sweep(&r, now());
        assert!(!old.exists());
        assert!(cache_file(&r, "ntk@horse", "s1", "json").exists(), "fresh file stays");
    }

    #[test]
    fn dotted_names_find_their_files() {
        let r = tmp("dots");
        let (d, s) = ("ntk@lab.example.com", "a.b");
        assert_eq!(cache_file(&r, d, s, "json").file_name().unwrap().to_string_lossy(), "ntk@lab.example.com__a.b.json");
        assert_eq!(cache_file(&r, d, s, "lock").file_name().unwrap().to_string_lossy(), "ntk@lab.example.com__a.b.lock");
        write_json(&r.join("a.b.json"), &json!({ "runs": [{ "dest": d, "unit": "u", "started": 1000 }] }));
        write_json(&cache_file(&r, d, s, "json"), &json!({ "checked_at": 990, "result": result("ok", 50) }));
        let input = json!({ "hook_event_name": "UserPromptSubmit", "session_id": s });
        assert!(go(&r, &input, 1000).1.is_empty(), "the fresh cache is found");
    }

    #[test]
    fn notified_resets_when_runs_end() {
        let mut st = json!({ "runs": [{ "dest": "d", "unit": "u" }], "notified": { "d": "warn" } });
        let mut res = result("warn", 18); res["units"] = json!([{ "unit": "u", "active": false, "killed": null }]);
        decide(&mut st, "d", &res, &t());
        assert!(st["notified"].get("d").is_none());
        // and a day-old state with no run for it is cleaned on load
        let mut n = json!({ "runs": [], "notified": { "d": "alert" } });
        normalize(&mut n, 10);
        assert!(n["notified"].as_object().unwrap().is_empty());
    }

    #[test]
    fn gpus_are_separated() {
        let mut st = json!({ "runs": [{ "dest": "d", "unit": "u" }], "notified": {} });
        let mut res = result("alert", 5);
        res["gpus"] = json!([{ "index": 0, "free_pct": 7, "level": "alert" }, { "index": 1, "free_pct": 4, "level": "alert" }]);
        let m = decide(&mut st, "d", &res, &t()).join("");
        assert!(m.contains("GPU 0 剩 7%、GPU 1 剩 4%"), "{m}");
    }

    #[test]
    fn the_person_gets_a_system_message_too() {
        let r = tmp("sysmsg");
        go(&r, &launch_input(), 1000);
        let sys = |o: &Option<String>| -> String { serde_json::from_str::<Value>(o.as_deref().unwrap()).unwrap()["systemMessage"].as_str().unwrap().to_string() };
        put_cache(&r, "ntk@horse", 990, result("warn", 18));
        let w = go(&r, &prompt(), 1001).0;
        assert!(sys(&w).contains("ntk@horse") && sys(&w).contains("warn") && sys(&w).contains("18%"), "{}", sys(&w));
        assert!(ctx(&w).contains("這則只提醒一次"), "Claude keeps its own text");
        put_cache(&r, "ntk@horse", 990, result("alert", 9));
        for i in 0..2 {
            let a = go(&r, &prompt(), 1002 + i).0;
            assert!(sys(&a).contains("alert") && sys(&a).contains("9%") && sys(&a).contains("GPU 0 剩 7%") && sys(&a).contains("exo-train-1.scope"), "{}", sys(&a));
            assert!(!sys(&a).contains("處理順序"), "one line only");
        }
        let mut k = result("alert", 9); k["units"] = json!([{ "unit": "exo-train-1.scope", "active": false, "killed": "oom" }]);
        put_cache(&r, "ntk@horse", 990, k);
        assert!(sys(&go(&r, &prompt(), 1010).0).contains("oom"));
        // old host tools, once
        put_cache(&r, "ntk@horse", 1020, result("ok", 50));
        go(&r, &launch_input(), 1020);
        put_cache(&r, "ntk@horse", 1020, json!({ "old": true }));
        assert!(sys(&go(&r, &prompt(), 1021).0).contains("Update host tools"));
        // quiet: no message of either kind
        put_cache(&r, "ntk@horse", 1020, result("ok", 50));
        assert_eq!(go(&r, &prompt(), 1022).0, None);
    }

    #[test]
    fn desktop_notification_decision() {
        let units = vec!["u1".to_string()];
        let n = |prev: &Value, res: &Value| notify_decision(prev, res, &units, "ntk@horse", &t());
        let mk = |level: &str, active: bool, killed: Value| { let mut r = result(level, 9); r["units"] = json!([{ "unit": "u1", "active": active, "killed": killed }]); r };
        let (say, st) = n(&Value::Null, &mk("ok", true, Value::Null));
        assert!(say.is_empty());
        let (say, st) = n(&st, &mk("alert", true, Value::Null));
        assert_eq!(say.len(), 1, "into alert");
        assert!(say[0].contains("ntk@horse") && say[0].contains("9%"), "{say:?}");
        let (say, st) = n(&st, &mk("alert", true, Value::Null));
        assert!(say.is_empty(), "still alert: not again");
        let (say, st) = n(&st, &mk("warn", true, Value::Null));
        assert!(say.is_empty());
        let (say, st) = n(&st, &mk("alert", true, Value::Null));
        assert_eq!(say.len(), 1, "back to warn, then alert: again");
        let (say, st) = n(&st, &mk("alert", false, json!("oom")));
        assert_eq!(say.len(), 1, "killed: its own notice, alert not repeated");
        assert!(say[0].contains("u1") && say[0].contains("oom"), "{say:?}");
        let (say, st) = n(&st, &mk("alert", false, json!("oom")));
        assert!(say.is_empty(), "killed once");
        assert_eq!(st["level"], "alert");
        let (say, st2) = n(&st, &json!({ "old": true }));
        assert!(say.is_empty() && st2["level"] == "alert", "an old exo changes nothing");
        // through record_answer: remembered in the cache
        let r = tmp("notify");
        let mut told = vec![];
        record_answer(&r, "d", "s1", &units, Some(mk("alert", true, Value::Null)), 100, &t(), &mut |s| told.push(s.to_string()));
        record_answer(&r, "d", "s1", &units, Some(mk("alert", true, Value::Null)), 400, &t(), &mut |s| told.push(s.to_string()));
        assert_eq!(told.len(), 1);
    }

    #[test]
    fn refresh_refuses_odd_arguments() {
        assert_eq!(refresh(&["-oProxyCommand=x".into(), "u".into(), "s".into()]), 0);
        assert_eq!(refresh(&["a b".into(), "u".into(), "s".into()]), 0);
        assert_eq!(refresh(&[]), 0);
    }
}
