//! Which seals in a tool's commit are the owner's (backlog 0954, from the first weekly run of changed lines). Each
//! case is a commit in a git folder of the test's own, sealed with a review key made for the test. The ones that
//! matter most are built to pass for the owner's and are not: a seal copied from an older entry, an entry given as
//! the owner's with no seal or a wrong one, and such a line where the reading of entries does not see it.

use super::*;
use std::path::PathBuf;
use std::process::Command;
use sv_check::seal::{App, AppKey, Key, as_strs, left_out_fields};

const FILE: &str = "stackvet.toml";
const TOP: &str = "manifest-version = 1\n[app]\nname = \"t\"\n";

struct Repo {
    dir: sv_frameworks::scratch::Scratch,
    key: AppKey,
}

/// One `[[left-out]]` entry: its folder, who it is given as, and its seal.
fn entry(folder: &str, by: &str, seal: Option<&str>) -> String {
    let seal = seal.map_or(String::new(), |s| format!("seal = \"{s}\"\n"));
    format!(
        "[[left-out]]\nfolder = \"{folder}\"\nwhy = \"not part of the app\"\nby = \"{by}\"\non = \"2026-12-28\"\n{seal}"
    )
}

fn manifest(entries: &[String]) -> String {
    format!("{TOP}{}", entries.concat())
}

impl Repo {
    /// A folder whose first commit holds `first` as its `stackvet.toml`; `None` where there is no git.
    fn new(first: &str) -> Option<Repo> {
        if Command::new("git").arg("--version").output().is_err() {
            sv_check::test_support::git_may_be_absent();
            eprintln!("not run: git is not here");
            return None;
        }
        let repo = Repo {
            dir: sv_check::test_support::scratch("sealed"),
            key: Key::random()
                .unwrap()
                .for_app(&App::named_for_tests("owner sealed")),
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.commit(&[(FILE, first)], None);
        Some(repo)
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .arg("-C")
            .arg(self.path())
            .args(["-c", "user.email=t@t", "-c", "user.name=t"])
            .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?} failed in the test's setup: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn path(&self) -> PathBuf {
        self.dir.to_path_buf()
    }

    /// Writes `files` and commits them; the commit as the report's reading of git hands it over, by `tool`, with
    /// every line of each file as added.
    fn commit(&self, files: &[(&str, &str)], tool: Option<&str>) -> Commit {
        for (file, text) in files {
            let path = self.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "a change"]);
        Commit {
            hash: self.git(&["rev-parse", "HEAD"]),
            subject: "a change".to_owned(),
            tool: tool.map(str::to_owned),
            files: files.iter().map(|(f, _)| ('M', (*f).to_owned())).collect(),
            added: files
                .iter()
                .flat_map(|(f, text)| text.lines().map(|l| ((*f).to_owned(), l.to_owned())))
                .collect(),
            removed: Vec::new(),
            time: None,
        }
    }

    /// The seal `sv review` would make for the entry of `folder` given as `by`.
    fn seal(&self, folder: &str, by: &str) -> String {
        let parsed =
            sv_manifest::Manifest::parse(&manifest(&[entry(folder, by, None)]), Path::new(FILE))
                .expect("the setup: the entry reads as a manifest's");
        self.key
            .seal(&as_strs(&left_out_fields(&parsed.left_out[0])))
    }

    fn sealed(&self, folder: &str, by: &str) -> String {
        entry(folder, by, Some(&self.seal(folder, by)))
    }

    fn read(&self, commits: &[Commit]) -> Vec<Committed> {
        read(&self.path(), commits, &Checker::key(self.key.clone()))
    }

    /// What one tool commit that leaves `after` shows.
    fn after(&self, after: &[String]) -> Committed {
        let commit = self.commit(&[(FILE, &manifest(after))], Some("Claude Code"));
        let read = self.read(std::slice::from_ref(&commit));
        assert_eq!(read.len(), 1, "one commit, one file: {read:?}");
        assert_eq!(
            (&read[0].commit, read[0].file.as_str()),
            (&commit.hash, FILE)
        );
        read.into_iter().next().unwrap()
    }
}

fn seals(committed: &Committed) -> Vec<&str> {
    committed
        .new_holding
        .iter()
        .map(|e| e.seal.as_str())
        .collect()
}

#[test]
fn an_entry_the_owner_sealed_and_the_tool_committed_is_the_owner_s() {
    let Some(repo) = Repo::new(TOP) else { return };
    let read = repo.after(&[repo.sealed("legacy", "owner")]);
    assert_eq!(seals(&read), [repo.seal("legacy", "owner")]);
    assert!(read.owner_lines_held);
}

