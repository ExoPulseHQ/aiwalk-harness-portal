//! vault_lint: the vault's writing rules checked on a .md file, a port of the vault's scripts/vault_lint.py and
//! scripts/vault_lint_hook.py (rule ids, messages and levels are the Python's).
//!
//! `hook vault_lint` (PostToolUse on Edit/Write/MultiEdit) tells Claude about the lines the edit changed, never blocks.
//! `vault lint [--changed] [--strict] [--primary] <file>...` prints `path:line: RULE message` for people and skills.
//!
//! "Changed" is against the last commit of the repo that owns the file (most vault folders are submodules): a hit on
//! a line counts when that line differs; a hit on the whole file counts when the last commit did not have it already.

use super::{project_dir, pycompat::{basename, context_json, py_re, py_strip, read_text}, Out};
use fancy_regex::Regex;
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// (id, error or only a warning, judged on the whole file or on its own line)
const RULES: &[(&str, bool, bool)] = &[
    ("L0", true, false),     // the file cannot be read
    ("L1", true, false),     // em dash, middle dot
    ("L2", true, false),     // banned filler
    ("L3", false, false),    // padding structure
    ("L4", true, false),     // a technical term translated
    ("L5", true, true),      // no signature, or a name the Skill tree does not know
    ("L6", true, true),      // length budget; under the minimum only warns
    ("L7", true, false),     // a link to a non-.md file without its extension
    ("L8", false, false),    // a link that resolves to nothing
    ("L9", true, false),     // primary log: joined Navigation rows, Summary & Control links
    ("L10", true, true),     // a Summary without parent_log
    // Summary skeleton (Cowork Guide §Summary 的骨架)
    ("SK1", false, false),   // a ## heading that is not a question
    ("SK2", false, false),   // a correction appended instead of the text rewritten
    ("SK4", true, true),     // no main figure right under the star line (required since 2027-01-01)
    ("SK5", false, false),   // logistics (paths, hashes, IPs, run status) outside the data section
    ("SK6", false, false),   // a prose paragraph over 100 CJK characters in a question section
];

fn rule(id: &str) -> (bool, bool) { RULES.iter().find(|r| r.0 == id).map(|r| (r.1, r.2)).expect("a rule in RULES") }

#[derive(Debug, Clone, PartialEq)]
struct Hit { line: usize, id: &'static str, msg: String, error: bool }

/// min CJK characters, min lines, max CJK characters, max lines
const SUMMARY: (usize, usize, usize, usize) = (1500, 80, 2500, 150);
const SUB: (usize, usize, usize, usize) = (500, 30, 1500, 80);

const NON_MD: &[&str] = &["png", "jpg", "jpeg", "gif", "svg", "pdf", "pptx", "docx", "xlsx", "html", "canvas", "base", "mp4", "webp", "csv", "json", "py", "txt", "potx", "mp3", "m4a", "vtt"];

macro_rules! re { ($($name:ident = $p:expr;)*) => { $(static $name: LazyLock<Regex> = LazyLock::new(|| py_re($p));)* } }
re! {
    INLINE = r"`[^`\n]*`";
    FENCE = r"^\s*(```|~~~)";
    L1 = "——|·";
    L2 = "目前|基本上|大致上|的工作";
    // 基於 before a branch or a commit is not padding
    L3 = r"進行了|對.{1,8}進行|基於(?!\s*`?(?:origin/|upstream/)?(?:main|master|HEAD|v\d+(?:main|dev)|[\w.-]+/[\w./-]+|[0-9a-f]{7,40})\b)|透過.{1,10}來|的情況下|使得";
    L4 = "續訓|暖啟動|指紋|對偶變數|亂數流|重播種";
    LINK = r"!?\[\[([^\]\n]+?)\]\]";
    TIER_SUB = r#"(?m)^tier\s*:\s*["']?sub\b"#;
    PARENT = r"(?m)^parent_log\s*:\s*\S";
    PLAIN_TYPE = r#"(?m)^summary_type\s*:\s*["']?(reference|operation)\b"#;
    SIGNED = r"^\s*開發者\s*Developer\s*[：:]\s*(.+?)[\s。.]*$";
    AND = r"[、,，/;；]|\s+and\s+";
    PAREN = r"[（(].*?[）)]";
    // sections that are not questions, and the ones where logistics belong
    FIXED_SEC = "走過的路|待辦|資料與腳本|程式與資料|檔案位置|資料位置|Files|Related|Control Table|參考文獻|References|來源|怎麼做";
    LOGI_SEC = "資料與腳本|程式與資料|檔案位置|資料位置|Files|Related|來源|怎麼做";
    QUESTION = r"[？?]\s*$";
    // an appended correction (in a callout, in bold, as a label), not a sentence that mentions the word
    SK2 = r"^\s*>.*(?:更正|補遺|勘誤|作廢)|\*\*[^*\n]*(?:更正|補遺|勘誤|作廢)|(?:更正|補遺|勘誤)\s*[：:）)]|\d{1,2}/\d{1,2}\s*又";
    SK5 = r"~/[\w.-]|/home/\w|/media/\w|\b(?:\d{1,3}\.){3}\d{1,3}\b|\b(?=[0-9a-f]*\d)(?=[0-9a-f]*[a-f])[0-9a-f]{7,40}\b|跑中|排隊中|PGID|job id";
    URL = r"https?://\S+";
    NOT_PROSE = r"^\s*([-*+>|!<#]|\d+\.)";
    FIGURE = r"(?m)^> \*\*★[^\n]*\n(?:>[^\n]*\n)*\s*(?:!\[|```mermaid)";
    NAV = r"^#\s+目錄\s*Navigation Index";
}

fn has(re: &Regex, s: &str) -> bool { re.is_match(s).unwrap_or(false) }
fn first<'a>(re: &Regex, s: &'a str) -> Option<fancy_regex::Match<'a>> { re.find(s).ok().flatten() }
fn cjk(s: &str) -> usize { s.chars().filter(|c| ('\u{4e00}'..='\u{9fff}').contains(c)).count() }

