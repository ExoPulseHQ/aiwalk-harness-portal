//! The legal notices the app shows about itself, as the AGPL asks of a program with an interface (section 5d,
//! "Appropriate Legal Notices"): who holds the copyright, that there is no warranty, that it may be passed on under
//! the licence, and where the licence is. The copyright agreement between the author and the company also leaves the
//! components of others under their own licences, so their notices come along. One wording for every place: the
//! files at the top of the repository, built into the program.

const NOTICE: &str = include_str!("../../NOTICE");
const LICENSE: &str = include_str!("../../LICENSE");
const THIRD_PARTY: &str = include_str!("../../THIRD_PARTY_LICENSES");

/// What the rail's foot opens: {notice, license, third_party}, the three texts.
#[tauri::command]
pub fn legal() -> serde_json::Value {
    serde_json::json!({ "notice": NOTICE, "license": LICENSE, "third_party": THIRD_PARTY })
}

/// `aiwalk-setup --license [text|others|all]`: the notice; the licence's text; the libraries of others; or all three.
pub fn cli(which: Option<&str>) -> i32 {
    let text = match which {
        None => NOTICE.to_string(),
        Some("text") => LICENSE.to_string(),
        Some("others") => THIRD_PARTY.to_string(),
        Some("all") => format!("{NOTICE}\n\n{LICENSE}\n\n{THIRD_PARTY}"),
        Some(o) => { eprintln!("--license takes text, others or all, not {o}"); return 2 }
    };
    // not print!: a reader that stops early (| head) must not end this in a panic
    let _ = std::io::Write::write_all(&mut std::io::stdout(), text.as_bytes());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notice_says_what_the_agpl_asks_an_interface_to_show() {
        for part in ["Copyright (C) 2026 aIwalk Co., Ltd.", "WITHOUT ANY WARRANTY", "redistribute it", "GNU Affero General", "LICENSE",
            "github.com/ExoPulseHQ/aiwalk-harness-portal", "never part of a commercial licence"] {
            assert!(NOTICE.contains(part), "the notice lost: {part}");
        }
        assert!(LICENSE.contains("GNU AFFERO GENERAL PUBLIC LICENSE"));
    }

    /// Every library in Cargo.lock is named in THIRD_PARTY_LICENSES with its version: run desktop/third_party.py
    /// after a dependency changes.
    #[test]
    fn every_library_in_the_lock_file_is_listed() {
        let lock = include_str!("../../Cargo.lock");
        let ours = ["aiwalk-setup", "exo-core", "aiwalk-sealed-vm"];
        let mut missing = vec![];
        let mut name = "";
        for line in lock.lines() {
            if let Some(n) = line.strip_prefix("name = \"") { name = n.trim_end_matches('"') }
            if let Some(v) = line.strip_prefix("version = \"") {
                let v = v.trim_end_matches('"');
                if !ours.contains(&name) && !THIRD_PARTY.contains(&format!("\n{name} {v}  |")) { missing.push(format!("{name} {v}")) }
            }
        }
        assert!(missing.is_empty(), "run python3 desktop/third_party.py; not listed: {missing:?}");
    }
}
