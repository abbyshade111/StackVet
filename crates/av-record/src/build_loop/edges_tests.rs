//! The limits a record's line is held to, at the last one allowed and the first one not; what stands in the
//! record's place and is none; and a finding that only looks as if it went (backlog 0952, from the first weekly run
//! of changed lines).

use super::*;
use sv_check::test_support::scratch;

fn call(time: &str) -> Line {
    Line {
        time: time.to_owned(),
        tool: "stackvet_check".to_owned(),
        counts: Some(LoopCounts::default()),
        ..Line::default()
    }
}

fn record_path(dir: &Path) -> std::path::PathBuf {
    let path = sv_scan::ecosystems::build_loop_record_in(dir);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    path
}

fn numbers(n: usize) -> Vec<String> {
    (0..n).map(|n| format!("{n:016x}")).collect()
}

#[test]
fn as_many_fingerprints_and_placed_findings_as_a_line_may_keep_are_kept() {
    let all = numbers(MAX_FINGERPRINTS);
    assert_eq!(
        fingerprints_of(all.iter().map(String::as_str)),
        (all.clone(), false)
    );
    let line = Line {
        placed: all
            .iter()
            .map(|f| (f.clone(), ("bandit.B104".to_owned(), "0".repeat(16))))
            .collect(),
        fingerprints: Some(all),
        ..call("t")
    };
    assert_eq!(line.placed.len(), MAX_FINGERPRINTS, "the setup");
    assert_eq!(Line::parse(&line.to_json()), Some(line));
}

#[test]
fn as_many_names_and_sizes_as_a_line_may_keep_are_kept_and_one_more_is_not() {
    let with = |n: usize| {
        let names: Vec<String> = (0..n).map(|n| format!("prompt:p{n}")).collect();
        Line {
            asked: (0..n).map(|n| format!("V1.2.{n}")).collect(),
            handed_sizes: names.iter().map(|name| (name.clone(), 9)).collect(),
            handed: names,
            ..call("t")
        }
    };
    let most = with(MAX_NAMES);
    assert_eq!(Line::parse(&most.to_json()), Some(most));
    assert_eq!(Line::parse(&with(MAX_NAMES + 1).to_json()), None);
}

#[test]
fn a_file_s_key_is_sixteen_hex_characters_and_nothing_else() {
    assert!(is_file_key("0123456789abcdef"));
    for not in [
        "",
        "0123456789abcde",
        "0123456789abcdef0",
        "crates/lib.rs/ab",
    ] {
        assert!(!is_file_key(not), "{not}");
    }
    assert_eq!("crates/lib.rs/ab".len(), 16, "the setup");
}

#[test]
fn a_record_at_its_limit_is_read_up_to_the_end_of_its_last_whole_line() {
    assert_eq!(MAX_BYTES, 4_194_304);
    let dir = scratch("");
    let one = format!("{}\n", call("2026-12-28T10:00:00Z").to_json());
    let most = usize::try_from(MAX_BYTES).unwrap();
    std::fs::write(record_path(&dir), one.repeat(most / one.len() + 2)).unwrap();
    let bytes = record_bytes(&dir).expect("a record to read");
    assert_eq!(bytes.len(), most / one.len() * one.len());
    assert!(bytes.ends_with(b"}\n"));
}

#[cfg(unix)]
#[test]
fn a_call_that_could_not_be_written_is_counted_for_its_own_app() {
    let (one, other) = (scratch("one"), scratch("other"));
    // A link where the record goes: `sv` will not write through it.
    std::os::unix::fs::symlink(one.join("elsewhere"), record_path(&one)).unwrap();
    assert!(record(&one, &call("t")).is_err());
    assert_eq!(read(&one).unwritten, 1);
    assert_eq!(read(&other).unwritten, 0);
}

#[cfg(unix)]
#[test]
fn a_record_behind_a_link_is_no_record_sv_wrote() {
    let dir = scratch("");
    let elsewhere = dir.join("elsewhere.jsonl");
    std::fs::write(&elsewhere, format!("{}\n", call("t").to_json())).unwrap();
    assert_eq!(
        summarize(&std::fs::read(&elsewhere).unwrap()).calls,
        1,
        "the setup"
    );
    std::os::unix::fs::symlink(&elsewhere, record_path(&dir)).unwrap();
    assert_eq!(read(&dir).calls, 0);
    assert_eq!(record_bytes(&dir), None);
}