/// The vault's file names and paths, walked once and only when a file has a link to check.
struct Vault { root: PathBuf, index: OnceCell<(Vec<String>, HashSet<String>, Vec<String>)>, names: Option<HashSet<String>> }

impl Vault {
    fn new(root: &Path) -> Vault {
        let names = crate::vaultcheck::read_json(&root.join("System/skill_tree.json")).and_then(|j| {
            Some(j["people"].as_object()?.values().filter_map(|p| p["names"].as_array()).flatten().filter_map(|n| n.as_str().map(String::from)).collect())
        });
        Vault { root: root.to_path_buf(), index: OnceCell::new(), names }
    }

    /// names in walk order, the same as a set, and every path with `/`
    fn index(&self) -> &(Vec<String>, HashSet<String>, Vec<String>) {
        self.index.get_or_init(|| {
            let (mut names, mut rels) = (vec![], vec![]);
            walk(&self.root, "", &mut names, &mut rels);
            let set = names.iter().cloned().collect();
            (names, set, rels)
        })
    }

    fn exists(&self, n: &str) -> bool {
        let (_, set, rels) = self.index();
        if !n.contains('/') { return set.contains(n) }
        let tail = format!("/{n}");
        rels.iter().any(|r| r == n || r.ends_with(&tail))
    }
}

/// A folder's files, then its folders; .git and node_modules are left out and a link to a folder is not followed.
fn walk(dir: &Path, rel: &str, names: &mut Vec<String>, rels: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut dirs = vec![];
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n == ".git" { continue }
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() { if n != "node_modules" { dirs.push(n) } continue }
        if t.is_symlink() && e.path().is_dir() { continue }
        rels.push(format!("{rel}{n}"));
        names.push(n);
    }
    for d in dirs { walk(&dir.join(&d), &format!("{rel}{d}/"), names, rels) }
}

/// A line with its inline code blanked (None in the frontmatter and in fenced code), and whether it is fenced code.
type Prepared = (Option<String>, bool);

fn blank_code(l: &str) -> String {
    INLINE.replace_all(l, |c: &fancy_regex::Captures<str>| " ".repeat(c[0].chars().count())).into_owned()
}

/// Every line prepared, and the number of lines the frontmatter takes.
fn prepare(lines: &[&str]) -> (Vec<Prepared>, usize) {
    let fm_end = if py_strip(lines[0]) == "---" { lines.iter().skip(1).position(|l| py_strip(l) == "---").map_or(0, |i| i + 2) } else { 0 };
    let mut fenced = false;
    let out = lines.iter().enumerate().map(|(i, l)| {
        if has(&FENCE, l) { fenced = !fenced; return (None, true) }
        if fenced { return (None, true) }
        ((i >= fm_end).then(|| blank_code(l)), false)
    }).collect();
    (out, fm_end)
}

