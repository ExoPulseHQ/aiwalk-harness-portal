//! `slide_questions`: holds a slide-writing session to every question the user asked, so each one gets an answer in
//! some page's body (the vault's Obsidian_Cowork_Guide §Slide 回答使用者問過的問題). One hook, four events:
//! - UserPromptSubmit: appends the prompt, word for word, to this session's log outside the vault. Says nothing.
//! - PreToolUse: denies a tool call that names the log folder, so Claude cannot rewrite what the user said (LOCK).
//! - PostToolUse on an Edit/Write/MultiEdit of a `*_Slide.md`: ties the deck to the session; when an edit lands on
//!   another page than the last one, tells Claude to ask the user, once per page, whether the page it left is final.
//!   A Bash command that writes to a `*_Slide.md` (python, sed -i, a redirect...) ties the deck too; its page is unknown.
//!   A `*_Slide.html` works the same way: its lists are JSON in `<script type="application/json" id="slide-questions">` and
//!   its page N is the Nth `<section class="slide…">` that opens a line.
//! - The same PostToolUse, when the edit leaves a page whose questions are all `status: final` and that page was not
//!   checked as it now reads: runs `claude -p` on that page alone (no tools, no user settings, run outside the vault)
//!   and hands Claude the verdicts. An "answered" whose quote is not on the page counts as not answered; when any
//!   question is not plainly answered, two more runs vote and two of three decide (WALL, SCHEMA, VOTE).
//! - Stop also checks every question marked `answered` with a `claude -p` that did not write the page, given the user's
//!   words only, and sets the failed ones back to `open` in the deck (the writer does not grade itself).
//! - A question the user ticked in the plugin's Questions panel carries `by: user`. It is the user's decision: no checker
//!   grades it, a tool call that changes its status or drops the mark is put back (PreToolUse notes the ticks, PostToolUse
//!   compares), and a tool call that writes the mark itself is denied.
//! - Stop: only for a deck written since the last Stop, so work on something else is never held to a slide. The prompts of
//!   the turns that wrote the deck must appear in its frontmatter, in a `questions:` entry's `ask` or in `excluded:`; one
//!   that does not blocks the turn and is listed (GATE). The prompts of the turns in between are shown once with them, for
//!   Claude to pick out any that asked about the deck. Nothing missing, nothing said.
//! Prompts Claude Code writes itself (a background task's notice, another session's message) are not the user's: not logged.
//! A missing or broken file, input that is not JSON: say nothing, exit 0.

use super::pycompat::{basename, context_json, dumps_str, fill, read_text};
use super::{text, texts, Out};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};

const EMBEDDED: &str = include_str!("texts/slide_questions.json");
/// A shell command that may write a file.
const WRITERS: &str = r"\b(rm|mv|cp|tee|truncate|dd|python3?|perl|ruby|node)\b|>|\bsed\b[^|;&]*\s-i";

fn writes(cmd: &str) -> bool { fancy_regex::Regex::new(WRITERS).map(|r| r.is_match(cmd).unwrap_or(true)).unwrap_or(true) }

/// The first file called `name` under `dir`, at most `depth` folders down, skipping hidden folders.
fn find(dir: &Path, name: &str, depth: u8) -> Option<PathBuf> {
    let mut subs = vec![];
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        let n = e.file_name().to_string_lossy().to_string();
        if n == name && p.is_file() { return Some(p) }
        if depth > 0 && !n.starts_with('.') && n != "node_modules" && p.is_dir() { subs.push(p) }
    }
    subs.iter().find_map(|d| find(d, name, depth - 1))
}

/// The `*_Slide.md` files a writing shell command names, as existing paths: absolute, from the session's folder, from
/// a folder the command `cd`s into, else found by name under the session's folder.
fn bash_slides(cmd: &str, cwd: &Path) -> Vec<String> {
    if !writes(cmd) { return vec![] }
    let (Ok(names), Ok(cds)) = (fancy_regex::Regex::new(r#"[^\s"'=<>|;&()$]*_Slide\.(?:md|html)"#), fancy_regex::Regex::new(r#"\bcd\s+(?:"([^"]+)"|'([^']+)'|([^\s;&|]+))"#)) else { return vec![] };
    let dirs: Vec<PathBuf> = cds.captures_iter(cmd).flatten()
        .filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3)).map(|m| cwd.join(m.as_str()))).collect();
    let mut out: Vec<String> = vec![];
    for m in names.find_iter(cmd).flatten() {
        let n = Path::new(m.as_str());
        let hit = std::iter::once(cwd.join(n)).chain(dirs.iter().map(|d| d.join(n))).find(|p| p.is_file())
            .or_else(|| find(cwd, basename(m.as_str()), 4));
        if let Some(p) = hit.and_then(|p| p.canonicalize().ok()) {
            let p = p.to_string_lossy().to_string();
            if !out.contains(&p) { out.push(p) }
        }
    }
    out
}
/// Whether the file changed since the user's last prompt (the log's own time; 2 s of slack for disks that keep whole
/// seconds). A shell command that only reads a slide (`grep … 2>/dev/null`, a Python script) looks like a writing one.
fn changed_since_prompt(fp: &str, log: &Path) -> bool {
    let at = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    match (at(Path::new(fp)), at(log)) { (Some(f), Some(l)) => f + std::time::Duration::from_secs(2) >= l, _ => true }
}

/// Notes that the deck was written in the turn of the session's last prompt, tying it to the session the first time.
fn touch(st: &mut Value, fp: &str, prompts: usize) {
    let now = prompts.saturating_sub(1);
    if st["decks"][fp].is_null() { st["decks"][fp] = json!({ "from": now, "page": null, "asked": [] }) }
    let d = &mut st["decks"][fp];
    d["dirty"] = json!(true);
    if !d["worked"].is_array() { d["worked"] = json!([]) }
    if let Some(w) = d["worked"].as_array_mut().filter(|w| !w.contains(&json!(now))) { w.push(json!(now)) }
}

/// How the prompts that Claude Code writes itself begin.
const NOT_THE_USER: [&str; 5] = ["<task-notification>", "<cross-session-message", "<agent-message", "<teammate-message", "[SYSTEM NOTIFICATION"];

const FOLDER: &str = "aiwalk-slide-questions";

/// The session id as a file name: letters, digits, `-` and `_` only.
fn sid(input: &Value) -> Option<String> {
    let s: String = input["session_id"].as_str()?.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect();
    (!s.is_empty()).then_some(s)
}

/// The prompts logged for a session, oldest first.
fn prompts(dir: &Path, s: &str) -> Vec<String> {
    std::fs::read_to_string(dir.join(format!("{s}.log"))).unwrap_or_default().lines()
        .filter_map(|l| serde_json::from_str::<String>(l).ok()).collect()
}

fn state(dir: &Path, s: &str) -> Value {
    std::fs::read_to_string(dir.join(format!("{s}.json"))).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or(json!({}))
}
fn save(dir: &Path, s: &str, v: &Value) { let _ = std::fs::write(dir.join(format!("{s}.json")), v.to_string()); }

/// An html slide (it opens with a tag, where a Markdown deck opens with its `---` frontmatter).
fn is_html(doc: &str) -> bool { doc.trim_start().starts_with('<') }