#[test]
fn signs_of_use_are_looked_for_only_when_the_record_is_on_and_holds_no_call() {
    let dir = scratch("");
    std::fs::write(dir.join("security-notes.md"), "Written by: ai-tool\n").unwrap();
    assert_eq!(read(&dir).signs_of_use.len(), 1, "the setup");
    // A call is recorded: the record speaks for itself.
    record(&dir, &call("t")).unwrap();
    let read_now = read(&dir);
    assert_eq!((read_now.calls, read_now.signs_of_use.len()), (1, 0));
    // Turned off: nothing was to be recorded, so nothing suggests it was deleted.
    std::fs::write(
        dir.join("stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"t\"\nbuild-loop-record = false\n",
    )
    .unwrap();
    let read_now = read(&dir);
    assert!(read_now.off, "the setup");
    assert_eq!(read_now.signs_of_use, Vec::<String>::new());
}

#[test]
fn a_small_file_is_read_up_to_a_million_bytes_and_never_through_a_link() {
    let dir = scratch("");
    let path = dir.join("notes.md");
    std::fs::write(&path, "a".repeat(1_000_000)).unwrap();
    assert_eq!(read_small(&path).map(|t| t.len()), Some(1_000_000));
    std::fs::write(&path, "a".repeat(1_000_001)).unwrap();
    assert_eq!(read_small(&path), None);
    #[cfg(unix)]
    {
        std::fs::write(&path, "short").unwrap();
        let link = dir.join("link.md");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert_eq!(read_small(&path).as_deref(), Some("short"), "the setup");
        assert_eq!(read_small(&link), None);
    }
}

fn check(time: &str, fingerprints: &[String]) -> Line {
    Line {
        fingerprints: Some(fingerprints.to_vec()),
        ..call(time)
    }
}

fn summary_of(lines: &[Line]) -> BuildLoop {
    let text: Vec<String> = lines.iter().map(Line::to_json).collect();
    summarize(text.join("\n").as_bytes())
}

#[test]
fn a_finding_is_new_when_the_first_check_did_not_have_it() {
    let named = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    let mut summary = summary_of(&[
        check("1", &named(&["aa", "bb"])),
        check("2", &named(&["bb", "cc", "dd", "ee"])),
    ]);
    settle(&mut summary, &[]);
    let moved = summary.findings_moved.expect("two checks were compared");
    assert_eq!((moved.no_longer_found, moved.new), (1, 3));
}

const RULE: &str = "bandit.B104";

/// `app.py` with `lines` lines that each open every address, and the first check's line, which placed each one.
fn opened(dir: &Path, lines: usize) -> Line {
    let text: String = (0..lines)
        .map(|n| format!("run_{n}(host=\"0.0.0.0\")\n"))
        .collect();
    std::fs::write(dir.join("app.py"), text).unwrap();
    let found: Vec<String> = (1..=lines)
        .map(|line| sv_check::review::fingerprint_now(dir, RULE, "app.py", line).unwrap())
        .collect();
    let key = sv_check::review::file_key("app.py");
    let mut fingerprints = found.clone();
    fingerprints.sort();
    fingerprints.dedup();
    assert_eq!(
        fingerprints.len(),
        lines,
        "the setup: each line has its own"
    );
    Line {
        placed: found
            .into_iter()
            .map(|f| (f, (RULE.to_owned(), key.clone())))
            .collect(),
        ..check("1", &fingerprints)
    }
}

#[test]
fn findings_that_went_are_looked_for_after_any_number_of_checks_and_the_rest_counted() {
    let dir = scratch("");
    let first = opened(&dir, 1);
    let mut summary = summary_of(&[first.clone(), check("2", &[]), check("3", &[])]);
    look_again(&mut summary, &dir, &[]);
    assert_eq!((summary.looked_again, summary.not_looked_again), (1, 0));
    assert_eq!(summary.went_same.len(), 1);

    let first = opened(&dir, MOST_LOOKED_AGAIN + 3);
    let mut summary = summary_of(&[first, check("2", &[])]);
    look_again(&mut summary, &dir, &[]);
    assert_eq!(
        (summary.looked_again, summary.not_looked_again),
        (MOST_LOOKED_AGAIN, 3)
    );
    assert_eq!(summary.went_same.len(), MOST_LOOKED_AGAIN);
}

#[test]
fn a_finding_still_found_on_its_line_under_another_fingerprint_did_not_go() {
    let dir = scratch("");
    let first = opened(&dir, 1);
    // A comment is added to the line, which changes its fingerprint, and the last check finds it all the same.
    let text = std::fs::read_to_string(dir.join("app.py")).unwrap();
    let text = text.replacen("\n", "  # nosec\n", 1);
    std::fs::write(dir.join("app.py"), text).unwrap();
    let now = sv_check::review::fingerprint_now(&dir, RULE, "app.py", 1).unwrap();
    let before = first.fingerprints.clone().unwrap();
    assert!(!before.contains(&now), "the setup: the fingerprint changed");
    let mut summary = summary_of(&[first.clone(), check("2", &[now])]);
    look_again(&mut summary, &dir, &[]);
    // It went by its fingerprint and is still found, so it is neither named nor counted as looked for.
    assert_eq!((summary.looked_again, summary.not_looked_again), (0, 0));
    assert!(summary.went_same.is_empty());
    // The same with the last check finding nothing: now it went, and is named.
    let mut summary = summary_of(&[first, check("2", &[])]);
    look_again(&mut summary, &dir, &[]);
    assert_eq!((summary.looked_again, summary.went_same.len()), (1, 1));
}
