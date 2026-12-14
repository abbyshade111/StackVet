//! `--transcript` on `av report`'s command line, the offer of an app's transcripts, and what the report says of one
//! (backlog 0768, part 2; ADR-159, decision 7 and its Later entries of 9 December 2026).

use super::*;
use crate::parse;

fn words(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_owned()).collect()
}

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-cli-transcript-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A home folder holding `names`, transcripts of the app at `app`, each a minute older than the one before it.
fn home_with(name: &str, app: &Path, names: &[&str]) -> sv_frameworks::scratch::Scratch {
    let home = scratch(name);
    let folder = transcript::claude_code_folder(&home, app);
    std::fs::create_dir_all(&folder).unwrap();
    for (n, file) in names.iter().enumerate() {
        let path = folder.join(file);
        std::fs::write(&path, vec![b'x'; 2048 * (n + 1)]).unwrap();
        let at =
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000 - 60 * n as u64);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(at)
            .unwrap();
    }
    home
}

const APP: &str = "/work/app";

#[test]
fn the_file_is_the_word_after_the_option_and_no_word_means_an_offer() {
    let named = parse(&words(&["app", "--transcript", "session.jsonl"])).unwrap();
    assert_eq!(
        named.transcript,
        Some(Asked::Named(PathBuf::from("session.jsonl")))
    );
    assert_eq!(named.folder, PathBuf::from("app"));
    // Last on the line, or followed by another option: no file was named.
    for args in [
        &["app", "--transcript"][..],
        &["app", "--transcript", "--json"],
        &["--transcript", "--hook-record", "app"],
    ] {
        let offered = parse(&words(args)).unwrap();
        assert_eq!(offered.transcript, Some(Asked::Offer), "{args:?}");
        assert_eq!(offered.folder, PathBuf::from("app"), "{args:?}");
    }
    // Never read unless asked for.
    assert_eq!(parse(&words(&["app"])).unwrap().transcript, None);
    assert_eq!(
        parse(&words(&[
            "app",
            "--hook-record",
            "--proxy-record",
            "--json"
        ]))
        .unwrap()
        .transcript,
        None
    );
}

#[test]
fn a_folder_taken_for_the_file_is_said_and_two_transcripts_are_refused() {
    let why = parse(&words(&["--transcript", "app"])).unwrap_err();
    assert!(
        why.contains("app was read as the transcript's file")
            && why.contains("put the folder first"),
        "{why}"
    );
    assert!(parse(&words(&["app", "--transcript", "a", "--transcript", "b"])).is_err());
    assert!(parse(&words(&["app", "--transcript", "--transcript"])).is_err());
}

