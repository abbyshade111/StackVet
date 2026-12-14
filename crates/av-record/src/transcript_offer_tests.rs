//! The transcripts `av` offers for an app (backlog 0768, part 2; ADR-159, Later, 9 December 2026): where Claude Code
//! keeps them, and that they are listed by name, time, and size alone, newest first, with no file opened.

use super::*;

fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "av-transcript-offer-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file of `bytes` bytes, last written `age` seconds before a fixed time.
fn file(path: &Path, bytes: usize, age: u64) {
    std::fs::write(path, vec![b'x'; bytes]).unwrap();
    let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000 - age);
    std::fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

#[test]
fn the_folder_is_named_from_the_app_s_path_as_the_trials_found_it() {
    // The two forms seen on 9 December 2026: a path of plain names, and one with a folder whose name starts with a
    // dot.
    assert_eq!(
        claude_code_name(Path::new("/private/tmp/trial/av-transcript-trial/app")),
        "-private-tmp-trial-av-transcript-trial-app"
    );
    assert_eq!(
        claude_code_name(Path::new("/Users/someone/project/.claude/worktrees/a-b-1")),
        "-Users-someone-project--claude-worktrees-a-b-1"
    );
    assert_eq!(
        claude_code_folder(Path::new("/Users/someone"), Path::new("/Users/someone/app")),
        Path::new("/Users/someone/.claude/projects/-Users-someone-app")
    );
}

#[test]
fn transcripts_are_offered_newest_first_by_time_and_size() {
    let dir = scratch("newest");
    file(&dir.join("old.jsonl"), 10, 300);
    file(&dir.join("new.jsonl"), 30, 100);
    file(&dir.join("middle.jsonl"), 20, 200);
    let offered = found_in(&dir).unwrap();
    let names: Vec<_> = offered
        .found
        .iter()
        .map(|f| f.path.file_name().unwrap().to_str().unwrap())
        .collect();
    assert_eq!(names, ["new.jsonl", "middle.jsonl", "old.jsonl"]);
    assert_eq!(
        offered.found.iter().map(|f| f.bytes).collect::<Vec<_>>(),
        [30, 20, 10]
    );
    assert_eq!(offered.found[0].modified, 1_800_000_000 - 100);
    assert_eq!(offered.more, 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(unix)]
#[test]
fn only_ordinary_transcript_files_in_the_folder_itself_are_offered() {
    let dir = scratch("only");
    file(&dir.join("session.jsonl"), 10, 100);
    // Not a transcript by its name.
    file(&dir.join("notes.txt"), 10, 50);
    // A helper's transcript, kept in a folder below.
    std::fs::create_dir_all(dir.join("session/subagents")).unwrap();
    file(&dir.join("session/subagents/helper.jsonl"), 10, 40);
    // A folder named as a transcript is.
    std::fs::create_dir_all(dir.join("folder.jsonl")).unwrap();
    // A link named as a transcript is, to a file elsewhere.
    let elsewhere = scratch("only-elsewhere");
    file(&elsewhere.join("secret.jsonl"), 10, 10);
    std::os::unix::fs::symlink(elsewhere.join("secret.jsonl"), dir.join("link.jsonl")).unwrap();
    // The setup: the link is there and leads to a file.
    assert!(std::fs::metadata(dir.join("link.jsonl")).unwrap().is_file());

    let offered = found_in(&dir).unwrap();
    assert_eq!(offered.found.len(), 1, "{offered:?}");
    assert_eq!(offered.found[0].path, dir.join("session.jsonl"));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::remove_dir_all(&elsewhere).ok();
}

#[test]
fn no_more_than_the_most_are_offered_and_the_rest_are_counted() {
    let dir = scratch("most");
    for n in 0..MOST_OFFERED + 3 {
        file(&dir.join(format!("s{n:02}.jsonl")), 1, n as u64);
    }
    let offered = found_in(&dir).unwrap();
    assert_eq!(offered.found.len(), MOST_OFFERED);
    assert_eq!(offered.more, 3);
    // The newest are the ones kept.
    assert_eq!(offered.found[0].path, dir.join("s00.jsonl"));
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_there_or_is_a_link_offers_nothing_and_says_why() {
    let dir = scratch("refused");
    assert_eq!(
        found_in(&dir.join("none")),
        Err("the folder is not there".to_owned())
    );
    let real = dir.join("real");
    std::fs::create_dir_all(&real).unwrap();
    file(&real.join("session.jsonl"), 10, 100);
    std::os::unix::fs::symlink(&real, dir.join("link")).unwrap();
    // The setup: the real folder offers its transcript.
    assert_eq!(found_in(&real).unwrap().found.len(), 1);
    let through = found_in(&dir.join("link"));
    assert!(
        through.as_ref().is_err_and(|why| why.contains("a link")),
        "{through:?}"
    );
    file(&dir.join("plain"), 1, 1);
    assert_eq!(
        found_in(&dir.join("plain")),
        Err("it is not a folder".to_owned())
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn an_empty_folder_offers_none_without_an_error() {
    let dir = scratch("empty");
    assert_eq!(found_in(&dir), Ok(Offered::default()));
    std::fs::remove_dir_all(&dir).ok();
}