/// Every hit in `text`, the file called `base`; `primary` checks it as a primary log whatever its name.
fn lint(base: &str, text: &str, vault: &Vault, primary: bool) -> Vec<Hit> {
    let mut hits = vec![];
    let mut add = |line: usize, id: &'static str, msg: String| hits.push(Hit { line, id, error: rule(id).0 && !msg.starts_with("(warn)"), msg });
    let lines: Vec<&str> = text.split('\n').collect();
    let (prep, fm_end) = prepare(&lines);

    for (i, (masked, _)) in prep.iter().enumerate() {
        let Some(m) = masked else { continue };
        for (id, re, msg) in [("L1", &L1, "em dash / middle dot: use 。：（）、"), ("L2", &L2, "banned filler"),
                              ("L3", &L3, "(warn) padding structure, check wording"), ("L4", &L4, "translated technical term: keep English")] {
            for f in re.find_iter(m).flatten() { add(i + 1, id, format!("{msg}: 「{}」", f.as_str())) }
        }
    }
    for (i, (_, fenced)) in prep.iter().enumerate() {
        if *fenced || !lines[i].contains("[[") { continue }
        let line = blank_code(lines[i]);
        for c in LINK.captures_iter(line.as_str()).flatten() {
            let t = py_strip(c[1].split(['|', '#', '^']).next().unwrap_or("")).replace('\\', "");
            if t.is_empty() { continue }
            let name = t.rsplit('/').next().unwrap_or("");
            let ext = name.trim_start_matches('.').rsplit_once('.').map_or(String::new(), |(_, e)| e.to_lowercase());
            if vault.exists(&t) || vault.exists(name) { continue }
            if !NON_MD.contains(&ext.as_str()) {
                if vault.exists(&format!("{t}.md")) || vault.exists(&format!("{name}.md")) { continue }
                let dot = format!("{name}.");
                if let Some(f) = vault.index().0.iter().find(|n| n.starts_with(&dot) && !n.ends_with(".md")) {
                    add(i + 1, "L7", format!("non-.md target needs extension: [[{t}]] -> {f}"));
                    continue;
                }
            }
            add(i + 1, "L8", format!("(warn) link target not found: [[{t}]]"));
        }
    }

    let summary = base.ends_with("_Summary.md");
    let fm = if fm_end > 0 { lines[1..fm_end - 1].join("\n") } else { String::new() };
    if summary || has(&TIER_SUB, &fm) {
        let (kind, (min_c, min_l, max_c, max_l)) = if summary { ("Summary", SUMMARY) } else { ("sub topic", SUB) };
        let (c, l) = (cjk(text), lines.len() - usize::from(lines.last() == Some(&"")));
        if c > max_c { add(1, "L6", format!("{kind} CJK chars {c} > {max_c}")) }
        if l > max_l { add(1, "L6", format!("{kind} lines {l} > {max_l}")) }
        if c < min_c { add(1, "L6", format!("(warn) {kind} CJK chars {c} < {min_c}")) }
        if l < min_l { add(1, "L6", format!("(warn) {kind} lines {l} < {min_l}")) }
    }
    if summary {
        if !has(&PARENT, &fm) { add(1, "L10", "Summary frontmatter lacks parent_log".into()) }
        let (at, last) = lines.iter().enumerate().rev().find(|(_, l)| !py_strip(l).is_empty()).map_or((1, ""), |(i, l)| (i + 1, *l));
        match SIGNED.captures(last).ok().flatten() {
            None => add(at, "L5", "Summary must end with 「開發者 Developer：<name>」".into()),
            Some(c) => if let Some(known) = &vault.names {
                for n in AND.split(&c[1]).flatten() {
                    let n = PAREN.replace_all(n, "");
                    let n = py_strip(&n);
                    if !n.is_empty() && !known.contains(n) { add(at, "L5", format!("name not in skill_tree names: 「{n}」")) }
                }
            }
        }
        skeleton(&lines, &prep, fm_end, &fm, &mut add);
    }
    if primary || (base.starts_with('_') && base.ends_with(".md")) {
        let mut nav = false;
        for (i, l) in lines.iter().enumerate() {
            if has(&NAV, l) { nav = true; continue }
            if l.starts_with("# ") { nav = false }
            if nav && l.contains("|| 20") { add(i + 1, "L9", "Navigation Index rows joined (`|| 20`)".into()) }
            let links = l.matches("[[").count();
            if l.contains("**Summary & Control**") && !prep[i].1 && links != 1 {
                add(i + 1, "L9", format!("Summary & Control line has {links} wikilinks, need exactly 1"));
            }
        }
    }
    hits.sort_by_key(|h| (h.line, h.id));
    hits
}