#[test]
fn away_from_a_terminal_nothing_is_listed_and_the_report_says_to_name_the_file() {
    let home = home_with("no-terminal", Path::new(APP), &["one.jsonl"]);
    // The setup: at a terminal the same home has one to offer.
    let mut shown = Vec::new();
    assert!(
        offer(
            Path::new(APP),
            Some(&home),
            true,
            &mut "1\n".as_bytes(),
            &mut shown
        )
        .is_ok()
    );

    let mut shown = Vec::new();
    let why = offer(
        Path::new(APP),
        Some(&home),
        false,
        &mut "1\n".as_bytes(),
        &mut shown,
    )
    .unwrap_err();
    assert!(why.contains("only at a terminal"), "{why}");
    assert!(why.contains("--transcript <file>"), "{why}");
    assert!(
        shown.is_empty(),
        "something was listed: {}",
        String::from_utf8_lossy(&shown)
    );
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn the_offer_lists_times_and_sizes_alone_and_the_pick_is_the_file_read() {
    let home = home_with(
        "pick",
        Path::new(APP),
        &["newest-SESSION-NAME.jsonl", "older-SESSION-NAME.jsonl"],
    );
    let mut shown = Vec::new();
    let picked = offer(
        Path::new(APP),
        Some(&home),
        true,
        &mut "2\n".as_bytes(),
        &mut shown,
    )
    .unwrap();
    assert_eq!(
        picked,
        transcript::claude_code_folder(&home, Path::new(APP)).join("older-SESSION-NAME.jsonl")
    );
    let shown = String::from_utf8(shown).unwrap();
    assert!(
        shown.contains("  1. last written 2027-01-15T08:00:00Z, 2 KB"),
        "{shown}"
    );
    assert!(
        shown.contains("  2. last written 2027-01-15T07:59:00Z, 4 KB"),
        "{shown}"
    );
    // By time and size alone: a session's name is not shown.
    assert!(!shown.contains("SESSION-NAME"), "{shown}");
    assert!(shown.contains("av has opened none of them"), "{shown}");
    assert!(shown.ends_with("A number, or Enter for none: "), "{shown}");
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn anything_but_a_number_on_the_list_reads_none() {
    let home = home_with("no-pick", Path::new(APP), &["one.jsonl", "two.jsonl"]);
    for answer in [
        "\n",
        "",
        "0\n",
        "3\n",
        "yes\n",
        "1 2\n",
        "-1\n",
        "one.jsonl\n",
    ] {
        let mut shown = Vec::new();
        let why = offer(
            Path::new(APP),
            Some(&home),
            true,
            &mut answer.as_bytes(),
            &mut shown,
        )
        .unwrap_err();
        assert!(why.contains("none was read"), "{answer:?}: {why}");
    }
    // An answer is one short line: a number that only comes after a great deal else is not a pick.
    let long = format!("{}1\n", " ".repeat(200));
    let mut shown = Vec::new();
    assert!(
        offer(
            Path::new(APP),
            Some(&home),
            true,
            &mut long.as_bytes(),
            &mut shown
        )
        .is_err()
    );
    std::fs::remove_dir_all(&home).ok();
}

#[test]
fn with_none_to_offer_the_report_says_where_av_looked() {
    let home = scratch("none");
    let mut shown = Vec::new();
    let why = offer(
        Path::new(APP),
        Some(&home),
        true,
        &mut "1\n".as_bytes(),
        &mut shown,
    )
    .unwrap_err();
    let folder = transcript::claude_code_folder(&home, Path::new(APP));
    assert!(why.contains(&folder.display().to_string()), "{why}");
    assert!(why.contains("the folder is not there"), "{why}");
    assert!(shown.is_empty());
    // The folder is there and holds none.
    std::fs::create_dir_all(&folder).unwrap();
    let why = offer(
        Path::new(APP),
        Some(&home),
        true,
        &mut "1\n".as_bytes(),
        &mut shown,
    )
    .unwrap_err();
    assert!(why.contains("holds none"), "{why}");
    // And a computer that does not say where home is.
    let why = offer(
        Path::new(APP),
        None,
        true,
        &mut "1\n".as_bytes(),
        &mut shown,
    )
    .unwrap_err();
    assert!(why.contains("home folder"), "{why}");
    std::fs::remove_dir_all(&home).ok();
}

fn read_of(seen: Seen, picked: bool) -> Transcript {
    Transcript::Read {
        file: PathBuf::from("/somewhere/session.jsonl"),
        picked,
        seen: Box::new(seen),
        claims: Vec::new(),
        helpers: Default::default(),
    }
}

#[test]
fn a_report_with_no_transcript_asked_for_says_none_was_read_and_how_to_ask() {
    let lines = lines(
        &Transcript::NotAsked,
        Path::new(APP),
        Some(Path::new("/home/me")),
    );
    let all = lines.join("\n");
    assert!(
        all.starts_with("Not read: a transcript is read only when you ask"),
        "{all}"
    );
    // The folder as this computer writes a path: `/home/me/.claude/projects/-work-app` on macOS and Linux, with `\`
    // between the parts on Windows (backlog 0772). Built here from its parts, not by `claude_code_folder`, so the test
    // still checks the folder's name and where it is rather than comparing that function with itself.
    let kept = Path::new("/home/me")
        .join(".claude")
        .join("projects")
        .join("-work-app");
    assert!(all.contains(&kept.display().to_string()), "{all}");
    assert!(!Transcript::NotAsked.anything());
    assert!(not_looked_at(&Transcript::NotAsked).contains("no transcript was read"));
}

#[test]
fn a_transcript_that_read_is_said_in_counts_with_how_far_to_rely_on_it() {
    let seen = Seen {
        bytes: 3 * 1024 * 1024,
        lines: 310,
        tool_lines: 44,
        messages: 5,
        characters: 6000,
        other_lines: 266,
        sessions: 1,
        versions: vec![transcript::MADE_AGAINST.to_owned()],
        first_at: Some("T1".to_owned()),
        last_at: Some("T2".to_owned()),
        ..Default::default()
    };
    let read = read_of(seen, false);
    let all = lines(&read, Path::new(APP), None).join("\n");
    assert!(
        all.contains("Read for this run only, and nothing of it is kept: /somewhere/session.jsonl (3.0 MB). You named it."),
        "{all}"
    );
    assert!(all.contains(WITNESS), "{all}");
    assert!(
        all.contains("Of its 310 lines, 44 are the tool's own, and 5 messages hold words it wrote to you (6000 characters), in 1 session, from T1 to T2."),
        "{all}"
    );
    assert!(all.contains("Could not be read: nothing."), "{all}");
    assert!(
        all.contains(
            "Cut from the tool's words as a key, before anything else was done with them: nothing."
        ),
        "{all}"
    );
    assert!(
        all.contains("the version av's reader was made against"),
        "{all}"
    );
    // No claim was found, which is said, and not as the tool having claimed nothing.
    assert!(
        all.contains("that a named file was not changed. Found: 0."),
        "{all}"
    );
    assert!(
        all.contains("That none was found is not the tool having claimed nothing"),
        "{all}"
    );
    assert!(read.anything());
    assert!(not_looked_at(&read).contains("no rule looks for anything else in it"));
}

#[test]
fn what_could_not_be_read_is_said_and_never_as_the_tool_having_said_nothing() {
    let seen = Seen {
        lines: 20,
        tool_lines: 6,
        messages: 2,
        not_understood: 3,
        not_json: 1,
        too_long: 2,
        elsewhere: 4,
        helpers: 1,
        cut_short: Some("reading stopped after line 20: an error".to_owned()),
        versions: vec!["9.9.9".to_owned()],
        ..Default::default()
    };
    let all = lines(&read_of(seen, true), Path::new(APP), None).join("\n");
    assert!(
        all.contains(
            "Could not be read: 3 lines of the tool's were not in the form av's reader was made for; 1 line could \
             not be read as JSON; 2 lines were longer than 8 MB."
        ),
        "{all}"
    );
    assert!(
        all.contains("not the same as the tool having said nothing"),
        "{all}"
    );
    assert!(all.contains("1 line of a helper the tool started"), "{all}");
    assert!(
        all.contains("4 lines of the tool's that name another folder than this one, or none"),
        "{all}"
    );
    assert!(
        all.contains("Not read to its end: reading stopped after line 20"),
        "{all}"
    );
    assert!(
        all.contains("Written by version 9.9.9 of the tool"),
        "{all}"
    );
    assert!(all.contains("read as far as it could be"), "{all}");
    assert!(!all.contains("this is not a count of keys"), "{all}");
    // Picked at the question, and that a program can stand in for a terminal.
    assert!(
        all.contains("You picked it at av's question. A program can stand in for a terminal"),
        "{all}"
    );
}

#[test]
fn a_file_no_message_could_be_read_from_is_said_to_be_one_that_could_not_be_read() {
    let seen = Seen {
        lines: 12,
        other_lines: 12,
        ..Default::default()
    };
    let read = read_of(seen, false);
    let all = lines(&read, Path::new(APP), None).join("\n");
    assert!(
        all.contains("No message of the tool's could be read from its 12 lines"),
        "{all}"
    );
    assert!(
        all.contains("\"could not be read\", not \"the tool said nothing\""),
        "{all}"
    );
    assert!(!all.contains("messages hold words"), "{all}");
    // No claim was looked for, so none is said to have been found or not found.
    assert!(!all.contains("Claims looked for"), "{all}");
    // Nothing of the tool's was read, so it does not count as something about the tool.
    assert!(!read.anything());
    let json = json(&read, Path::new(APP), None);
    assert_eq!(json["nothing_could_be_read"], true);
    assert_eq!(json["claims_looked_for"], false);
}

#[test]
fn a_file_that_was_refused_is_said_with_why_and_counts_nothing() {
    let seen = Seen {
        not_read: Some(
            "it is a link to somewhere else, and av does not read through one".to_owned(),
        ),
        ..Default::default()
    };
    let read = read_of(seen, false);
    let lines = lines(&read, Path::new(APP), None);
    assert!(
        lines[0].starts_with("Not read: /somewhere/session.jsonl was asked for, and it is a link"),
        "{lines:?}"
    );
    assert!(
        !lines.join("\n").contains("Read for this run only"),
        "{lines:?}"
    );
    assert_eq!(json(&read, Path::new(APP), None)["read"], "not-read");
    assert!(not_looked_at(&read).contains("no transcript was read"));
}
