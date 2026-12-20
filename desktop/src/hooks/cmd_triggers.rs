//! Which commands really commit, merge or push: a small shell reader for `git_discipline_reminder`, so that words
//! inside `git log --grep commit`, `echo git push`, a heredoc body or a quoted argument no longer fire the reminder
//! (39% of 424 recorded fires were such false ones). It splits a command line into segments at `; & | ( )` and
//! newlines, drops heredoc bodies, and looks at the command word of each segment: leading `VAR=x` words and shell
//! keywords are skipped, `ssh host "..."` and `sh -c "..."` are followed into the quoted string, `git -C p` /
//! `git -c k=v` / `git $VAR` options are skipped. Only these fire: git commit|merge|push (and the history rewrites
//! rebase, cherry-pick, revert, am), `exo code commit|push|finish|pull`, and `vault ship`.
//!
//! A port of the Python reference that replayed on recorded sessions with no missed real trigger. Two differences:
//! a newline is a segment break (the reference's shlex took it as plain whitespace), and a heredoc fed to
//! ssh/sh/bash keeps its body, since that body is the script that runs.

/// What a command line would run, among the things the reminder is about.
#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub struct Triggers {
    pub push: bool,
    pub merge: bool,
    pub commit: bool,
    /// rebase, cherry-pick, revert, am: no reminder, but the commit identity is pinned first.
    pub rewrite: bool,
    /// `exo code finish|pull`: reminder header and identity only.
    pub other: bool,
}

impl Triggers {
    pub fn any(&self) -> bool { self.push || self.merge || self.commit || self.rewrite || self.other }
    /// A reminder is due (a pure rewrite only pins the identity).
    pub fn remind(&self) -> bool { self.push || self.merge || self.commit || self.other }
    fn add(&mut self, o: Triggers) {
        self.push |= o.push; self.merge |= o.merge; self.commit |= o.commit; self.rewrite |= o.rewrite; self.other |= o.other;
    }
}

const KEYWORDS: &[&str] = &["if", "then", "else", "elif", "do", "while", "until", "!", "{", "}", "fi", "done", "time", "sudo", "env", "command", "nohup", "exec", "builtin"];
const SSH_VALUED: &[&str] = &["-o", "-i", "-p", "-l", "-F", "-J", "-L", "-R", "-D", "-b", "-c", "-E", "-e", "-I", "-m", "-O", "-S", "-W", "-w", "-B", "-Q"];
const SHELLS: &[&str] = &["sh", "bash", "zsh"];

pub fn triggers(cmd: &str) -> Triggers { scan(cmd, 0) }

fn base(w: &str) -> &str { w.rsplit('/').next().unwrap_or(w) }

fn scan(cmd: &str, depth: u8) -> Triggers {
    let mut out = Triggers::default();
    if depth > 4 { return out }
    for seg in segments(&strip_heredocs(cmd)) { out.add(segment(seg, depth)) }
    out
}