/// An html slide's lists: the JSON in `<script type="application/json" id="slide-questions">`.
fn html_lists(doc: &str) -> Value {
    fancy_regex::Regex::new(r#"(?is)<script\b[^>]*\bid=["']slide-questions["'][^>]*>(.*?)</script>"#).ok()
        .and_then(|re| re.captures(doc).ok().flatten())
        .and_then(|c| serde_json::from_str::<Value>(c.get(1)?.as_str()).ok())
        .filter(Value::is_object).unwrap_or(json!({}))
}

/// Where each page of an html slide starts: every `<section … class="slide…">` that opens a line. One named inside a
/// comment or a script does not open a line, so it is no page.
fn html_pages(doc: &str) -> Vec<usize> {
    fancy_regex::Regex::new(r#"(?mi)^[ \t]*<section\b[^>]*\bclass=["']slide\b"#)
        .map(|re| re.find_iter(doc).flatten().map(|m| m.start()).collect()).unwrap_or_default()
}

/// Every `ask` under `questions:` and every item under `excluded:` in the frontmatter (an html slide: in its JSON block).
pub fn entries(doc: &str) -> Vec<String> {
    if is_html(doc) {
        let v = html_lists(doc);
        let asks = v["questions"].as_array().into_iter().flatten().filter_map(|q| q.as_str().or(q["ask"].as_str()));
        let ex = v["excluded"].as_array().into_iter().flatten().filter_map(Value::as_str);
        return asks.chain(ex).map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect();
    }
    let doc = doc.replace("\r\n", "\n");
    let Some(rest) = doc.strip_prefix("---\n") else { return vec![] };
    let fm = &rest[..rest.find("\n---").unwrap_or(rest.len())];
    let unquote = |v: &str| -> String {
        let v = v.trim();
        if v.starts_with('"') { return serde_json::from_str::<String>(v).unwrap_or_else(|_| v.trim_matches('"').to_string()) }
        if v.starts_with('\'') { return v.trim_matches('\'').replace("''", "'") }
        v.to_string()
    };
    let (mut key, mut out) = (String::new(), vec![]);
    for l in fm.lines() {
        if !l.starts_with([' ', '\t', '-']) { key = l.split(':').next().unwrap_or("").trim().to_string(); continue }
        let item = l.trim_start().strip_prefix("- ");
        match key.as_str() {
            "questions" => if let Some(v) = item.unwrap_or(l.trim_start()).strip_prefix("ask:") { out.push(unquote(v)) },
            "excluded" => if let Some(v) = item { out.push(unquote(v)) },
            _ => {}
        }
    }
    out.into_iter().filter(|e| !e.is_empty()).collect()
}

/// The page (cover = 1) holding byte `pos` of the deck, or None inside the frontmatter. Pages are split by `---` lines.
/// A line that starts a slide: `---` a new section, `--` a slide below it. Page N is the Nth slide in source order.
fn is_break(l: &str) -> bool { matches!(l.trim_end(), "---" | "--") }

pub fn page_at(doc: &str, pos: usize) -> Option<usize> {
    if is_html(doc) { let n = html_pages(doc).iter().filter(|&&s| s <= pos).count(); return (n > 0).then_some(n) }
    let body = doc.strip_prefix("---\n").and_then(|r| r.find("\n---\n").map(|i| 4 + i + 5)).unwrap_or(0);
    if pos < body { return None }
    Some(1 + doc[body..pos.min(doc.len())].lines().filter(|l| is_break(l)).count())
}

fn norm(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

/// The prompts that no entry quotes (either one inside the other, spaces collapsed).
pub fn missing(prompts: &[String], entries: &[String]) -> Vec<String> {
    let es: Vec<String> = entries.iter().map(|e| norm(e)).filter(|e| !e.is_empty()).collect();
    prompts.iter().map(|p| norm(p)).filter(|p| !p.is_empty() && !es.iter().any(|e| p.contains(e.as_str()) || e.contains(p.as_str()))).collect()
}

/// One `questions:` entry.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Q { pub ask: String, pub means: String, pub page: Option<usize>, pub status: String, pub by: String }

fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.starts_with('"') { return serde_json::from_str::<String>(v).unwrap_or_else(|_| v.trim_matches('"').to_string()) }
    if v.starts_with('\'') { return v.trim_matches('\'').replace("''", "'") }
    v.to_string()
}

/// The `questions:` entries, each with its ask, means, page and status.
pub fn questions(doc: &str) -> Vec<Q> {
    if is_html(doc) {
        return html_lists(doc)["questions"].as_array().into_iter().flatten().map(|q| Q {
            ask: q.as_str().or(q["ask"].as_str()).unwrap_or("").trim().to_string(),
            means: q["means"].as_str().unwrap_or("").to_string(),
            page: q["page"].as_u64().map(|p| p as usize).or_else(|| q["page"].as_str()?.trim().parse().ok()),
            status: q["status"].as_str().unwrap_or("open").to_string(),
            by: q["by"].as_str().unwrap_or("").to_string(),
        }).filter(|q| !q.ask.is_empty()).collect();
    }
    let doc = doc.replace("\r\n", "\n");
    let Some(rest) = doc.strip_prefix("---\n") else { return vec![] };
    let fm = &rest[..rest.find("\n---").unwrap_or(rest.len())];
    let (mut inside, mut out) = (false, Vec::<Q>::new());
    for l in fm.lines() {
        if !l.starts_with([' ', '\t', '-']) { inside = l.starts_with("questions:"); continue }
        if !inside { continue }
        let t = l.trim_start();
        let t = match t.strip_prefix("- ") { Some(r) => { out.push(Q::default()); r } None => t };
        let Some(q) = out.last_mut() else { continue };
        let Some((k, v)) = t.split_once(':') else { continue };
        let v = unquote(v.split(" #").next().unwrap_or(""));
        match k.trim() { "ask" => q.ask = v, "means" => q.means = v, "page" => q.page = v.parse().ok(), "status" => q.status = v, "by" => q.by = v, _ => {} }
    }
    out.into_iter().filter(|q| !q.ask.is_empty()).collect()
}

/// Page `p`'s text (cover = 1).
pub fn page_text(doc: &str, p: usize) -> String {
    if is_html(doc) {
        let starts = html_pages(doc);
        let Some(&a) = starts.get(p.wrapping_sub(1)) else { return String::new() };
        let end = starts.get(p).copied().or_else(|| doc[a..].find("</section>").map(|i| a + i)).unwrap_or(doc.len());
        let tags = fancy_regex::Regex::new(r"(?s)<[^>]*>").ok();
        let text = tags.map_or(doc[a..end].to_string(), |re| re.replace_all(&doc[a..end], " ").into_owned());
        return norm(&text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\""));
    }
    let body = doc.strip_prefix("---\n").and_then(|r| r.find("\n---\n").map(|i| 4 + i + 5)).unwrap_or(0);
    let (mut n, mut out) = (1, vec![]);
    for l in doc[body.min(doc.len())..].lines() { if is_break(l) { n += 1; continue } if n == p { out.push(l) } }
    out.join("\n")
}

/// The verdict per question of one checker's reply, in the order asked; a quote that is not on the page makes it "not".
pub fn verdicts(reply: &str, qs: &[Q], page: &str) -> Vec<(String, String)> {
    let json = reply.find('{').zip(reply.rfind('}')).and_then(|(a, b)| serde_json::from_str::<Value>(&reply[a..=b]).ok()).unwrap_or(Value::Null);
    let vs = json["verdicts"].as_array().cloned().unwrap_or_default();
    let body = norm(page);
    qs.iter().enumerate().map(|(i, q)| {
        let v = vs.iter().find(|v| v["ask"] == q.ask.as_str()).or(vs.get(i)).cloned().unwrap_or(Value::Null);
        let (verdict, quote) = (v["verdict"].as_str().unwrap_or("not").to_string(), v["quote"].as_str().unwrap_or("").to_string());
        let found = !quote.trim().is_empty() && body.contains(&norm(&quote));
        if verdict != "not" && !found { ("not".into(), String::new()) } else { (verdict, quote) }
    }).collect()
}

/// Two of three decide; one checker alone when it found every question answered.
pub fn vote(runs: &[Vec<(String, String)>]) -> Vec<(String, String)> {
    let n = runs.first().map_or(0, Vec::len);
    (0..n).map(|i| {
        let all: Vec<&(String, String)> = runs.iter().filter_map(|r| r.get(i)).collect();
        let count = |v: &str| all.iter().filter(|x| x.0 == v).count();
        let v = if runs.len() == 1 { all[0].0.clone() } else if count("answered") >= 2 { "answered".into() } else if count("not") >= 2 { "not".into() } else { "partly".into() };
        let quote = all.iter().find(|x| x.0 == v && !x.1.is_empty()).map(|x| x.1.clone()).unwrap_or_default();
        (v, quote)
    }).collect()
}

/// The checker: `claude -p` on one page, no tools and no user settings, from a folder outside the vault so the vault's
/// hooks and CLAUDE.md stay out. Haiku by choice: on 36 verdicts (2026-12-24) it missed 3 (sonnet 1) and passed no unanswered question; about 5 s a page. None when claude cannot run.
fn claude_check(system: &str, prompt: &str, cwd: &Path) -> Option<String> {
    let out = std::process::Command::new("claude")
        .args(["-p", "--model", "haiku", "--system-prompt", system, "--tools", "", "--strict-mcp-config", "--disable-slash-commands",
               "--no-session-persistence", "--setting-sources", "project", "--output-format", "json", prompt])
        .current_dir(cwd).env_remove("CLAUDE_PROJECT_DIR").stdin(std::process::Stdio::null()).output().ok()?;
    serde_json::from_slice::<Value>(&out.stdout).ok()?["result"].as_str().map(str::to_string)
}

type Checker<'a> = &'a (dyn Fn(&str) -> Option<String> + Sync);

/// The verdicts on one page's questions; None when the checker cannot run. The checker gets the user's own words only
/// (the ask and the two messages before it), never `means`: that is the writer's wording and can shrink the question.
fn judge(text: &str, on: &[Q], said: &[String], ask: Checker) -> Option<Vec<(String, String)>> {
    let list: String = on.iter().enumerate().map(|(i, q)| {
        let a = norm(&q.ask);
        let at = said.iter().position(|p| { let p = norm(p); !p.is_empty() && (p.contains(&a) || a.contains(&p)) });
        let before = at.map_or(String::new(), |n| said[n.saturating_sub(2)..n].iter().map(|p| short(&norm(p))).collect::<Vec<_>>().join(" / "));
        format!("{}. ask: {}{}\n", i + 1, q.ask, if before.is_empty() { before } else { format!(" | the user said just before: {before}") })
    }).collect();
    let prompt = format!("Page:\n{text}\n\nQuestions:\n{list}");
    let mut runs = vec![verdicts(&ask(&prompt)?, on, text)];
    if runs[0].iter().any(|v| v.0 != "answered") {
        let more: Vec<Option<String>> = std::thread::scope(|sc| { let hs: Vec<_> = (0..2).map(|_| sc.spawn(|| ask(&prompt))).collect(); hs.into_iter().map(|h| h.join().ok().flatten()).collect() });
        runs.extend(more.into_iter().flatten().map(|r| verdicts(&r, on, text)));
    }
    Some(vote(&runs))
}

/// Where the i-th `questions:` entry sits in the deck.
fn entry_span(doc: &str, i: usize) -> Option<(usize, usize)> {
    let (start, end) = if is_html(doc) {
        let a = doc.find("id=\"slide-questions\"")?;
        (a, a + doc[a..].find("</script>")?)
    } else { (0, 4 + doc.get(4..)?.find("\n---")?) };
    let entry = fancy_regex::Regex::new(if is_html(doc) { r#""ask"\s*:"# } else { r#"(?m)^\s*-\s*ask:"# }).ok()?;
    let at: Vec<usize> = entry.find_iter(&doc[start..end]).flatten().map(|m| start + m.start()).collect();
    Some((*at.get(i)?, at.get(i + 1).copied().unwrap_or(end)))
}

/// The deck with the i-th `questions:` entry's `answered` set back to `open`.
fn reopen(doc: &str, i: usize) -> Option<String> {
    let (a, b) = entry_span(doc, i)?;
    let status = fancy_regex::Regex::new(r#"(status["']?\s*:\s*["']?)answered"#).ok()?;
    let c = status.captures(&doc[a..b]).ok()??;
    let (from, to) = (a + c.get(1)?.end(), a + c.get(0)?.end());
    Some(format!("{}open{}", &doc[..from], &doc[to..]))
}

/// The user's own ticks in a deck: ask to status.
fn user_ticks(doc: &str) -> serde_json::Map<String, Value> {
    questions(doc).into_iter().filter(|q| q.by == "user").map(|q| (q.ask, json!(q.status))).collect()
}

/// The deck with the i-th `questions:` entry at `status`, marked as the user's.
fn set_tick(doc: &str, i: usize, status: &str) -> Option<String> {
    let (a, b) = entry_span(doc, i)?;
    let html = is_html(doc);
    let re = |h: &str, m: &str| fancy_regex::Regex::new(if html { h } else { m }).ok();
    let entry = re(r#",\s*"by"\s*:\s*"[^"]*""#, r"\n[ \t]+by:[^\r\n]*")?.replace_all(&doc[a..b], "").into_owned();
    let status_re = re(r#""status"\s*:\s*"[^"]*""#, r"(?m)^([ \t]+)status:[^\r\n]*")?;
    let c = status_re.captures(&entry).ok()??;
    let m = c.get(0)?;
    let new = if html { format!(r#""status": "{status}", "by": "user""#) } else { let pad = c.get(1)?.as_str(); format!("{pad}status: {status}\n{pad}by: user") };
    Some(format!("{}{}{new}{}{}", &doc[..a], &entry[..m.start()], &entry[m.end()..], &doc[b..]))
}

/// Puts back every user tick the tool call just run changed or unmarked (one whose question is gone stays gone).
/// Returns one line per question put back.
fn keep_ticks(st: &mut Value, fp: &str) -> Vec<String> {
    let Some(was) = st["ticks"].as_object_mut().and_then(|t| t.remove(fp)) else { return vec![] };
    let Some(doc) = read_text(Path::new(fp)) else { return vec![] };
    let (mut new, mut lines) = (doc.clone(), vec![]);
    for (i, q) in questions(&doc).iter().enumerate() {
        let Some(s) = was[&q.ask].as_str() else { continue };
        if q.by == "user" && q.status == s { continue }
        let Some(d) = set_tick(&new, i, s) else { continue };
        new = d;
        lines.push(format!("- {} page {} 「{}」: {s}", basename(fp), q.page.unwrap_or(0), short(&q.ask)));
    }
    if new != doc && std::fs::write(fp, new).is_err() { lines.clear() }
    lines
}

/// Whether a tool call on these slides writes the user's mark itself: more marks after it than before.
fn forges(input: &Value, slides: &[String]) -> bool {
    let Ok(re) = fancy_regex::Regex::new(r#"\bby["'\\]*\s*:\s*["'\\]*user\b"#) else { return false };
    let n = |s: &str| re.find_iter(s).flatten().count();
    let of = |v: &Value| n(v.as_str().unwrap_or(""));
    let ti = &input["tool_input"];
    if input["tool_name"] == "Bash" { return of(&ti["command"]) > 0 }
    if ti["content"].is_string() { return of(&ti["content"]) > slides.first().and_then(|f| read_text(Path::new(f))).map_or(0, |d| n(&d)) }
    std::iter::once(ti).chain(ti["edits"].as_array().into_iter().flatten()).any(|e| of(&e["new_string"]) > of(&e["old_string"]))
}

/// `answered` is the writer's own claim: every such question is checked by a checker that did not write the page, and one
/// that fails goes back to `open` in the deck. The verdict stands until the page changes, so re-marking it does nothing.
/// Returns one line per question reopened.
fn answer_checks(st: &mut Value, fp: &str, said: &[String], ask: Checker) -> Vec<String> {
    use std::hash::{Hash, Hasher};
    let Some(doc) = read_text(Path::new(fp)) else { return vec![] };
    let qs = questions(&doc);
    let key = |q: &Q| { let mut h = std::collections::hash_map::DefaultHasher::new(); (q.page.map(|p| page_text(&doc.replace("\r\n", "\n"), p)), &q.ask).hash(&mut h); format!("{:x}", h.finish()) };
    let claimed: Vec<(usize, &Q)> = qs.iter().enumerate().filter(|(_, q)| q.status == "answered" && q.by != "user" && q.page.is_some()).collect();
    let mut pages: Vec<usize> = claimed.iter().filter(|(_, q)| st["decks"][fp]["verdict"][key(q)].is_null()).filter_map(|(_, q)| q.page).collect();
    pages.sort(); pages.dedup();
    let judged: Vec<(Vec<Q>, Option<Vec<(String, String)>>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = pages.iter().map(|&p| {
            let on: Vec<Q> = claimed.iter().filter(|(_, q)| q.page == Some(p)).map(|(_, q)| (*q).clone()).collect();
            let text = page_text(&doc.replace("\r\n", "\n"), p);
            sc.spawn(move || { let v = judge(&text, &on, said, ask); (on, v) })
        }).collect();
        hs.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    for (on, v) in judged {
        for (q, (v, _)) in on.iter().zip(v.unwrap_or_default()) { st["decks"][fp]["verdict"][key(q)] = json!(v) }
    }
    let (mut new, mut lines) = (doc.clone(), vec![]);
    for (i, q) in claimed {
        let v = st["decks"][fp]["verdict"][key(q)].as_str().unwrap_or("answered").to_string();
        if v == "answered" { continue }
        let Some(d) = reopen(&new, i) else { continue };
        new = d;
        lines.push(format!("- {} page {} 「{}」: {v}", basename(fp), q.page.unwrap_or(0), short(&q.ask)));
    }
    if new != doc && std::fs::write(fp, new).is_err() { lines.clear() }
    lines
}

/// The final check of every page left with all its questions final and not yet checked as it now reads.
fn final_checks(doc: &str, st: &mut Value, fp: &str, t: &Value, said: &[String], ask: Checker) -> String {
    use std::hash::{Hash, Hasher};
    let qs = questions(doc);
    let mut pages: Vec<usize> = qs.iter().filter_map(|q| q.page).collect();
    pages.sort(); pages.dedup();
    let mut lines = vec![];
    for p in pages {
        let on: Vec<Q> = qs.iter().filter(|q| q.page == Some(p) && q.by != "user").cloned().collect();
        if on.is_empty() || !on.iter().all(|q| q.status == "final") { continue }
        let text = page_text(doc, p);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (&text, on.iter().map(|q| &q.ask).collect::<Vec<_>>()).hash(&mut h);
        let key = format!("{:x}", h.finish());
        if st["decks"][fp]["checked"][p.to_string()] == key.as_str() { continue }
        let Some(judged) = judge(&text, &on, said, ask) else { lines.push(fill(&super::text(t, "check_failed"), &[("page", &p.to_string())])); continue };
        for (q, (v, quote)) in on.iter().zip(judged) {
            lines.push(format!("- page {p} 「{}」: {v}{}", q.ask, if quote.is_empty() { String::new() } else { format!(" (\"{}\")", short(&quote)) }));
        }
        st["decks"][fp]["checked"][p.to_string()] = json!(key);
    }
    if lines.is_empty() { String::new() } else { fill(&super::text(t, "verdicts"), &[("file", basename(fp)), ("list", &lines.join("\n"))]) }
}

fn short(s: &str) -> String { let c: String = s.chars().take(80).collect(); if c.len() < s.len() { c + "…" } else { c } }

pub fn handle(input: &Value, dir: &Path) -> Out {
    let t = texts("slide_questions", EMBEDDED);
    let system = text(&t, "check_system");
    let cwd = dir.to_path_buf();
    handle_with(input, dir, &move |prompt: &str| { let _ = std::fs::create_dir_all(&cwd); claude_check(&system, prompt, &cwd) })
}

pub fn handle_with(input: &Value, dir: &Path, ask: Checker) -> Out {
    let Some(s) = sid(input) else { return Out::quiet() };
    let t = texts("slide_questions", EMBEDDED);
    match input["hook_event_name"].as_str().unwrap_or("") {
        "UserPromptSubmit" => {
            let p = input["prompt"].as_str().unwrap_or("");
            if p.trim().is_empty() || NOT_THE_USER.iter().any(|n| p.trim_start().starts_with(n)) || std::fs::create_dir_all(dir).is_err() { return Out::quiet() }
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("{s}.log"))) { let _ = writeln!(f, "{}", dumps_str(p)); }
            Out::quiet()
        }
        "PreToolUse" => {
            // reading is fine (after a compaction Claude reads the log back); only writes are refused
            let ti = input["tool_input"].to_string();
            let writes = match input["tool_name"].as_str().unwrap_or("") {
                "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => true,
                "Bash" => fancy_regex::Regex::new(r"\b(rm|mv|cp|tee|truncate|dd|python3?|perl|ruby|node)\b|>|\bsed\b[^|;&]*\s-i").map(|r| r.is_match(&ti).unwrap_or(true)).unwrap_or(true),
                _ => false,
            };
            if !writes { return Out::quiet() }
            let reason = if ti.contains(FOLDER) { text(&t, "deny") } else {
                let fp = input["tool_input"]["file_path"].as_str().unwrap_or("");
                let slides = if input["tool_name"] == "Bash" {
                    bash_slides(input["tool_input"]["command"].as_str().unwrap_or(""), Path::new(input["cwd"].as_str().unwrap_or(".")))
                } else if basename(fp).ends_with("_Slide.md") || basename(fp).ends_with("_Slide.html") { vec![fp.to_string()] } else { vec![] };
                if slides.is_empty() { return Out::quiet() }
                if !forges(input, &slides) {
                    let mut st = state(dir, &s);
                    for f in &slides { st["ticks"][f] = json!(read_text(Path::new(f)).map(|d| user_ticks(&d)).unwrap_or_default()) }
                    let _ = std::fs::create_dir_all(dir);
                    save(dir, &s, &st);
                    return Out::quiet()
                }
                text(&t, "forged")
            };
            Out { stdout: format!("{}\n", json!({ "hookSpecificOutput": { "hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason } })), ..Out::quiet() }
        }
        "PostToolUse" if input["tool_name"] == "Bash" => {
            let cwd = PathBuf::from(input["cwd"].as_str().unwrap_or("."));
            let log = dir.join(format!("{s}.log"));
            let mut fps = bash_slides(input["tool_input"]["command"].as_str().unwrap_or(""), &cwd);
            fps.retain(|f| changed_since_prompt(f, &log));
            if fps.is_empty() { return Out::quiet() }
            let mut st = state(dir, &s);
            let mut reports = vec![];
            for fp in &fps {
                let kept = keep_ticks(&mut st, fp);
                if !kept.is_empty() { reports.push(fill(&text(&t, "kept"), &[("list", &kept.join("\n"))])) }
                let Some(doc) = read_text(Path::new(fp)).map(|d| d.replace("\r\n", "\n")) else { continue };
                touch(&mut st, fp, prompts(dir, &s).len());
                let r = final_checks(&doc, &mut st, fp, &t, &prompts(dir, &s), ask);
                if !r.is_empty() { reports.push(r) }
            }
            let _ = std::fs::create_dir_all(dir);
            save(dir, &s, &st);
            if reports.is_empty() { Out::quiet() } else { Out { stdout: context_json("PostToolUse", &reports.join("\n\n"), ""), ..Out::quiet() } }
        }
        "PostToolUse" => {
            let ti = &input["tool_input"];
            let fp = ti["file_path"].as_str().unwrap_or("");
            if !(basename(fp).ends_with("_Slide.md") || basename(fp).ends_with("_Slide.html")) { return Out::quiet() }
            let mut st = state(dir, &s);
            let kept = keep_ticks(&mut st, fp);
            let Some(doc) = read_text(Path::new(fp)).map(|d| d.replace("\r\n", "\n")) else { return Out::quiet() };
            touch(&mut st, fp, prompts(dir, &s).len());
            // where the edit landed: the line Claude Code reports in its patch, else the first place the new text appears
            let line = input["tool_response"]["structuredPatch"].as_array().and_then(|h| h.first()?["newStart"].as_u64());
            let new = ti["new_string"].as_str().or_else(|| ti["edits"].as_array()?.last()?["new_string"].as_str()).filter(|n| !n.trim().is_empty());
            let pos = match line {
                Some(n) => Some(doc.split_inclusive('\n').take(n.saturating_sub(1) as usize).map(str::len).sum::<usize>()),
                None => new.and_then(|n| doc.find(n)),
            };
            let page = pos.and_then(|i| page_at(&doc, i));
            let mut out = Out::quiet();
            if let Some(p) = page {
                let d = &mut st["decks"][fp];
                if let Some(prev) = d["page"].as_u64().filter(|&q| q != p as u64) {
                    let asked = d["asked"].as_array().is_some_and(|a| a.iter().any(|x| x.as_u64() == Some(prev)));
                    if !asked {
                        if let Some(a) = d["asked"].as_array_mut() { a.push(json!(prev)) }
                        out.stdout = context_json("PostToolUse", &fill(&text(&t, "nudge"), &[("page", &prev.to_string()), ("file", basename(fp))]), "");
                    }
                }
                d["page"] = json!(p);
            }
            let mut report = final_checks(&doc, &mut st, fp, &t, &prompts(dir, &s), ask);
            if !kept.is_empty() { report = format!("{}\n\n{report}", fill(&text(&t, "kept"), &[("list", &kept.join("\n"))])).trim_end().to_string() }
            if !report.is_empty() {
                let before = serde_json::from_str::<Value>(&out.stdout).ok().and_then(|v| v["hookSpecificOutput"]["additionalContext"].as_str().map(str::to_string));
                let ctx = before.map_or(report.clone(), |b| format!("{b}\n\n{report}"));
                out.stdout = context_json("PostToolUse", &ctx, "");
            }
            let _ = std::fs::create_dir_all(dir);
            save(dir, &s, &st);
            out
        }
        "Stop" => {
            let mut st = state(dir, &s);
            let Some(decks) = st["decks"].as_object().cloned() else { return Out::quiet() };
            let all = prompts(dir, &s);
            let (mut lines, mut look) = (vec![], vec![]);
            let mut reopened = vec![];
            for (fp, d) in decks.iter().filter(|(_, d)| d["dirty"] == true) {
                reopened.extend(answer_checks(&mut st, fp, &all, ask));
                let Some(doc) = read_text(Path::new(fp)) else { continue };
                let es = entries(&doc);
                let worked = |i: usize| d["worked"].as_array().is_some_and(|w| w.contains(&json!(i)));
                let shown = d["shown"].as_u64().unwrap_or(0) as usize;
                for (i, p) in all.iter().enumerate().skip(d["from"].as_u64().unwrap_or(0) as usize) {
                    if !worked(i) && i < shown { continue }
                    for m in missing(std::slice::from_ref(p), &es) {
                        if worked(i) { &mut lines } else { &mut look }.push(format!("- {}: 「{}」", basename(fp), short(&m)))
                    }
                }
                st["decks"][fp]["shown"] = json!(all.len());
            }
            let key = lines.join("\n");
            // already blocked for exactly these and Claude is answering that block: let the turn end instead of looping
            // reopened questions are announced once; a turn that is already answering a block is not blocked for them again
            if input["stop_hook_active"] == true { reopened.clear() }
            if (lines.is_empty() && look.is_empty() && reopened.is_empty()) || (input["stop_hook_active"] == true && look.is_empty() && st["blocked"] == key.as_str()) {
                st["blocked"] = json!("");
                for fp in decks.keys() { st["decks"][fp]["dirty"] = json!(false) }
                save(dir, &s, &st);
                return Out::quiet()
            }
            st["blocked"] = json!(key);
            save(dir, &s, &st);
            let part = |k: &str, l: &[String]| if l.is_empty() { None } else { Some(fill(&text(&t, k), &[("list", &l.join("\n"))])) };
            let reason = [part("reopened", &reopened), part("stop", &lines), part("look", &look)].into_iter().flatten().collect::<Vec<_>>().join("\n\n");
            Out { stdout: format!("{}\n", json!({ "decision": "block", "reason": reason })), ..Out::quiet() }
        }
        _ => Out::quiet(),
    }
}

pub fn run(stdin: &[u8]) -> Out {
    let Ok(input) = serde_json::from_slice::<Value>(stdin) else { return Out::quiet() };
    handle(&input, &std::env::temp_dir().join(FOLDER))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("slideq-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn ev(kind: &str, extra: Value) -> Value {
        let mut v = json!({ "session_id": "s1", "hook_event_name": kind });
        for (k, x) in extra.as_object().unwrap() { v[k] = x.clone() }
        v
    }
    const DECK: &str = "---\nbg: x\nquestions:\n  - ask: \"那 B 呢\"\n    means: \"B 的步速和 A 比如何？\"\n    page: 2\n    status: open\nexcluded:\n  - '幫我把字放大'\n---\n# cover\n---\n## page two\nB is slower\n---\n## page three\n";

    #[test]
    fn reads_the_frontmatter() {
        assert_eq!(entries(DECK), vec!["那 B 呢", "幫我把字放大"]);
        assert!(entries("---\nquestions: []\nexcluded: []\n---\n").is_empty());
        assert!(entries("no frontmatter").is_empty());
    }

    #[test]
    fn pages() {
        assert_eq!(page_at(DECK, DECK.find("bg:").unwrap()), None, "frontmatter is no page");
        assert_eq!(page_at(DECK, DECK.find("# cover").unwrap()), Some(1));
        assert_eq!(page_at(DECK, DECK.find("B is slower").unwrap()), Some(2));
        assert_eq!(page_at(DECK, DECK.find("page three").unwrap()), Some(3));
        // a vertical slide is a page too, as the MOST deck numbers them
        let v = "---\nbg: x\n---\n# one\n---\n# two\n--\n# two below\n---\n# four\n";
        assert_eq!(page_at(v, v.find("two below").unwrap()), Some(3));
        assert_eq!(page_at(v, v.find("four").unwrap()), Some(4));
        assert_eq!(page_text(v, 3), "# two below");
    }

    #[test]
    fn coverage() {
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(missing(&p(&["那 B 呢？"]), &p(&["那 B 呢"])).is_empty(), "the ask is part of the prompt");
        assert_eq!(missing(&p(&["圖二怎麼讀", "  "]), &p(&["那 B 呢"])), vec!["圖二怎麼讀"]);
    }

    /// Cold case: a fresh state folder, a deck tied to the session, one prompt never listed: the turn is blocked.
    #[test]
    fn stop_blocks_a_missing_question_cold() {
        let dir = tmp("cold");
        let deck = dir.join("Demo_Slide.md");
        std::fs::write(&deck, DECK).unwrap();
        let fp = deck.to_string_lossy().to_string();
        for p in ["那 B 呢", "幫我把字放大", "圖二的單位是什麼"] { handle(&ev("UserPromptSubmit", json!({ "prompt": p })), &dir); }
        // tied on the turn of the first prompt: the three prompts above it all count
        let mut st = json!({ "decks": {} }); st["decks"][&fp] = json!({ "from": 0, "page": null, "asked": [], "dirty": true, "worked": [0, 1, 2] }); save(&dir, "s1", &st);
        let out = handle(&ev("Stop", json!({})), &dir);
        assert!(out.stdout.contains("\"decision\":\"block\""), "{}", out.stdout);
        assert!(out.stdout.contains("圖二的單位是什麼") && !out.stdout.contains("幫我把字放大"));
        // the same block again while Claude answers it: let the turn end
        assert_eq!(handle(&ev("Stop", json!({ "stop_hook_active": true })), &dir), Out::quiet());
        // listed now: nothing to say
        std::fs::write(&deck, DECK.replace("excluded:\n", "excluded:\n  - \"圖二的單位是什麼\"\n")).unwrap();
        assert_eq!(handle(&ev("Stop", json!({})), &dir), Out::quiet());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn asks_once_when_a_page_is_left() {
        let dir = tmp("nudge");
        let deck = dir.join("Demo_Slide.md");
        std::fs::write(&deck, DECK).unwrap();
        let fp = deck.to_string_lossy().to_string();
        let edit = |s: &str| handle(&ev("PostToolUse", json!({ "tool_name": "Edit", "tool_input": { "file_path": fp, "new_string": s } })), &dir);
        assert_eq!(edit("B is slower"), Out::quiet(), "first page seen");
        assert_eq!(edit("bg: x"), Out::quiet(), "frontmatter edits are no page change");
        let o = edit("## page three");
        assert!(o.stdout.contains("additionalContext") && o.stdout.contains('2'), "{}", o.stdout);
        // the patch's line wins over a text search: line 11 is the cover, so this is page 1 though "B" is on page 2
        let by_line = handle(&ev("PostToolUse", json!({ "tool_name": "Edit", "tool_input": { "file_path": fp, "new_string": "B" }, "tool_response": { "structuredPatch": [{ "newStart": 11 }] } })), &dir);
        assert!(by_line.stdout.contains("page 3"), "{}", by_line.stdout);
        assert!(edit("## page three").stdout.contains("page 1"), "the cover left");
        assert_eq!(edit("B is slower"), Out::quiet(), "page 3 already asked");
        assert_eq!(edit("## page three"), Out::quiet(), "page 2 already asked");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_is_locked() {
        let dir = tmp("lock");
        let o = handle(&ev("PreToolUse", json!({ "tool_name": "Bash", "tool_input": { "command": format!("rm /tmp/{FOLDER}/s1.log") } })), &dir);
        assert!(o.stdout.contains("\"permissionDecision\":\"deny\""));
        assert_eq!(handle(&ev("PreToolUse", json!({ "tool_name": "Bash", "tool_input": { "command": "ls" } })), &dir), Out::quiet());
        assert_eq!(handle(&ev("PreToolUse", json!({ "tool_name": "Bash", "tool_input": { "command": format!("tail -5 /tmp/{FOLDER}/s1.log") } })), &dir), Out::quiet(), "reading is allowed");
        assert_eq!(handle(&ev("PreToolUse", json!({ "tool_name": "Read", "tool_input": { "file_path": format!("/tmp/{FOLDER}/s1.log") } })), &dir), Out::quiet());
        assert!(handle(&ev("PreToolUse", json!({ "tool_name": "Write", "tool_input": { "file_path": format!("/tmp/{FOLDER}/s1.log") } })), &dir).stdout.contains("deny"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    const FINAL: &str = "---\nquestions:\n  - ask: \"那 B 呢\"\n    means: \"B 和 A 比如何？\"\n    page: 2\n    status: final\n  - ask: \"為什麼慢\"\n    page: 2\n    status: final  # checked\nexcluded: []\n---\n# cover\n---\n## two\nB 比 A 慢 22%。\n---\n## three\n";

    #[test]
    fn reads_questions_and_pages() {
        let qs = questions(FINAL);
        assert_eq!(qs.len(), 2);
        assert_eq!((qs[1].ask.as_str(), qs[1].page, qs[1].status.as_str()), ("為什麼慢", Some(2), "final"));
        assert_eq!(page_text(FINAL, 2), "## two\nB 比 A 慢 22%。");
    }

    #[test]
    fn a_quote_not_on_the_page_is_no_answer() {
        let qs = questions(FINAL);
        let v = verdicts(r#"```json {"verdicts":[{"ask":"那 B 呢","verdict":"answered","quote":"B 比 A 慢 22%。"},{"ask":"為什麼慢","verdict":"answered","quote":"made up"}]} ```"#, &qs, &page_text(FINAL, 2));
        assert_eq!(v[0].0, "answered");
        assert_eq!(v[1].0, "not");
        assert_eq!(verdicts("garbage", &qs, "")[0].0, "not");
    }

    #[test]
    fn two_of_three_decide() {
        let r = |v: &str| vec![(v.to_string(), String::new())];
        assert_eq!(vote(&[r("partly")])[0].0, "partly", "one run alone stands");
        assert_eq!(vote(&[r("not"), r("answered"), r("answered")])[0].0, "answered");
        assert_eq!(vote(&[r("not"), r("not"), r("answered")])[0].0, "not");
        assert_eq!(vote(&[r("not"), r("partly"), r("answered")])[0].0, "partly");
    }

    #[test]
    fn checks_a_final_page_once_and_votes_on_doubt() {
        let dir = tmp("final");
        let deck = dir.join("Demo_Slide.md");
        std::fs::write(&deck, FINAL).unwrap();
        let fp = deck.to_string_lossy().to_string();
        let calls = std::sync::atomic::AtomicUsize::new(0);
        let fake = |_: &str| { calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst); Some(r#"{"verdicts":[{"verdict":"answered","quote":"B 比 A 慢 22%。"},{"verdict":"not","quote":""}]}"#.to_string()) };
        let e = ev("PostToolUse", json!({ "tool_name": "Edit", "tool_input": { "file_path": fp, "new_string": "status: final" } }));
        let o = handle_with(&e, &dir, &fake);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3, "one doubt: two more runs");
        let ctx = serde_json::from_str::<Value>(&o.stdout).unwrap()["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string();
        assert!(ctx.contains("為什麼慢」: not") && ctx.contains("那 B 呢」: answered"), "{ctx}");
        assert_eq!(handle_with(&e, &dir, &fake), Out::quiet(), "checked as it reads: not again");
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
        std::fs::write(&deck, FINAL.replace("22%", "25%")).unwrap();
        let _ = handle_with(&e, &dir, &fake);
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 6, "page changed: checked again, and the old quote is gone so all three vote");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_slide_written_from_bash_is_tied_cold() {
        let dir = tmp("bash");
        let vault = dir.join("vault");
        std::fs::create_dir_all(vault.join("Proposals/sub")).unwrap();
        std::fs::write(vault.join("Proposals/sub/Demo_Slide.md"), "---\nbg: x\n---\n# cover\n").unwrap();
        let cwd = vault.to_string_lossy().to_string();
        let bash = |c: &str| handle(&ev("PostToolUse", json!({ "tool_name": "Bash", "cwd": cwd, "tool_input": { "command": c } })), &dir);
        handle(&ev("UserPromptSubmit", json!({ "prompt": "監督式學習跟RL不相衝突？" })), &dir);
        // reading a slide ties nothing
        bash("grep -n ENN Proposals/sub/Demo_Slide.md");
        assert_eq!(handle(&ev("Stop", json!({})), &dir), Out::quiet(), "a read does not tie the deck");
        // the MOST session's shape: a variable for the name and a cd into a folder, written by python
        bash("cd \"Proposals/sub\" && F=Demo_Slide.md && python3 - <<'E'\nopen(F,'a').write('x')\nE");
        let o = handle(&ev("Stop", json!({})), &dir);
        assert!(o.stdout.contains("\"decision\":\"block\"") && o.stdout.contains("Demo_Slide.md"), "{}", o.stdout);
        // found by name under the session's folder when the path cannot be read off the command
        assert_eq!(bash_slides("D=x; cd \"$D\" && sed -i s/a/b/ Demo_Slide.md", &vault).len(), 1);
        assert!(bash_slides("cat Demo_Slide.md", &vault).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Cold case: after one slide turn the session works on other things; those turns are left alone, and the next edit of
    /// the deck shows their prompts once.
    #[test]
    fn other_work_is_not_held_to_the_slide_cold() {
        let dir = tmp("scope");
        let deck = dir.join("Demo_Slide.md");
        std::fs::write(&deck, DECK).unwrap();
        let fp = deck.to_string_lossy().to_string();
        let say = |p: &str| handle(&ev("UserPromptSubmit", json!({ "prompt": p })), &dir);
        let edit = || handle(&ev("PostToolUse", json!({ "tool_name": "Edit", "tool_input": { "file_path": fp, "new_string": "B is slower" } })), &dir);
        let stop = |active: bool| handle(&ev("Stop", json!({ "stop_hook_active": active })), &dir);
        say("那 B 呢"); edit();
        assert_eq!(stop(false), Out::quiet());
        say("把疊圖上傳到 Drive");
        assert_eq!(stop(false), Out::quiet(), "a turn that did not write the deck");
        say("圖二的單位是什麼");
        assert_eq!(stop(false), Out::quiet());
        say("<task-notification> <task-id>b1</task-id>");
        assert_eq!(prompts(&dir, "s1").len(), 3, "Claude Code's own notice is not the user's");
        // back on the deck: this turn's prompt must be listed, the ones in between are shown for a look
        say("標題改短"); edit();
        let o = stop(false).stdout;
        let (must, look) = o.split_once("other work").expect("both parts");
        assert!(must.contains("標題改短") && !must.contains("Drive"), "{o}");
        assert!(look.contains("把疊圖上傳到 Drive") && look.contains("圖二的單位是什麼"), "{o}");
        // the deck now lists this turn's prompt; the shown ones need no entry and never come back
        std::fs::write(&deck, DECK.replace("excluded:\n", "excluded:\n  - \"標題改短\"\n")).unwrap(); edit();
        assert_eq!(stop(true), Out::quiet());
        say("標題改短"); edit();
        assert_eq!(stop(false), Out::quiet());
        // an ignored block is not raised again by unrelated turns, only by the next edit
        say("換個底色"); edit();
        assert!(stop(false).stdout.contains("換個底色"));
        assert_eq!(stop(true), Out::quiet());
        say("查一下 GPU");
        assert_eq!(stop(false), Out::quiet());
        say("標題改短"); edit();
        assert!(stop(false).stdout.contains("換個底色"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reading_a_slide_with_a_redirect_ties_nothing_cold() {
        let dir = tmp("read");
        let deck = dir.join("Demo_Slide.md");
        std::fs::write(&deck, DECK).unwrap();
        std::fs::File::options().write(true).open(&deck).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        let bash = |c: &str| handle(&ev("PostToolUse", json!({ "tool_name": "Bash", "cwd": dir.to_string_lossy(), "tool_input": { "command": c } })), &dir);
        handle(&ev("UserPromptSubmit", json!({ "prompt": "查一下數字" })), &dir);
        bash("grep -n B Demo_Slide.md 2>/dev/null");
        assert_eq!(handle(&ev("Stop", json!({})), &dir), Out::quiet());
        std::fs::write(&deck, DECK).unwrap();
        bash("python3 fix.py Demo_Slide.md");
        assert!(handle(&ev("Stop", json!({})), &dir).stdout.contains("block"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_html_slide_cold() {
        let doc = "<!doctype html><html><head><!-- page N = the Nth <section class=\"slide\"> -->\n<script type=\"application/json\" id=\"slide-questions\">\n{\"questions\": [{\"ask\": \"為什麼慢\", \"means\": \"B 為什麼比 A 慢\", \"page\": 2, \"status\": \"final\"}], \"excluded\": [\"字放大\"]}\n</script></head><body>\n<section class=\"slide cover\" id=\"c\"><h1>cover</h1></section>\n  <section class=\"slide\" id=\"b\" data-sub>\n<h2>two</h2><p>B 比 A 慢 22%。</p>\n</section>\n<script>// <section class=\"slide\"></script>\n</body></html>";
        assert_eq!(entries(doc), vec!["為什麼慢", "字放大"]);
        let qs = questions(doc);
        assert_eq!((qs[0].page, qs[0].status.as_str(), qs[0].means.as_str()), (Some(2), "final", "B 為什麼比 A 慢"));
        assert_eq!(page_at(doc, doc.find("B 比 A").unwrap()), Some(2));
        assert_eq!(page_at(doc, doc.find("slide-questions").unwrap()), None, "the head is no page");
        assert_eq!(page_text(doc, 2), "two B 比 A 慢 22%。");
        // Stop holds an html slide to the user's words like a Markdown one
        let dir = tmp("html");
        let deck = dir.join("Demo_Slide.html");
        std::fs::write(&deck, doc).unwrap();
        let fp = deck.to_string_lossy().to_string();
        for p in ["為什麼慢", "圖二的單位是什麼"] { handle(&ev("UserPromptSubmit", json!({ "prompt": p })), &dir); }
        let mut st = json!({ "decks": {} }); st["decks"][&fp] = json!({ "from": 0, "page": null, "asked": [], "dirty": true, "worked": [0, 1, 2] }); save(&dir, "s1", &st);
        let o = handle(&ev("Stop", json!({})), &dir);
        assert!(o.stdout.contains("圖二的單位是什麼") && !o.stdout.contains("為什麼慢"), "{}", o.stdout);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_writer_does_not_grade_itself_cold() {
        let dir = tmp("grade");
        let md = dir.join("Demo_Slide.md");
        let html = dir.join("Demo_Slide.html");
        let md_doc = "---\nquestions:\n  - ask: \"為什麼慢\"\n    means: \"SECRET\"\n    page: 1\n    status: answered\nexcluded: []\n---\n# 很慢\n";
        let html_doc = "<!doctype html><script type=\"application/json\" id=\"slide-questions\">\n{\"questions\": [{\"ask\": \"為什麼慢\", \"means\": \"$R_{pos}$\", \"page\": 1, \"status\": \"answered\"}], \"excluded\": []}\n</script>\n<section class=\"slide\">很慢</section>";
        for (f, doc) in [(&md, md_doc), (&html, html_doc)] {
            std::fs::write(f, doc).unwrap();
            let fp = f.to_string_lossy().to_string();
            let calls = std::sync::atomic::AtomicUsize::new(0);
            let fake = |p: &str| { assert!(!p.contains("SECRET") && !p.contains("R_{pos}"), "means reached the checker"); calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst); Some(r#"{"verdicts":[{"verdict":"not","quote":""}]}"#.to_string()) };
            let mut st = json!({ "decks": {} }); st["decks"][&fp] = json!({ "from": 0, "asked": [], "dirty": true, "worked": [] }); save(&dir, "s1", &st);
            let stop = |active: bool| handle_with(&ev("Stop", json!({ "stop_hook_active": active })), &dir, &fake);
            let o = stop(false);
            assert!(o.stdout.contains("\"decision\":\"block\"") && o.stdout.contains("為什麼慢"), "{}", o.stdout);
            assert_eq!(std::fs::read_to_string(f).unwrap(), doc.replace("status: answered", "status: open").replace("\"answered\"", "\"open\""));
            // marked answered again with the page unchanged: reopened without asking the checker, and no second block
            std::fs::write(f, doc).unwrap();
            assert_eq!(stop(true), Out::quiet());
            assert!(std::fs::read_to_string(f).unwrap().contains("open"));
            assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 3);
            let _ = std::fs::remove_file(dir.join("s1.json"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Cold case: a tick made by the user is graded by nobody, survives a call that undoes it, and cannot be written by Claude.
    #[test]
    fn the_users_tick_stays_cold() {
        let dir = tmp("ticks");
        let md = "---\nquestions:\n  - ask: \"為什麼慢\"\n    page: 1\n    status: answered\n    by: user\n  - ask: \"多慢\"\n    page: 1\n    status: final\n    by: user\n---\n# 很慢\n";
        let html = "<!doctype html><script type=\"application/json\" id=\"slide-questions\">\n{\"questions\": [{\"ask\": \"為什麼慢\", \"page\": 1, \"status\": \"answered\", \"by\": \"user\"}, {\"ask\": \"多慢\", \"page\": 1, \"status\": \"final\", \"by\": \"user\"}], \"excluded\": []}\n</script>\n<section class=\"slide\">很慢</section>";
        let none = |_: &str| -> Option<String> { panic!("the user's tick went to the checker") };
        let unmark = |d: &str, n: usize| d.replacen("\n    by: user", "", n).replacen(", \"by\": \"user\"", "", n);
        for (name, doc) in [("Demo_Slide.md", md), ("Demo_Slide.html", html)] {
            let f = dir.join(name);
            let fp = f.to_string_lossy().to_string();
            let read = || std::fs::read_to_string(&f).unwrap();
            let call = |k: &str, tool: &str, ti: Value| handle_with(&ev(k, json!({ "tool_name": tool, "cwd": dir.to_string_lossy(), "tool_input": ti })), &dir, &none);
            // status changed, mark dropped, both: the deck comes back exactly as it was
            for bad in [doc.replace("answered", "open").replace("final", "open"), unmark(doc, 2), unmark(&doc.replace("final", "open"), 2)] {
                for (tool, ti) in [("Edit", json!({ "file_path": fp, "old_string": "x", "new_string": "很慢" })), ("Bash", json!({ "command": format!("python3 fix.py {name}") }))] {
                    std::fs::write(&f, doc).unwrap();
                    assert_eq!(call("PreToolUse", tool, ti.clone()), Out::quiet());
                    std::fs::write(&f, &bad).unwrap();
                    let o = call("PostToolUse", tool, ti.clone());
                    assert_eq!(read(), doc, "{tool}");
                    let said = serde_json::from_str::<Value>(&o.stdout).unwrap()["hookSpecificOutput"]["additionalContext"].as_str().unwrap().to_string();
                    assert!(said.contains("「多慢」: final"), "{said}");
                }
            }
            assert_eq!(handle_with(&ev("Stop", json!({})), &dir, &none), Out::quiet());
            assert_eq!(read(), doc);
            // the user unticks between two of Claude's calls: that stands
            let open = unmark(&doc.replace("answered", "open"), 1);
            std::fs::write(&f, &open).unwrap();
            let ti = json!({ "file_path": fp, "old_string": "x", "new_string": "很慢" });
            call("PreToolUse", "Edit", ti.clone()); call("PostToolUse", "Edit", ti);
            assert_eq!(read(), open);
            // Claude writing the mark itself
            let denied = |tool: &str, ti: Value| call("PreToolUse", tool, ti).stdout.contains("deny");
            assert!(denied("Edit", json!({ "file_path": fp, "old_string": "status: open", "new_string": "status: answered\n    by: user" })));
            assert!(denied("Write", json!({ "file_path": fp, "content": doc })));
            assert!(denied("Bash", json!({ "command": format!("python3 -c '{{\"by\": \"user\"}}' {name}") })));
            assert!(!denied("Write", json!({ "file_path": fp, "content": open })), "keeping a mark that is there");
            assert!(!denied("Edit", json!({ "file_path": "/x/notes.md", "old_string": "", "new_string": "by: user" })), "not a slide");
            let _ = std::fs::remove_file(dir.join("s1.json"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn never_fails() {
        assert_eq!(run(b"not json"), Out::quiet());
        assert_eq!(handle(&json!({ "hook_event_name": "Stop" }), &tmp("none")), Out::quiet(), "no session id");
    }
}