#[test]
fn an_entry_given_as_the_owner_s_with_no_seal_or_a_wrong_one_is_not() {
    let Some(repo) = Repo::new(TOP) else { return };
    // No seal at all.
    let read = repo.after(&[entry("legacy", "owner", None)]);
    assert_eq!(seals(&read), Vec::<&str>::new());
    assert!(!read.owner_lines_held);
    // The seal of another entry, which holds for that one and not for this.
    let copied = repo.seal("legacy", "owner");
    let read = repo.after(&[
        repo.sealed("legacy", "owner"),
        entry("secrets", "owner", Some(&copied)),
    ]);
    assert_eq!(
        seals(&read),
        [copied.as_str()],
        "the entry it was made for, once"
    );
    assert!(!read.owner_lines_held);
}

#[test]
fn a_seal_that_was_in_the_file_before_the_commit_is_not_one_the_commit_added() {
    let Some(repo) = Repo::new(TOP) else { return };
    let old = repo.sealed("legacy", "owner");
    repo.commit(&[(FILE, &manifest(std::slice::from_ref(&old)))], None);
    let read = repo.after(&[old.clone(), repo.sealed("vendor", "owner")]);
    assert_eq!(seals(&read), [repo.seal("vendor", "owner")]);
    assert!(read.owner_lines_held);
    // The old one alone, with nothing new sealed beside it.
    let read = repo.after(&[old]);
    assert_eq!(seals(&read), Vec::<&str>::new());
    assert!(read.owner_lines_held);
}

#[test]
fn an_owner_s_entry_as_it_was_before_the_commit_is_not_the_commit_s_doing() {
    let Some(repo) = Repo::new(TOP) else { return };
    // Before the tool's commit, by somebody else: an entry given as the owner's with no seal.
    let old = entry("legacy", "owner", None);
    repo.commit(&[(FILE, &manifest(std::slice::from_ref(&old)))], None);
    let read = repo.after(&[old.clone(), repo.sealed("vendor", "owner")]);
    assert!(read.owner_lines_held);
    // That old entry excuses no other one: a second with no seal is the commit's.
    let read = repo.after(&[old, entry("secrets", "owner", None)]);
    assert!(!read.owner_lines_held);
}

#[test]
fn an_entry_given_as_somebody_else_s_says_nothing_of_the_owner_s_lines() {
    let Some(repo) = Repo::new(TOP) else { return };
    // The tool's own proposal, with a seal that does not hold.
    let wrong = repo.seal("another", "ai-tool");
    let read = repo.after(&[
        entry("legacy", "ai-tool", Some(&wrong)),
        repo.sealed("vendor", "owner"),
    ]);
    assert_eq!(seals(&read), [repo.seal("vendor", "owner")]);
    assert!(read.owner_lines_held);
}

#[test]
fn a_line_given_as_the_owner_s_that_is_on_no_entry_is_not_held() {
    let Some(repo) = Repo::new(TOP) else { return };
    let sealed = repo.sealed("legacy", "owner");
    // Inside a reason written over several lines: no entry has it, so no seal can speak for it.
    let hidden =
        "[[left-out]]\nfolder = \"docs\"\nwhy = \"\"\"\nby = \"owner\"\n\"\"\"\nby = \"ai-tool\"\n"
            .to_owned();
    let read = repo.after(&[sealed, hidden]);
    assert_eq!(seals(&read), [repo.seal("legacy", "owner")]);
    assert!(!read.owner_lines_held);
}

#[test]
fn each_tool_commit_and_each_file_is_read_once_and_a_person_s_commit_never() {
    let Some(repo) = Repo::new(TOP) else { return };
    let one = manifest(&[repo.sealed("legacy", "owner")]);
    let two = manifest(&[
        repo.sealed("legacy", "owner"),
        repo.sealed("vendor", "owner"),
    ]);
    let other = "web/stackvet.toml";
    let mut first = repo.commit(&[(FILE, &one), (other, &one)], Some("Cursor"));
    // The first file's lines again after the second's, as two hunks of one commit can stand.
    let again: Vec<(String, String)> = first
        .added
        .iter()
        .filter(|(file, _)| file == FILE)
        .cloned()
        .collect();
    first.added.extend(again);
    let second = repo.commit(&[(FILE, &two)], Some("Cursor"));
    let person = repo.commit(&[(FILE, &one)], None);
    // A line in the owner's name in a file that does not hold the owner's word, and a tool's line that is in
    // nobody's name.
    let elsewhere = repo.commit(&[("notes.toml", &one)], Some("Cursor"));
    let plain = repo.commit(&[(FILE, TOP)], Some("Cursor"));
    let read = repo.read(&[plain, elsewhere, person, second.clone(), first.clone()]);
    let found: Vec<(&str, &str)> = read
        .iter()
        .map(|c| (c.commit.as_str(), c.file.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (second.hash.as_str(), FILE),
            (first.hash.as_str(), FILE),
            (first.hash.as_str(), other),
        ]
    );
}