fn is_assignment(t: &str) -> bool {
    let mut c = t.chars();
    matches!(c.next(), Some(f) if f.is_ascii_alphabetic() || f == '_') && t.split_once('=').is_some_and(|(k, _)| k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
}

fn segment(mut seg: Vec<String>, depth: u8) -> Triggers {
    let mut out = Triggers::default();
    while seg.first().is_some_and(|t| is_assignment(t) || KEYWORDS.contains(&t.as_str())) { seg.remove(0); }
    let Some(first) = seg.first() else { return out };
    let mut w = base(first).to_string();
    if w == "timeout" && seg.len() > 2 { seg.drain(..2); w = base(&seg[0]).to_string(); }
    match w.as_str() {
        "git" => {
            let mut i = 1;
            while i < seg.len() && (seg[i].starts_with('-') || seg[i].starts_with('$')) {
                i += if ["-C", "-c", "--git-dir", "--work-tree", "--namespace"].contains(&seg[i].as_str()) { 2 } else { 1 };
            }
            match seg.get(i).map(String::as_str) {
                Some("push") => out.push = true,
                Some("merge") => out.merge = true,
                Some("commit") => out.commit = true,
                Some("rebase" | "cherry-pick" | "revert" | "am") => out.rewrite = true,
                _ => {}
            }
        }
        "exo" => if seg.get(1).map(String::as_str) == Some("code") {
            match seg.get(2).map(String::as_str) {
                Some("commit") => out.commit = true,
                Some("push") => out.push = true,
                Some("finish" | "pull") => out.other = true,
                _ => {}
            }
        },
        _ if SHELLS.contains(&w.as_str()) || w.ends_with("aiwalk") || w == "aiwalk-setup" => {
            let rest = &seg[1..];
            if let Some(v) = rest.iter().position(|t| t == "vault") {
                if rest.get(v + 1).map(String::as_str) == Some("ship") { out.commit = true; out.push = true; return out }
            }
            if SHELLS.contains(&w.as_str()) {
                if let Some(c) = rest.iter().position(|t| t == "-c") { if let Some(s) = rest.get(c + 1) { out.add(scan(s, depth + 1)) } }
            }
        }
        "ssh" => {
            let mut i = 1;
            while i < seg.len() {
                if SSH_VALUED.contains(&seg[i].as_str()) { i += 2 } else if seg[i].starts_with('-') { i += 1 } else { break }
            }
            if i + 1 < seg.len() { out.add(scan(&seg[i + 1..].join(" "), depth + 1)) }
        }
        _ => {}
    }
    out
}

/// The command without the bodies of heredocs, except one fed to ssh/sh/bash/zsh, which is a script that runs.
fn strip_heredocs(cmd: &str) -> String {
    let (mut out, mut tag, mut keep): (Vec<&str>, Option<String>, bool) = (vec![], None, false);
    for line in cmd.split('\n') {
        if let Some(t) = &tag {
            if line.trim() == t { tag = None; continue }
            if keep { out.push(line) }
            continue;
        }
        out.push(line);
        if let Some(i) = line.find("<<") {
            let rest = line[i + 2..].trim_start_matches('-').trim_start();
            let t: String = rest.trim_start_matches(['\'', '"']).chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            if !t.is_empty() {
                keep = line[..i].split_whitespace().any(|w| w == "ssh" || SHELLS.contains(&base(w)));
                tag = Some(t);
            }
        }
    }
    out.join("\n")
}

/// Shell words split into segments (posix quoting; `#` starts a comment at a word start). An unterminated quote falls
/// back to a plain split with quote characters removed, as the reference did.
fn segments(s: &str) -> Vec<Vec<String>> {
    tokenize(s).unwrap_or_else(|| {
        s.split([';', '&', '|', '\n', '(', ')']).map(|seg| seg.split_whitespace().map(|t| t.replace(['"', '\''], "")).collect()).collect()
    })
}

#[allow(unused_assignments)]
fn tokenize(s: &str) -> Option<Vec<Vec<String>>> {
    let mut segs: Vec<Vec<String>> = vec![vec![]];
    let (mut tok, mut live) = (String::new(), false);
    let mut it = s.chars().peekable();
    macro_rules! flush { () => { if live { segs.last_mut().unwrap().push(std::mem::take(&mut tok)); live = false } } }
    while let Some(c) = it.next() {
        match c {
            ' ' | '\t' | '\r' => flush!(),
            '\n' | ';' | '&' | '|' | '(' | ')' => { flush!(); if !segs.last().unwrap().is_empty() { segs.push(vec![]) } }
            '#' if !live => { while it.peek().is_some_and(|&n| n != '\n') { it.next(); } }
            '\\' => match it.next() { Some('\n') => {}, Some(n) => { tok.push(n); live = true } None => { tok.push('\\'); live = true } },
            '\'' => { live = true; loop { match it.next()? { '\'' => break, n => tok.push(n) } } }
            '"' => {
                live = true;
                loop {
                    match it.next()? {
                        '"' => break,
                        '\\' => match it.next()? { n @ ('"' | '\\' | '$' | '`') => tok.push(n), '\n' => {}, n => { tok.push('\\'); tok.push(n) } },
                        n => tok.push(n),
                    }
                }
            }
            n => { tok.push(n); live = true }
        }
    }
    flush!();
    Some(segs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn false_fires_are_gone() {
        for c in ["echo git commit", "git log --grep commit", "cat <<EOF\nnote: run git push later\nEOF", "grep \"git push\" f",
                  "git status && git diff", "git fetch origin", "python3 -c \"import os; os.system('git push')\"",
                  "printf \"git merge\\n\" > f", "ssh ntk@dragon \"cd ~/x; git status\"", "git log | grep merge", "legit pushy", "git commit-tree x"] {
            assert!(!triggers(c).any(), "{c}");
        }
    }

    #[test]
    fn real_triggers_fire() {
        assert!(triggers("git commit -m x").commit);
        assert!(triggers("ssh ntk@ox \"git -C ~/x push\"").push);
        assert!(triggers("git -c user.name=a commit -m x").commit);
        assert!(triggers("cd x && git merge --no-ff b").merge);
        assert!(triggers("for b in a; do git merge $b; done").merge);
        assert!(triggers("echo done; git push origin main").push);
        assert!(triggers("git $G -C $d push").push);
        assert!(triggers("GIT_X=1 sudo git push").push);
        assert!(triggers("git status\ngit push").push, "a newline separates commands");
        let msg = "git commit -m \"$(cat <<'EOF'\nmsg git push\nEOF\n)\"";
        assert!(triggers(msg).commit && !triggers(msg).push);
        assert!(triggers("sh -c \"git push\"").push && triggers("bash -c 'cd r && git commit -am x'").commit);
        assert!(triggers("ssh tiger bash <<'EOF'\ncd r\ngit push\nEOF").push, "a script fed to a remote shell runs");
        assert!(!triggers("python3 - <<'EOF'\nimport os; os.system('git push')\nEOF").any());
        assert!(triggers("git rebase main").rewrite && !triggers("git rebase main").remind());
        let _ = triggers("git commit -m 'unterminated");   // falls back, never panics
    }

    #[test]
    fn exo_and_ship() {
        assert!(triggers("~/.local/bin/exo code push w").push);
        assert!(triggers("exo code commit w --name a --email b -m x f").commit);
        assert!(triggers("ssh ntk@ox \"exo code pull ~/ExoPulse\"").other);
        assert!(triggers("exo code finish w").other);
        let s = triggers("sh scripts/aiwalk vault ship -m m p");
        assert!(s.commit && s.push);
        assert!(triggers("sh \"$CLAUDE_PROJECT_DIR/scripts/aiwalk\" vault ship -m m").push);
        assert!(!triggers("exo code status").any() && !triggers("exo code diff w").any() && !triggers("sh scripts/aiwalk vault check-author").any());
    }
}
