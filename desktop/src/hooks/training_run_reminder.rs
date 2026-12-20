//! `.claude/hooks/training_run_reminder.py`: before a Bash call that runs an ExoPulse training, eval or SCONE entry
//! point (locally or ssh-wrapped), a reminder of the Function Validation Protocol, naming what each canonical fixture
//! the command mentions is expected to give.
//!
//! And a gate: a training started straight over ssh on a lab machine (`python -m deprl.main` in the ssh command's own
//! text) is denied and pointed at `~/.local/bin/exo train launch`, which checks RAM and GPU memory first and runs the
//! training under a memory limit of its own (hosts/exo). EXO_RAW=1 in the command lets it through. Since 2026-11-27,
//! when horse ran out of memory with nothing checking before a launch.

use super::file_location_reminder::strip_msg;
use super::git_discipline_reminder as gd;
use super::pycompat::{context_json, fill, mask_quotes, py_re, segments};
use super::{text, texts, Out};
use serde_json::Value;

const EMBEDDED: &str = include_str!("texts/training_run_reminder.json");

/// The entry points; the reminder names the ones that matched, as written here.
const PATTERNS: [&str; 7] = [r"\bdeprl\.main\b", r"\bdeprl\.play\b", r"\beval_cli\b", r"\bsconewalk_\w+", r"\bsconestand_\w+", "opensim_unified_runner", r"\bexo\s+train\s+launch\b"];

/// Starting a training, as opposed to naming one (`pgrep -af deprl.main` is not a launch).
const LAUNCH: &str = r"(?:-m\s+deprl\.main|\bdeprl/main\.py)\b";

/// The canonical fixtures: pattern, and the texts key of what it is expected to give.
const FIXTURES: [(&str, &str); 8] = [
    ("stand_to_walk_from_scratch", "fact_stand_to_walk"),
    ("v12b_consol", "fact_v12b_consol"),
    (r"v8_kneeankle|deepmimic_v8\b", "fact_v8"),
    ("v13_emg", "fact_v13_emg"),
    ("v9a_knee3", "fact_v9a_knee3"),
    ("v15a", "fact_v15a"),
    (r"deepmimic_v7\b|v7_8p8M", "fact_v7"),
    ("_ev6_orig|moe_experiment/v6", "fact_ev6"),
];

/// Which of `pats` match `scan`, in order.
fn matching<'a>(pats: impl IntoIterator<Item = &'a str>, scan: &str) -> Vec<&'a str> {
    pats.into_iter().filter(|p| py_re(p).is_match(scan).unwrap_or(false)).collect()
}

/// A training started over ssh on a lab machine, not through `exo train launch`: (host, ssh destination as typed).
/// Only the ssh command's own text counts (its quoted remote command, or the heredoc it is fed), as in
/// git_discipline_reminder, so a local run after `ssh horse ls;` is not taken for a run on horse.
fn raw_launch(scan: &str, hosts: &[String]) -> Option<(String, String)> {
    let masked = mask_quotes(scan);
    let launch = py_re(LAUNCH);
    segments(&masked).into_iter().find_map(|(a, b)| {
        let seg = if masked[a..b].contains("<<") { &scan[a..] } else { &scan[a..b] };
        let host = gd::lab_host(seg, hosts)?;
        launch.is_match(seg).unwrap_or(false).then(|| (host.clone(), gd::dest(seg, &host)))
    })
}

/// Why this command is denied, or None.
/// `who` gives (gh login, session id) and is asked only when the command is denied (the login is a network call).
pub fn gate(cmd: &str, hosts: &[String], t: &Value, who: &dyn Fn() -> (String, String)) -> Option<String> {
    if cmd.contains("EXO_RAW=1") { return None }
    let (host, dest) = raw_launch(&strip_msg(cmd), hosts)?;
    let (by, session) = who();
    Some(fill(&text(t, "deny_raw_launch"), &[("host", &host), ("dest", &dest), ("by", &by), ("session", &session)]))
}

/// The session id as a launch command shows it: a placeholder when the input had none, never `--session --py`.
fn session_shown(session: &str) -> String { if session.is_empty() { "<session id>".to_string() } else { session.to_string() } }

/// An `exo train launch` that does not say which session started it.
fn lacks_session(cmd: &str) -> bool {
    let scan = strip_msg(cmd);
    py_re(r"\bexo\s+train\s+launch\b").is_match(&scan).unwrap_or(false) && !scan.contains("--session")
}

pub fn reminder(cmd: &str, t: &Value, who: &dyn Fn() -> (String, String)) -> Option<String> {
    let scan = strip_msg(cmd);
    let hits = matching(PATTERNS, &scan);
    if hits.is_empty() { return None }
    let fixtures = matching(FIXTURES.iter().map(|f| f.0), &scan);
    let mut lines = vec![fill(&text(t, "header"), &[("matched", &hits.join(", "))])];
    if fixtures.is_empty() {
        lines.push(text(t, "no_fixture"));
    } else {
        lines.extend(["".into(), text(t, "fixtures_heading")]);
        for (pat, key) in FIXTURES.iter().filter(|f| fixtures.contains(&f.0)) {
            lines.push(fill(&text(t, "fixture_line"), &[("pattern", pat), ("fact", &text(t, key))]));
        }
        lines.extend(["".into(), text(t, "fixtures_footer")]);
    }
    if lacks_session(cmd) {
        let (by, session) = who();
        lines.push(fill(&text(t, "no_session"), &[("by", &by), ("session", &session)]));
    }
    lines.extend(["".into(), text(t, "fixture_files"), text(t, "env_canary"), text(t, "log_path")]);
    Some(lines.join("\n"))
}

