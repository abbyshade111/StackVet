//! A key committed and later taken out (backlog 0890; ADR-172), in real repositories: what is found and what it says,
//! what is left to another check, and each way a repository could keep a commit from being read. Every key is built
//! from pieces when the test runs.

use super::*;
use std::path::{Path, PathBuf};
use std::process::Command;
use sv_frameworks::scratch::Scratch;

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@t", "-c", "user.name=t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

struct App {
    dir: PathBuf,
    _folder: Scratch,
}

/// A repository with one commit, which holds no key.
fn app(name: &str) -> App {
    let folder = Scratch::new(format!("sv-key-history-{name}-{}", std::process::id()));
    let dir = folder.join("app");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let app = App {
        dir,
        _folder: folder,
    };
    app.commit("app.py", "print('hello')\n");
    app
}

impl App {
    /// Writes `file`, commits everything, and gives the commit's name.
    fn commit(&self, file: &str, text: &str) -> String {
        self.write(file, text);
        git(&self.dir, &["add", "-A", "-f"]);
        git(&self.dir, &["commit", "-qm", "a change"]);
        git(&self.dir, &["rev-parse", "HEAD"])
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(&self) -> ConfigReport {
        self.read_within(LIMITS)
    }

    fn read_within(&self, limits: Limits) -> ConfigReport {
        let mut report = ConfigReport::default();
        let rules = SecretRules::shared().expect("the rules sv ships");
        check_within(&Listing::of(&self.dir), rules, limits, &mut report);
        report
    }
}

/// An AWS access key ID that no example uses, told from others by `n`.
fn key(n: usize) -> String {
    format!("{}{}{:04}", "AKIA", "QZ7RWTN5XKJH", 2000 + n)
}

fn line(n: usize) -> String {
    format!("KEY_ID = \"{}\"\n", key(n))
}

/// The one finding, with nothing else said.
fn one(report: &ConfigReport) -> &Finding {
    assert_eq!(report.findings.len(), 1, "{report:?}");
    assert!(report.passed.is_empty() && report.not_assessed.is_empty());
    &report.findings[0]
}

fn why(report: &ConfigReport) -> &str {
    assert!(
        report.findings.is_empty() && report.passed.is_empty(),
        "{report:?}"
    );
    assert_eq!(report.not_assessed.len(), 1);
    assert_eq!(report.not_assessed[0].0, RULE);
    &report.not_assessed[0].1
}

#[test]
fn a_key_taken_out_in_the_next_commit_is_found_with_the_commit_it_arrived_in() {
    if no_git() {
        return;
    }
    let app = app("taken-out");
    let commit = app.commit("settings.py", &format!("DEBUG = False\n\n{}", line(1)));
    app.commit("settings.py", "DEBUG = False\n");
    let report = app.read();
    let found = one(&report);
    assert_eq!(found.rule_id, RULE);
    assert_eq!(found.severity, Severity::Critical);
    assert_eq!(found.requirement_ids, ["V13.3.1"]);
    let title = &found.title;
    assert!(title.contains(&commit[..8]), "{title}");
    assert!(title.contains("`settings.py`, line 3"), "{title}");
    assert!(
        found
            .description
            .contains("in none of the app's files `sv` read now")
    );
    assert!(!found.marked_test_code);
    // The place is the history, and not a line of the file as it is now.
    assert_eq!(
        (found.location.file.as_str(), found.location.line),
        (".git", 1)
    );
    assert_eq!(found.cwe, ["CWE-540", "CWE-798"]);
    assert!(found.impact.contains("a copy of the repository"));
    assert!(
        found.fix.starts_with("Change the credential"),
        "{}",
        found.fix
    );
    assert!(found.fix.contains("rewriting the history"), "{}", found.fix);
    // The key itself is nowhere in what is said of it.
    assert!(!format!("{found:?}").contains(&key(1)));
    assert_eq!(found.secret.as_ref().map(|s| s.length()), Some(20));
}

#[test]
fn a_key_moved_to_an_ignored_file_is_said_to_be_the_same_one_still() {
    if no_git() {
        return;
    }
    let app = app("moved");
    app.commit("settings.py", &line(1));
    app.commit("settings.py", "import os\n");
    app.write(".gitignore", ".env\n");
    app.write(".env", &format!("KEY_ID={}\n", key(1)));
    let report = app.read();
    let said = &one(&report).description;
    assert!(said.contains("The same value is in `.env` now"), "{said}");
    assert!(said.contains("moved and never changed"), "{said}");
}

#[test]
fn a_key_still_in_a_file_git_tracks_is_left_to_the_scan_of_the_app_s_files() {
    if no_git() {
        return;
    }
    let app = app("still-there");
    app.commit("settings.py", &line(1));
    // Moved between two files of the app's, so only the history holds it in the first.
    app.write("settings.py", "");
    app.commit("config.py", &line(1));
    let listing = Listing::of(&app.dir);
    let now = crate::secrets::scan_listing(SecretRules::shared().unwrap(), &listing);
    assert_eq!(now.findings.len(), 1, "the setup: it is reported already");
    let report = app.read();
    assert!(report.findings.is_empty(), "{report:?}");
    assert_eq!(report.passed.len(), 1);
}

#[test]
fn each_key_is_one_finding_however_often_it_was_committed_and_names_the_oldest_place() {
    if no_git() {
        return;
    }
    let app = app("each-once");
    let first = app.commit("a.py", &line(1));
    app.commit("a.py", &format!("\n\n{}{}", line(1), line(2)));
    app.commit("b.py", &line(1));
    app.write("a.py", "");
    app.commit("b.py", "");
    let report = app.read();
    let titles: Vec<&str> = report.findings.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert!(titles[0].contains(&first[..8]), "{titles:?}");
    assert!(titles[0].contains("`a.py`, line 1"), "{titles:?}");
    assert!(titles[1].contains("`a.py`, line 4"), "{titles:?}");
}

#[test]
fn two_private_keys_are_two_findings_though_their_first_lines_are_the_same() {
    if no_git() {
        return;
    }
    let block = |body: &str| {
        let kind = "RSA PRIVATE KEY";
        format!("-----BEGIN {kind}-----\n{body}\n-----END {kind}-----\n")
    };
    let app = app("two-blocks");
    app.commit("one.txt", &block("MIIEpAIBAAKCAQEA1"));
    app.commit("two.txt", &block("MIIEpAIBAAKCAQEA2"));
    git(&app.dir, &["rm", "-q", "one.txt", "two.txt"]);
    git(&app.dir, &["commit", "-qm", "gone"]);
    assert_eq!(app.read().findings.len(), 2);
}

#[test]
fn a_key_is_found_wherever_the_history_keeps_it() {
    if no_git() {
        return;
    }
    let app = app("wherever");
    // On a branch merged with nothing left of it, and then deleted: git passes over it unless it is told not to.
    git(&app.dir, &["checkout", "-qb", "side"]);
    app.commit("side.py", &line(1));
    git(&app.dir, &["rm", "-q", "side.py"]);
    git(&app.dir, &["commit", "-qm", "gone"]);
    git(&app.dir, &["checkout", "-q", "main"]);
    app.commit("other.py", "x = 1\n");
    git(&app.dir, &["merge", "-q", "--no-ff", "-m", "merge", "side"]);
    git(&app.dir, &["branch", "-qD", "side"]);
    // On a branch never merged, and on one kept only by a tag.
    for (n, keep) in [(2, "branch"), (3, "tag")] {
        git(&app.dir, &["checkout", "-qb", "work"]);
        app.commit("work.py", &line(n));
        git(&app.dir, &[keep, "kept"]);
        git(&app.dir, &["checkout", "-q", "main"]);
        git(&app.dir, &["branch", "-qD", "work"]);
        if keep == "branch" {
            git(&app.dir, &["branch", "-qm", "kept", "kept-branch"]);
        }
    }
    assert_eq!(app.read().findings.len(), 3);
}

#[test]
fn a_repository_s_own_settings_and_attributes_leave_nothing_out() {
    if no_git() {
        return;
    }
    let folder = Scratch::new(format!("sv-key-history-settings-{}", std::process::id()));
    let app = App {
        dir: folder.to_path_buf(),
        _folder: folder,
    };
    git(&app.dir, &["init", "-q", "-b", "main"]);
    // In the first commit of all, under a name git writes in quotes, in a file its attributes call binary.
    app.commit("donn\u{e9}es b.py", &line(1));
    app.write(".gitattributes", "* binary\n");
    app.commit("donn\u{e9}es b.py", "");
    for (setting, value) in [
        ("log.showRoot", "false"),
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.context", "9"),
        ("diff.interHunkContext", "9"),
        ("color.ui", "always"),
        ("log.follow", "true"),
    ] {
        git(&app.dir, &["config", setting, value]);
    }
    let shown = git(&app.dir, &["log", "-p", "--format="]);
    assert!(
        !shown.contains(&key(1)),
        "the setup: git by itself leaves it out:\n{shown}"
    );
    let title = &one(&app.read()).title.clone();
    assert!(title.contains("`donn\u{e9}es b.py`, line 1"), "{title}");
}

#[test]
fn a_line_that_reads_like_git_s_own_is_the_file_s() {
    if no_git() {
        return;
    }
    let app = app("like-git");
    // As a diff writes them, these start `+++ b/`, `+commit `, and `+@@`.
    let text = format!(
        "++ b/.env\ncommit 0000\n@@ -1 +900 @@\ndiff --git a/x b/.env\n{}",
        line(1)
    );
    let commit = app.commit("notes.py", &text);
    app.commit("notes.py", "");
    let report = app.read();
    let title = &one(&report).title;
    assert!(title.contains("`notes.py`, line 5"), "{title}");
    assert!(title.contains(&commit[..8]), "{title}");
}

#[test]
fn a_key_s_line_is_counted_right_past_lines_the_commit_did_not_change() {
    if no_git() {
        return;
    }
    let app = app("apart");
    // This setting has git show the lines between two changes, as if they were one change.
    git(&app.dir, &["config", "diff.interHunkContext", "9"]);
    app.commit("a.py", "a\nb\nc\nd\n");
    app.commit("a.py", &format!("x\nb\nc\n{}", line(1)));
    let shown = git(&app.dir, &["show", "--unified=0", "--format="]);
    assert!(shown.contains("\n b\n c\n"), "the setup: {shown}");
    app.commit("a.py", "a\n");
    let title = one(&app.read()).title.clone();
    assert!(title.contains("`a.py`, line 4"), "{title}");
}

#[test]
fn what_another_check_answers_for_or_says_nothing_is_left_out() {
    if no_git() {
        return;
    }
    let app = app("left-out");
    // A secrets file is `config.secrets-file-committed`'s; installed code is nobody's.
    app.write(".env", &line(1));
    app.write("node_modules/x/index.js", &line(2));
    // A stock password, and a message under a password's name.
    let stock = ["postgres", "postgres"].join(":");
    app.write("db.py", &format!("URL = \"postgresql://{stock}@db/app\"\n"));
    app.write(
        "words.py",
        "WRONG_PASSWORD = \"Your current password is not right.\"\n",
    );
    // A test's password made of words, as the scan of the app's files treats one.
    app.commit(
        "tests/test_a.py",
        &format!("PASSWORD = \"{}\"\n", "violet-canoe-marble-ledger"),
    );
    git(&app.dir, &["rm", "-qr", "--cached", "."]);
    for gone in [".env", "node_modules", "db.py", "words.py", "tests"] {
        let path = app.dir.join(gone);
        if path.is_dir() {
            std::fs::remove_dir_all(path).unwrap();
        } else {
            std::fs::remove_file(path).unwrap();
        }
    }
    app.commit("app.py", "print('hello')\n");
    let report = app.read();
    assert!(report.findings.is_empty(), "{report:?}");
    assert_eq!(report.passed.len(), 1);
    // The settings of an editor are read, as the scan of the app's files reads them.
    app.commit(".vscode/settings.json", &line(3));
    app.commit(".vscode/settings.json", "");
    // A real key in a test counts, and is listed with test code.
    app.commit("tests/test_a.py", &line(4));
    app.commit("tests/test_a.py", "");
    let report = app.read();
    let marked: Vec<bool> = report.findings.iter().map(|f| f.marked_test_code).collect();
    assert_eq!(marked, [false, true], "{report:?}");
}

#[test]
fn an_app_in_a_folder_of_a_larger_repository_is_read_for_its_own_files() {
    if no_git() {
        return;
    }
    let app = app("subfolder");
    app.write("shop/settings.py", &line(1));
    app.commit("other/settings.py", &line(2));
    app.write("shop/settings.py", "");
    app.commit("other/settings.py", "");
    let shop = App {
        dir: app.dir.join("shop"),
        _folder: Scratch::unmade("sv-key-history-none"),
    };
    let report = shop.read();
    let title = &one(&report).title;
    assert!(title.contains("`settings.py`, line 1"), "{title}");
    assert!(one(&report).secret.as_ref().is_some());
}

#[test]
fn a_clean_history_credits_nothing_and_says_what_was_read() {
    if no_git() {
        return;
    }
    let app = app("clean");
    git(&app.dir, &["checkout", "-qb", "side"]);
    app.commit("b.py", "y = 2\n");
    git(&app.dir, &["checkout", "-q", "main"]);
    app.commit("c.py", "z = 3\n");
    git(&app.dir, &["merge", "-q", "--no-ff", "-m", "merge", "side"]);
    // The merge added nothing of its own, so it is not one of the commits read.
    let report = app.read();
    assert!(report.findings.is_empty() && report.not_assessed.is_empty());
    assert_eq!(report.passed.len(), 1);
    assert_eq!(report.passed[0].check_id, RULE);
    assert!(
        report.passed[0].requirement_ids.is_empty(),
        "no requirement"
    );
    assert!(format!("{:?}", report.passed[0]).contains("3 commit(s)"));
}

#[test]
fn a_history_read_in_part_or_not_at_all_is_never_said_to_be_clean() {
    if no_git() {
        return;
    }
    // Not a repository, and one with no commits.
    let folder = Scratch::new(format!("sv-key-history-none-{}", std::process::id()));
    let bare = App {
        dir: folder.to_path_buf(),
        _folder: folder,
    };
    assert!(why(&bare.read()).contains("not a git repository"));
    git(&bare.dir, &["init", "-q", "-b", "main"]);
    assert!(why(&bare.read()).contains("Nothing in this folder has been committed yet"));

    let app = app("in-part");
    app.commit("a.py", &line(1));
    app.commit("a.py", "");
    app.commit("b.py", &"z = 3\n".repeat(200));
    app.commit("c.py", "w = 4\n");
    one(&app.read());
    // Each limit by itself, met before the commit that holds the key.
    let short = [
        Limits {
            commits: 1,
            ..LIMITS
        },
        Limits {
            text: 100,
            ..LIMITS
        },
        Limits { all: 400, ..LIMITS },
    ];
    for limits in short {
        let report = app.read_within(limits);
        assert!(why(&report).contains("Only the newest"), "{limits:?}");
    }
    // Met after it, the key is reported, and so is that there may be more.
    let report = app.read_within(Limits {
        commits: 4,
        ..LIMITS
    });
    let said = &one(&report).description;
    assert!(said.contains("Only the newest 4 commit(s)"), "{said}");
    // Every commit there is, and no more, is not a limit met.
    let all = Limits {
        commits: 5,
        ..LIMITS
    };
    assert!(
        !one(&app.read_within(all))
            .description
            .contains("Only the newest")
    );

    // A shallow copy.
    let shallow = app.dir.with_file_name("shallow");
    let from = format!("file://{}", app.dir.display());
    git(
        &app.dir,
        &["clone", "-q", "--depth=1", &from, shallow.to_str().unwrap()],
    );
    let shallow = App {
        dir: shallow,
        _folder: Scratch::unmade("sv-key-history-none"),
    };
    assert!(why(&shallow.read()).contains("a shallow copy"));
}

#[test]
fn a_history_git_cannot_read_through_is_said_to_be_unread() {
    if no_git() {
        return;
    }
    let app = app("damaged");
    let commit = app.commit("a.py", "a = 1\n");
    app.commit("a.py", "a = 2\n");
    let object = app
        .dir
        .join(".git/objects")
        .join(&commit[..2])
        .join(&commit[2..]);
    std::fs::remove_file(&object).expect("the setup: the commit is a loose object");
    assert!(why(&app.read()).contains("could not read this repository's whole history"));
}

#[test]
fn a_line_longer_than_is_kept_is_read_to_that_length_and_the_next_from_its_start() {
    if no_git() {
        return;
    }
    let app = app("long-line");
    app.commit(
        "a.js",
        &format!("{}{}{}", line(1).trim(), " ".repeat(500), line(2)),
    );
    app.commit("a.js", &line(3));
    app.commit("a.js", "");
    let limits = Limits {
        line: 200,
        ..LIMITS
    };
    let report = app.read_within(limits);
    let titles: Vec<&str> = report.findings.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert_eq!(app.read().findings.len(), 3, "the setup: three in all");
}

#[test]
fn text_no_rule_reads_uses_up_none_of_the_limit() {
    if no_git() {
        return;
    }
    let app = app("unread-text");
    app.commit("a.py", &line(1));
    app.commit("a.py", "");
    app.commit("node_modules/x/index.js", &"x = 1;\n".repeat(300));
    let limits = Limits {
        text: 200,
        ..LIMITS
    };
    one(&app.read_within(limits));
    // The same text where it is read does: the setup is more than the limit.
    app.commit("index.js", &"x = 1;\n".repeat(300));
    let said = why(&app.read_within(limits)).to_owned();
    // And the commit it ran out in is not counted among those read.
    assert!(said.contains("Only the newest 0 commit(s)"), "{said}");
}

#[test]
fn a_commit_shown_as_another_with_git_replace_is_read_as_it_is() {
    if no_git() {
        return;
    }
    let app = app("replaced");
    let holds = app.commit("a.py", &line(1));
    let clean = app.commit("a.py", "");
    git(&app.dir, &["replace", &holds, &clean]);
    let shown = git(&app.dir, &["log", "-p", "main"]);
    assert!(!shown.contains(&key(1)), "the setup: git shows the other");
    let report = app.read();
    assert!(one(&report).title.contains(&holds[..8]), "{report:?}");
}

#[test]
fn two_keys_added_on_one_line_are_two_findings_a_person_can_answer_one_at_a_time() {
    if no_git() {
        return;
    }
    let app = app("one-line");
    app.commit(
        "a.py",
        &format!("KEYS = [\"{}\", \"{}\"]\n", key(1), key(2)),
    );
    app.commit("a.py", "");
    let mut report = app.read();
    crate::review::fill_fingerprints(&app.dir, &mut report.findings);
    let names: std::collections::BTreeSet<&str> = report
        .findings
        .iter()
        .map(|f| f.fingerprint.as_str())
        .collect();
    assert_eq!((report.findings.len(), names.len()), (2, 2), "{report:?}");
    assert!(names.iter().all(|name| !name.is_empty()));
    let second = report.findings[1].fingerprint.clone();
    // The first put back in a file, where the scan of the app's files reports it: the second is known as it was.
    app.commit("b.py", &line(1));
    let mut report = app.read();
    crate::review::fill_fingerprints(&app.dir, &mut report.findings);
    assert_eq!(one(&report).fingerprint, second);
}

#[test]
fn the_check_of_an_app_s_settings_runs_it() {
    if no_git() {
        return;
    }
    let app = app("run");
    app.commit("settings.py", &line(1));
    app.commit("settings.py", "");
    let report = crate::config::check_dir(&app.dir);
    let ours = |f: &&Finding| f.rule_id == RULE;
    assert_eq!(report.findings.iter().filter(ours).count(), 1, "{report:?}");
}

#[path = "key_in_history_stash_tests.rs"]
mod stash_tests;