/// The SK rules. Reference and operation Summaries keep tables, steps and paths in the body (Guide: summary_type).
fn skeleton(lines: &[&str], prep: &[Prepared], fm_end: usize, fm: &str, add: &mut impl FnMut(usize, &'static str, String)) {
    let explains = !has(&PLAIN_TYPE, fm);
    let mut sec = "";
    for (i, l) in lines.iter().enumerate().skip(fm_end) {
        if prep[i].1 { continue }
        if let Some(h) = l.strip_prefix("## ") {
            sec = py_strip(h);
            if explains && !has(&FIXED_SEC, sec) && !has(&QUESTION, sec) {
                add(i + 1, "SK1", "(warn) heading is not a question: explanatory Summaries use the developer's question".into());
            }
            continue;
        }
        if !sec.contains("走過的路") {
            if let Some(m) = first(&SK2, prep[i].0.as_deref().unwrap_or("")) {
                let c: Vec<char> = m.as_str().chars().collect();
                let end: String = c[c.len().saturating_sub(20)..].iter().collect();
                add(i + 1, "SK2", format!("(warn) correction/addendum trace, rewrite the heading and first sentence instead: 「{end}」"));
            }
        }
        if !explains || sec.is_empty() { continue }
        let body = URL.replace_all(l, " ");
        if !has(&LOGI_SEC, sec) {
            if let Some(m) = first(&SK5, &body) {
                let near: String = body[m.start()..].chars().take(30).collect();
                add(i + 1, "SK5", format!("(warn) logistics in the body, move to 資料與腳本: 「{}」", near.split_whitespace().next().unwrap_or("")));
            }
        }
        if !has(&FIXED_SEC, sec) && !has(&NOT_PROSE, l) && cjk(&body) > 100 {
            add(i + 1, "SK6", "(warn) paragraph over 100 characters: after the answer, write the steps and evidence as bullets or a > callout".into());
        }
    }
    if !has(&FIGURE, &lines[fm_end..].join("\n")) {
        add(1, "SK4", "no main figure right under the star line (required)".into());
    }
}

/// The lines of `new` (from 1) that differ from `old`, as difflib.SequenceMatcher(autojunk=False) pairs them: the
/// longest run both have, then the same on each side of it.
fn changed_lines(old: &[&str], new: &[&str]) -> HashSet<usize> {
    let mut at: HashMap<&str, Vec<usize>> = HashMap::new();
    for (j, l) in new.iter().enumerate() { at.entry(l).or_default().push(j) }
    let mut changed: HashSet<usize> = (1..=new.len()).collect();
    let mut todo = vec![(0, old.len(), 0, new.len())];
    while let Some((a0, a1, b0, b1)) = todo.pop() {
        let (mut bi, mut bj, mut size) = (a0, b0, 0);
        let mut runs: HashMap<usize, usize> = HashMap::new();   // the run ending at new line j, for the old line before
        for (i, l) in old.iter().enumerate().take(a1).skip(a0) {
            let mut next = HashMap::new();
            for &j in at.get(l).into_iter().flatten().filter(|j| (b0..b1).contains(*j)) {
                let k = if j > b0 { runs.get(&(j - 1)).copied().unwrap_or(0) } else { 0 } + 1;
                next.insert(j, k);
                if k > size { (bi, bj, size) = (i + 1 - k, j + 1 - k, k) }
            }
            runs = next;
        }
        if size == 0 { continue }
        for j in bj..bj + size { changed.remove(&(j + 1)); }
        todo.push((a0, bi, b0, bj));
        todo.push((bi + size, a1, bj + size, b1));
    }
    changed
}

/// The file as its own repo's last commit has it; None for a file git does not have yet.
fn committed(path: &Path) -> Option<String> {
    let spec = format!("HEAD:./{}", path.file_name()?.to_string_lossy());
    let o = crate::cmd("git").arg("-C").arg(path.parent()?).args(["show", &spec]).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n").replace('\r', "\n"))
}

/// The hits in `new` that the change from `old` brought.
fn lint_change(base: &str, old: &str, new: &str, vault: &Vault, primary: bool) -> Vec<Hit> {
    let changed = changed_lines(&old.split('\n').collect::<Vec<_>>(), &new.split('\n').collect::<Vec<_>>());
    let had: HashSet<_> = lint(base, old, vault, primary).into_iter().map(|h| (h.id, h.error)).collect();
    lint(base, new, vault, primary).into_iter()
        .filter(|h| if rule(h.id).1 { !had.contains(&(h.id, h.error)) } else { changed.contains(&h.line) }).collect()
}

fn lint_file(path: &Path, vault: &Vault, primary: bool, only_changed: bool) -> Vec<Hit> {
    let Some(new) = read_text(path) else { return vec![Hit { line: 0, id: "L0", msg: "cannot read".into(), error: true }] };
    let base = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    match only_changed.then(|| committed(path)).flatten() {
        Some(old) => lint_change(&base, &old, &new, vault, primary),
        None => lint(&base, &new, vault, primary),
    }
}

/// PostToolUse: what an edit brought into a vault .md file, as context for Claude. Silent when there is nothing.
pub fn run(stdin: &[u8]) -> Out { project_dir().and_then(|root| hook(stdin, &root)).unwrap_or_else(Out::quiet) }

fn hook(stdin: &[u8], root: &Path) -> Option<Out> {
    let p: Value = serde_json::from_slice(stdin).ok()?;
    if !matches!(p["tool_name"].as_str()?, "Edit" | "Write" | "MultiEdit") { return None }
    let file = p["tool_input"]["file_path"].as_str().filter(|f| basename(f).ends_with(".md"))?;
    let file = Path::new(p["cwd"].as_str().unwrap_or("")).join(file).canonicalize().ok().filter(|f| f.is_file())?;
    let root = root.canonicalize().ok()?;
    let rel = file.strip_prefix(&root).ok()?.to_string_lossy().replace('\\', "/");
    let hits = lint_file(&file, &Vault::new(&root), false, true);
    if hits.is_empty() { return None }
    let body: Vec<String> = hits.iter().map(|h| format!("{rel}:{}: {} {}", h.line, h.id, h.msg)).collect();
    Some(Out { stdout: context_json("PostToolUse", &format!("vault lint (changed lines only):\n{}", body.join("\n")), ""), ..Out::default() })
}

/// `vault lint`: exit 1 when there is an error (with --strict, any hit).
pub fn cli(vault: &Path, a: &[String]) -> i32 {
    let (flags, files): (Vec<&String>, Vec<&String>) = a.iter().partition(|x| x.starts_with("--"));
    let on = |f: &str| flags.iter().any(|x| *x == f);
    if files.is_empty() || flags.iter().any(|f| !["--changed", "--strict", "--primary"].contains(&f.as_str())) {
        eprintln!("usage: aiwalk-setup vault lint [--changed] [--strict] [--primary] <file>...");
        return 2;
    }
    let v = Vault::new(vault);
    let mut bad = false;
    for f in files {
        for h in lint_file(&vault.join(f), &v, on("--primary"), on("--changed")) {
            println!("{f}:{}: {} {}", h.line, h.id, h.msg);
            bad |= h.error || on("--strict");
        }
    }
    i32::from(bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(names: &[&str]) -> Vault {
        let index = OnceCell::new();
        let n: Vec<String> = names.iter().map(|s| s.rsplit('/').next().unwrap().to_string()).collect();
        let _ = index.set((n.clone(), n.into_iter().collect(), names.iter().map(|s| s.to_string()).collect()));
        Vault { root: PathBuf::new(), index, names: Some(HashSet::from(["劉智翔".to_string()])) }
    }
    fn ids(h: &[Hit]) -> Vec<(usize, &str)> { h.iter().map(|h| (h.line, h.id)).collect() }

    #[test]
    fn wording() {
        let v = vault(&[]);
        let t = "---\ntitle: a——b\n---\n甲——乙\n`——` 目前\n```\n——\n```\n基於 origin/main 改\n基於這點\n續訓";
        assert_eq!(ids(&lint("a.md", t, &v, false)), [(4, "L1"), (5, "L2"), (10, "L3"), (11, "L4")]);
        assert!(!lint("a.md", "基於這點", &v, false)[0].error);
    }

    #[test]
    fn links() {
        let v = vault(&["A/Note_Summary.md", "B/Deck_Slide.html", "B/pic.png"]);
        let t = "[[Note_Summary#x|y]] [[A/Note_Summary]] ![[pic.png]] [[Deck_Slide.html\\|d]]\n[[Deck_Slide]]\n[[none]] `[[code]]`\n[[gone.png]]";
        let h = lint("a.md", t, &v, false);
        assert_eq!(ids(&h), [(2, "L7"), (3, "L8"), (4, "L8")]);
        assert_eq!(h[0].msg, "non-.md target needs extension: [[Deck_Slide]] -> Deck_Slide.html");
    }

    #[test]
    fn summary() {
        let v = vault(&[]);
        let long = "字".repeat(101);
        let t = format!("---\nparent_log: x\n---\n# T\n## 做法\n{long}\n**12/20 更正** 在 ~/work\n## 待辦\n{long}\n開發者 Developer：劉智翔、某人（A）");
        let h = lint("X_Summary.md", &t, &v, false);
        assert_eq!(ids(&h), [(1, "L6"), (1, "L6"), (1, "SK4"), (5, "SK1"), (6, "SK6"), (7, "SK2"), (7, "SK5"), (10, "L5")]);
        assert!(h.iter().all(|h| h.error == matches!(h.id, "L5" | "SK4")));
        let t = t.replace("parent_log: x", "summary_type: reference");
        assert_eq!(ids(&lint("X_Summary.md", &t, &v, false)), [(1, "L10"), (1, "L6"), (1, "L6"), (1, "SK4"), (7, "SK2"), (10, "L5")]);
        let sk4 = |body: &str| lint("X_Summary.md", body, &v, false).iter().any(|h| h.id == "SK4" && h.error);
        assert!(!sk4("# T\n> **★ 結論**：甲\n> 乙\n\n![[a.png]]") && !sk4("> **★ 結論**\n```mermaid\n```"));
        assert!(sk4("> **★ 結論**\n\n甲\n\n![[a.png]]"), "the figure is not right under the star line");
        assert!(lint("X_Summary.md", &format!("---\nparent_log: x\n---\n{}", "字".repeat(2501)), &v, false).iter().any(|h| h.id == "L6" && h.error));
    }

    #[test]
    fn primary_log() {
        let v = vault(&["a.md", "b.md"]);
        let t = "# 目錄 Navigation Index\n| 2026 || 2026 |\n# 2026/12/20 x\n| 2026 || 2026 |\n- **Summary & Control**: [[a]] [[b]]\n- **Summary & Control**: [[a]]";
        assert_eq!(ids(&lint("_Log.md", t, &v, false)), [(2, "L9"), (5, "L9")]);
        assert!(lint("Log.md", t, &v, false).is_empty());
    }

    #[test]
    fn only_what_changed() {
        let v = vault(&[]);
        assert_eq!(ids(&lint_change("a.md", "目前\n甲\n乙", "新\n目前\n甲\n目前丙\n乙", &v, false)), [(4, "L2")]);
        // no parent_log and no signature before and after: not this change's doing
        assert_eq!(ids(&lint_change("X_Summary.md", "甲", "甲\n乙——", &v, false)), [(2, "L1")]);
        let c = |a: &str, b: &str| { let mut v: Vec<_> = changed_lines(&a.split('\n').collect::<Vec<_>>(), &b.split('\n').collect::<Vec<_>>()).into_iter().collect(); v.sort(); v };
        assert_eq!(c("a\nb\nc\nd", "b\nc\nx\nd\na"), [3, 5]);
        assert!(c("a\na\nb", "a\nb").is_empty());
    }

    #[test]
    fn the_hook_reads_the_file_it_was_told_about() {
        let d = std::env::temp_dir().join(format!("vault-lint-{}", std::process::id()));
        std::fs::create_dir_all(d.join("System")).unwrap();
        std::fs::write(d.join("System/n.md"), "甲——乙").unwrap();
        std::fs::write(d.join("ok.md"), "甲").unwrap();
        let ask = |tool: &str, f: &str| hook(serde_json::json!({"tool_name": tool, "cwd": d, "tool_input": {"file_path": f}}).to_string().as_bytes(), &d);
        let v: Value = serde_json::from_str(&ask("Edit", "System/n.md").unwrap().stdout).unwrap();
        assert_eq!(v["hookSpecificOutput"]["additionalContext"], "vault lint (changed lines only):\nSystem/n.md:1: L1 em dash / middle dot: use 。：（）、: 「——」");
        assert!(ask("Edit", "ok.md").is_none() && ask("Read", "System/n.md").is_none() && ask("Edit", "none.md").is_none());
        assert!(hook(b"not json", &d).is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