pub fn run(stdin: &[u8]) -> Out {
    let Ok(Value::Object(data)) = serde_json::from_slice::<Value>(stdin) else { return Out::quiet() };
    let Some(cmd) = data.get("tool_input").and_then(|t| t.get("command")).and_then(Value::as_str).filter(|c| !c.is_empty()) else { return Out::quiet() };
    let t = texts("training_run_reminder", EMBEDDED);
    let session = data.get("session_id").and_then(Value::as_str).unwrap_or_default().to_string();
    // Claude does not know its own session id, so the text carries it; an input without one gets a visible placeholder
    let who = || (gd::login_or_user(), session_shown(&session));
    if let Some(why) = gate(cmd, &gd::machines(), &t, &who) {
        return Out { stdout: exo_core::root_guard::deny_json(&why) + "\n", ..Out::quiet() };
    }
    match reminder(cmd, &t, &who) {
        Some(r) => Out { stdout: context_json("PreToolUse", &r, ""), ..Out::quiet() },
        None => Out::quiet(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Value { serde_json::from_str(EMBEDDED).unwrap() }
    fn who0() -> (String, String) { ("sean".to_string(), "sid1".to_string()) }

    #[test]
    fn entry_points() {
        assert_eq!(matching(PATTERNS, "ssh dragon 'python -m deprl.main x.yaml; python -m deprl.play'"), [PATTERNS[0], PATTERNS[1]]);
        assert_eq!(matching(PATTERNS, "sconewalk_h0918 eval_cli opensim_unified_runner.py"), [PATTERNS[2], PATTERNS[3], PATTERNS[5]]);
        assert!(matching(PATTERNS, "mydeprl.main_x deprl.mainx my_eval_cli sconewalk_ scene").is_empty());
        assert!(reminder(r#"git commit -m "run deprl.main""#, &t(), &who0).is_none());
    }

    #[test]
    fn fixtures_in_order() {
        let r = reminder("python -m deprl.play v15a/deepmimic_v8 stand_to_walk_from_scratch", &t(), &who0).unwrap();
        let (a, b, c) = (r.find("`stand_to").unwrap(), r.find("`v8_knee").unwrap(), r.find("`v15a`").unwrap());
        assert!(a < b && b < c, "{r}");
        assert!(!reminder("deprl.main deepmimic_v8x", &t(), &who0).unwrap().contains("v8_kneeankle"));
    }

    #[test]
    fn raw_launch_on_a_lab_machine_is_denied() {
        let hosts: Vec<String> = ["dragon", "horse", "tiger"].map(String::from).to_vec();
        let who = || ("sean".to_string(), "sid1".to_string());
        let g = |c: &str| gate(c, &hosts, &t(), &who);
        let why = g("ssh ntk@horse 'cd ~/Askesis && nohup ~/env/bin/python -m deprl.main c.yaml > l.log 2>&1 &'").unwrap();
        assert!(why.contains("exo train launch") && why.contains("ntk@horse"), "{why}");
        assert!(why.contains("--by sean --session sid1"), "{why}");
        assert!(g("ssh horse bash <<'EOF'\ncd ~/Askesis\npython -m deprl.main c.yaml\nEOF").is_some());
        assert!(g("sh scripts/aiwalk ssh tiger 'python deprl/main.py c.yaml'").is_some());
        // through exo, with EXO_RAW, locally, only naming it, or on another machine than the ssh: let through
        assert!(g("ssh horse '~/.local/bin/exo train launch c.yaml l.log --py ~/env/bin/python'").is_none());
        assert!(g("ssh horse 'EXO_RAW=1 python -m deprl.main c.yaml'").is_none());
        assert!(g("cd ~/Askesis && python -m deprl.main c.yaml").is_none());
        assert!(g("ssh horse 'pgrep -af deprl.main; tail log'").is_none());
        assert!(g("ssh horse ls; python -m deprl.main c.yaml").is_none());
        assert!(g("ssh ox 'python -m deprl.main c.yaml'").is_none());
        assert!(g(r#"git commit -m "ssh horse python -m deprl.main""#).is_none());
        // the launch still gets the fixture reminder
        assert!(reminder("ssh horse '~/.local/bin/exo train launch c.yaml l.log'", &t(), &who0).is_some());
        assert!(reminder("ssh horse '~/.local/bin/exo train launch c.yaml l.log'", &t(), &who0).unwrap().contains("--session"));
        assert!(!reminder("ssh horse 'exo train launch c.yaml l.log --by a --session b'", &t(), &who0).unwrap().contains("沒帶"));
        let r = reminder("ssh horse 'exo train launch c.yaml l.log'", &t(), &who0).unwrap();
        assert!(r.contains("--by sean --session sid1"), "the real values are filled in: {r}");
        assert_eq!(session_shown(""), "<session id>");
        assert_eq!(session_shown("abc"), "abc");
    }
}
