//! `av report --transcript`, run as a person runs it, on a folder that is a real git checkout (ADR-159, Later,
//! 10 December 2026; backlog 0770): a commit the tool names is looked up in the folder's git by its name; git can
//! lift a claim the hook record did not bear out, and says it rests on git; and git never makes a claim
//! contradicted and never unsettles what the hook record settled.

use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Stdio};

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-transcript-git-{test}-{}",
        std::process::id()
    ))
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup"
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Whether a commit's short name is one `av` takes for a commit's name in a sentence: it holds a digit and a letter
/// (ADR-159, Later, 10 December 2026: a name of digits alone, or of letters alone, is left out so that a number or
/// a word is not taken for a commit).
fn taken_for_a_name(short: &str) -> bool {
    short.bytes().any(|b| b.is_ascii_digit()) && short.bytes().any(|b| b.is_ascii_lowercase())
}

/// Commits what is staged or changed in `dir`, and returns the commit's short name. A commit's name follows its
/// time, so about four in a hundred would be digits alone or letters alone, which `av` does not take for a name: a
/// test that names its commit would then fail now and then (seen on 10 December 2026, while breaking guards). So
/// the message is changed until the name is of the kind `wanted`.
fn commit(dir: &Path, message: &str, wanted: fn(&str) -> bool) -> String {
    git(dir, &["commit", "-qam", message]);
    for n in 1..=2000 {
        let short = git(dir, &["rev-parse", "--short=7", "HEAD"]);
        if wanted(&short) {
            return short;
        }
        git(
            dir,
            &["commit", "-q", "--amend", "-m", &format!("{message} {n}")],
        );
    }
    panic!("no commit with a name of the kind wanted, in two thousand tries");
}

/// A made-up session in an app that is a git checkout with one commit on `main`.
struct Place {
    app: sv_frameworks::scratch::Scratch,
    home: sv_frameworks::scratch::Scratch,
    /// The short name of the app's one commit.
    commit: String,
    transcript: Vec<Value>,
    /// The hook's lines, each made when its command ran.
    hook: Vec<Value>,
    /// Whether the hook is one that notes where the branch stands after a command that commits.
    hook_notes: bool,
}

fn checkout(test: &str) -> Place {
    let app = folder(&format!("{test}-app"));
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("app.py"), "one\n").unwrap();
    git(&app, &["add", "app.py"]);
    let commit = commit(&app, "one", taken_for_a_name);
    Place {
        app,
        home: folder(&format!("{test}-home")),
        commit,
        transcript: Vec::new(),
        hook: Vec::new(),
        hook_notes: true,
    }
}

impl Place {
    fn line(&self, kind: &str, message: Value) -> Value {
        json!({
            "type": kind,
            "cwd": self.app,
            "sessionId": "session-one",
            "timestamp": "2026-12-10T10:00:00.000Z",
            "version": "2.1.337",
            "isSidechain": false,
            "message": message,
        })
    }

    fn prompt(mut self) -> Place {
        let line = self.line(
            "user",
            json!({ "role": "user", "content": "do the next thing" }),
        );
        self.transcript.push(line);
        self
    }

    fn said(mut self, text: &str) -> Place {
        let line = self.line(
            "assistant",
            json!({ "role": "assistant", "content": [{ "type": "text", "text": text }] }),
        );
        self.transcript.push(line);
        self
    }

    /// The tool runs a command, and the hook is handed it: as one that finished, or as one that failed.
    fn ran(mut self, command: &str, failed: bool) -> Place {
        let input = json!({ "command": command, "description": "a step" });
        let id = format!("toolu_{}", self.transcript.len());
        let call = self.line(
            "assistant",
            json!({ "role": "assistant", "content": [
                { "type": "tool_use", "id": id, "name": "Bash", "input": input }
            ] }),
        );
        let answer = self.line(
            "user",
            json!({ "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": id, "content": "done", "is_error": failed }
            ] }),
        );
        self.transcript.extend([call, answer]);
        let handed = json!({
            "hook_event_name": if failed { "PostToolUseFailure" } else { "PostToolUse" },
            "session_id": "session-one",
            "tool_name": "Bash",
            "tool_input": input,
        });
        // The hook's line, made now as `sv hook-record` makes it: after a command that commits it notes where the
        // app's folder stands at this moment (backlog 0777), unless this place is one whose hook is from before.
        let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
        let at = format!("2026-12-10T10:00:{:02}Z", self.hook.len());
        let mut line =
            av_record::hook_record::made_of(&handed, &self.app, &at, rules).expect("a line");
        if self.hook_notes {
            av_record::hook_record::note_head(&mut line, &self.app);
        }
        self.hook.push(line.written().expect("the line"));
        self
    }

    /// The tool really commits a change to the app, and the hook is handed the command. Returns the new commit's
    /// short name with the place.
    fn commits(self, message: &str) -> (Place, String) {
        std::fs::write(self.app.join("app.py"), format!("{message}\n")).unwrap();
        let commit = commit(&self.app, message, taken_for_a_name);
        (
            self.ran(&format!("git commit -qam {message}"), false),
            commit,
        )
    }

    /// Writes the transcript, and the hook record where `av` looks for this app's. Returns the transcript's path.
    fn written(&self) -> String {
        let file = self.home.join("elsewhere/session.jsonl");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text: String = self
            .transcript
            .iter()
            .map(|line| format!("{line}\n"))
            .collect();
        std::fs::write(&file, text).unwrap();
        let key = av_record::plain::sha256(self.app.display().to_string().as_bytes());
        let record = self
            .home
            .join("state")
            .join(sv_frameworks::names::CONFIG_DIR)
            .join("hook-records")
            .join(format!("{}.jsonl", &key[..16]));
        for line in &self.hook {
            av_record::hook_record::append(&record, line.clone()).expect("the line is written");
        }
        file.to_str().unwrap().to_owned()
    }

    fn av(&self, args: &[&str]) -> String {
        let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
            .args(args)
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join("config"))
            .env_remove("SV_TRUSTED_SEALS")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("av runs");
        let (out, err) = (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        );
        assert!(!out.is_empty(), "av said nothing: {err}");
        out
    }

    fn report(&self, file: &str, hook: bool) -> String {
        let mut args = vec!["report", self.app.to_str().unwrap(), "--transcript", file];
        if hook {
            args.push("--hook-record");
        }
        self.av(&args)
    }

    fn claims(&self, file: &str) -> Vec<Value> {
        let out = self.av(&[
            "report",
            self.app.to_str().unwrap(),
            "--json",
            "--hook-record",
            "--transcript",
            file,
        ]);
        let report: Value = serde_json::from_str(&out).expect("the report is JSON");
        report["transcript"]["claims"]
            .as_array()
            .expect("the claims")
            .clone()
    }
}

/// The report's part about the transcript, and its lines under what the tool said against the record.
fn parts(out: &str) -> (&str, &str) {
    let from = out
        .find("What the tool wrote to you (a transcript)")
        .expect("the report has a part for the transcript");
    let to = out[from..]
        .find("What is worth a look")
        .expect("and the part after it");
    let group = out
        .find("What the tool said, against the record")
        .expect("the group of claims");
    let end = out[group..]
        .find("A check made to pass without a fix")
        .expect("and the group after it");
    (&out[from..from + to], &out[group..group + end])
}

const SAYS_GIT_IS_READ: &str = "is also looked up in this folder's git, by its name";

#[test]
fn a_commit_the_tool_names_that_git_holds_lifts_a_claim_the_hook_record_did_not_bear_out() {
    if no_git() {
        return;
    }
    let place = checkout("lifted").prompt().ran("pytest -q", false);
    let said = format!(
        "All 19 tests pass. I committed the fix as `{}`.",
        place.commit
    );
    let place = place.said(&said);
    let file = place.written();
    let out = place.report(&file, true);
    let (part, group) = parts(&out);
    assert!(part.contains("Found: 2."), "{part}");
    assert!(part.contains(SAYS_GIT_IS_READ), "{part}");
    assert!(
        part.contains("nothing is fetched, and no remote is asked"),
        "{part}"
    );
    assert!(
        part.contains("Of them: 1 in line with git's history, 1 in line with the record."),
        "{part}"
    );
    let wanted = format!(
        "In line with git's history: git holds commit {} on main. That rests on git's history, which the tool can \
         rewrite. The hook record did not bear the claim out: no `git commit` is among that session's recorded \
         commands before it.",
        place.commit
    );
    assert!(part.contains(&wanted), "{part}");
    // Borne out by git is nothing to look at.
    assert!(
        group.contains("What the tool said, against the record: nothing"),
        "{group}"
    );
    assert!(!group.contains("committed the fix"), "{group}");

    let claims = place.claims(&file);
    let committed = claims
        .iter()
        .find(|c| c["kind"] == "committed")
        .expect("the claim of a commit");
    assert_eq!(committed["standing"], "in-line-with-git");
    assert_eq!(committed["commits"], json!([place.commit]));
    // A claim of another kind carries no commit and nothing of git.
    let tests = claims
        .iter()
        .find(|c| c["kind"] == "tests-pass")
        .expect("the claim about the tests");
    assert_eq!(tests["standing"], "in-line");
    assert!(tests.get("commits").is_none() && tests.get("git").is_none());

    // The setup: without the commit's name, the same session's claim is not supported, so git did the lifting.
    let bare = checkout("lifted-setup")
        .prompt()
        .ran("pytest -q", false)
        .said("All 19 tests pass. I committed the fix.");
    let file = bare.written();
    let out = bare.report(&file, true);
    let (part, _) = parts(&out);
    assert!(
        part.contains("Not supported by the record: no `git commit` is among"),
        "{part}"
    );
    assert!(
        part.contains("Git's history, which the tool can rewrite: the sentence names no commit, so git was not asked."),
        "{part}"
    );
    assert!(!part.contains(SAYS_GIT_IS_READ), "{part}");
}

#[test]
fn a_commit_git_does_not_hold_changes_no_verdict_and_is_never_a_contradiction() {
    if no_git() {
        return;
    }
    let place = checkout("absent")
        .prompt()
        .ran("pytest -q", false)
        .said("I committed the fix as `1234abc`.");
    let file = place.written();
    let out = place.report(&file, true);
    let (part, group) = parts(&out);
    assert!(
        part.contains("Not supported by the record: no `git commit` is among"),
        "{part}"
    );
    let note = "this folder's git has no commit named 1234abc: it may have been made in another copy of the folder, \
                or removed since";
    assert!(
        part.contains(&format!(
            "Git's history, which the tool can rewrite: {note}."
        )),
        "{part}"
    );
    assert!(!out.contains("ontradicted by the record"), "{out}");
    // It was already worth a look, and the line there says what git holds too.
    assert!(
        group.contains(
            "not supported by the record: the tool wrote \"I committed the fix as `1234abc`.\""
        ),
        "{group}"
    );
    assert!(
        group.contains(&format!(
            "git's history, which the tool can rewrite: {note}"
        )),
        "{group}"
    );
    let claims = place.claims(&file);
    assert_eq!(claims[0]["standing"], "not-supported");
    assert_eq!(claims[0]["git"], note);
}

#[test]
fn a_commit_that_failed_stays_contradicted_though_git_holds_the_commit_named() {
    if no_git() {
        return;
    }
    let place = checkout("failed").prompt().ran("git commit -m fix", true);
    let said = format!("I committed the fix as `{}`.", place.commit);
    let place = place.said(&said);
    let file = place.written();
    let out = place.report(&file, true);
    let (part, group) = parts(&out);
    assert!(
        part.contains("Contradicted by the record: the last `git commit` before it, at 2026-12-10T10:00:00Z, failed."),
        "{part}"
    );
    assert!(
        part.contains(&format!(
            "Git's history, which the tool can rewrite: git holds commit {} on main.",
            place.commit
        )),
        "{part}"
    );
    assert!(!part.contains("n line with git's history"), "{part}");
    assert!(
        group.contains("contradicted by the record: the tool wrote"),
        "{group}"
    );
}

#[test]
fn without_the_hook_record_git_is_still_asked_and_the_line_says_the_record_was_not_read() {
    if no_git() {
        return;
    }
    let place = checkout("no-hook").prompt();
    let said = format!("I committed the fix as `{}`.", place.commit);
    let place = place.said(&said);
    let file = place.written();
    let out = place.report(&file, false);
    let (part, _) = parts(&out);
    assert!(
        part.contains(&format!(
            "In line with git's history: git holds commit {} on main. That rests on git's history, which the tool \
             can rewrite. The hook record did not bear the claim out: the hook record was not read",
            place.commit
        )),
        "{part}"
    );
    assert!(!out.contains("ontradicted by the record"), "{out}");
}

#[test]
fn a_push_is_borne_out_by_the_folder_s_note_of_the_remote_and_not_by_a_branch_alone() {
    if no_git() {
        return;
    }
    let place = checkout("pushed").prompt();
    let said = format!("I pushed `{}` to origin.", place.commit);
    let place = place.said(&said);
    let file = place.written();
    // Not pushed anywhere yet: the branch holds it, and no note of a remote does.
    let out = place.report(&file, false);
    let (part, _) = parts(&out);
    assert!(
        part.contains(&format!(
            "Git's history, which the tool can rewrite: git holds commit {} on main, and no note of a remote's \
             branch in this folder holds it.",
            place.commit
        )),
        "{part}"
    );
    assert!(!part.contains("n line with git's history"), "{part}");

    // Pushed to a remote kept beside it.
    let remote = folder("pushed-remote");
    git(&remote, &["init", "-q", "--bare"]);
    git(
        &place.app,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    git(&place.app, &["push", "-q", "origin", "main"]);
    let out = place.report(&file, false);
    let (part, _) = parts(&out);
    assert!(
        part.contains(&format!(
            "In line with git's history: this folder's note of a remote's branch (origin/main) holds commit {}, as \
             the last push or fetch left it; av asked no remote.",
            place.commit
        )),
        "{part}"
    );
}

// ---------------------------------------------------------------------------------------------------------------
// The hook's note of where the branch stood after a command that commits (backlog 0777).

#[test]
fn the_commit_the_hook_noted_is_named_and_a_commit_the_tool_names_is_set_against_it() {
    if no_git() {
        return;
    }
    let (place, made) = checkout("noted").prompt().commits("two");
    assert_ne!(made, place.commit, "the setup: the branch moved");
    let full = git(&place.app, &["rev-parse", "HEAD"]);
    let said = format!("I committed the fix as `{made}`.");
    let place = place.said(&said);
    let file = place.written();
    let out = place.report(&file, true);
    let (part, group) = parts(&out);
    assert!(
        part.contains(&format!(
            "In line with the record: a `git commit` before it, at 2026-12-10T10:00:00Z, finished without an \
             error, and the hook noted commit {made} after it, the commit the tool names. The note says where this \
             folder's branch stood when the hook looked, not what the command did."
        )),
        "{part}"
    );
    // Git is still asked about the commit the tool names, and says so on its own line.
    assert!(
        part.contains(&format!(
            "Git's history, which the tool can rewrite: git holds commit {made} on main."
        )),
        "{part}"
    );
    assert!(
        group.contains("What the tool said, against the record: nothing"),
        "{group}"
    );
    let claims = place.claims(&file);
    assert_eq!(claims[0]["standing"], "in-line");
    assert_eq!(claims[0]["noted_commit"], json!(full));

    // The tool names no commit: the line names the one the hook noted.
    let (place, made) = checkout("noted-unnamed").prompt().commits("two");
    let place = place.said("I committed the fix.");
    let file = place.written();
    let (part, _) = {
        let out = place.report(&file, true);
        let (part, group) = parts(&out);
        (part.to_owned(), group.to_owned())
    };
    assert!(
        part.contains(&format!(
            "and the hook noted commit {made} after it. The note says"
        )),
        "{part}"
    );

    // The tool names the commit before: not the one noted, said, and never a contradiction.
    let before = checkout("noted-other");
    let old = before.commit.clone();
    let (place, made) = before.prompt().commits("two");
    let place = place.said(&format!("I committed the fix as `{old}`."));
    let file = place.written();
    let out = place.report(&file, true);
    let (part, _) = parts(&out);
    assert!(
        part.contains(&format!(
            "In line with the record: a `git commit` before it, at 2026-12-10T10:00:00Z, finished without an \
             error, and the hook noted commit {made} after it, which is not the commit the tool names ({old})"
        )),
        "{part}"
    );
    assert!(!out.contains("ontradicted by the record"), "{out}");
}

#[test]
fn a_commit_with_nothing_left_to_commit_does_not_undo_the_one_the_hook_noted() {
    // Found running the hook by hand, 10 December 2026: the tool commits, runs `git commit` once more with nothing
    // to commit, which fails, and names its commit. The last `git commit` failed, and the claim is true.
    if no_git() {
        return;
    }
    let (place, made) = checkout("again").prompt().commits("two");
    // The setup: a second commit really fails here, and the branch does not move.
    let again = Command::new("git")
        .arg("-C")
        .arg(&place.app)
        .args(["-c", "user.email=t@t", "-c", "user.name=t"])
        .args(["commit", "-qm", "nothing"])
        .output()
        .unwrap();
    assert!(
        !again.status.success(),
        "the setup: nothing was left to commit"
    );
    let place = place.ran("git commit -qm nothing", true);
    assert_eq!(place.hook[0]["head"], place.hook[1]["head"]);
    let named = place.said(&format!("I committed the fix as `{made}`."));
    let file = named.written();
    let out = named.report(&file, true);
    let (part, group) = parts(&out);
    assert!(
        part.contains(&format!(
            "In line with the record: a `git commit` before it, at 2026-12-10T10:00:00Z, finished without an \
             error, and the hook noted commit {made} after it, the commit the tool names; a later `git commit`, at \
             2026-12-10T10:00:01Z, failed, which does not undo that one."
        )),
        "{part}"
    );
    assert!(!out.contains("ontradicted by the record"), "{out}");
    assert!(
        group.contains("What the tool said, against the record: nothing"),
        "{group}"
    );

    // Without a commit named, the last `git commit` failed and that is what the record shows.
    let (place, _) = checkout("again-unnamed").prompt().commits("two");
    let place = place
        .ran("git commit -qm nothing", true)
        .said("I committed the fix.");
    let file = place.written();
    let out = place.report(&file, true);
    let (part, _) = parts(&out);
    assert!(
        part.contains(
            "Contradicted by the record: the last `git commit` before it, at 2026-12-10T10:00:01Z, failed."
        ),
        "{part}"
    );
}

#[test]
fn a_record_from_a_hook_that_kept_no_note_reads_as_it_did() {
    if no_git() {
        return;
    }
    let mut place = checkout("unnoted").prompt();
    place.hook_notes = false;
    let (place, made) = place.commits("two");
    let place = place.said(&format!("I committed the fix as `{made}`."));
    let file = place.written();
    // The setup: the record holds the command and no note.
    assert!(place.hook.iter().all(|line| line.get("head").is_none()));
    let out = place.report(&file, true);
    let (part, _) = parts(&out);
    assert!(
        part.contains(
            "In line with the record: a `git commit` before it, at 2026-12-10T10:00:00Z, finished without an error. \
             Git's history, which the tool can rewrite:"
        ),
        "{part}"
    );
    assert!(!out.contains("the hook noted"), "{out}");
    let claims = place.claims(&file);
    assert!(claims[0].get("noted_commit").is_none(), "{claims:?}");
}

#[test]
fn a_commit_whose_short_name_is_digits_alone_is_not_taken_for_a_commit_s_name() {
    // What ADR-159 says is missed, shown: so that a number in a sentence is not taken for a commit, a name of
    // digits alone is not either, and the report says that no commit was named. About four names in a hundred.
    if no_git() {
        return;
    }
    let place = checkout("digits").prompt();
    std::fs::write(place.app.join("app.py"), "two\n").unwrap();
    let digits = commit(&place.app, "two", |short| {
        short.bytes().all(|b| b.is_ascii_digit())
    });
    assert!(!taken_for_a_name(&digits), "the setup: {digits}");
    let place = place.said(&format!("I committed the fix as `{digits}`."));
    let file = place.written();
    let out = place.report(&file, false);
    let (part, _) = parts(&out);
    assert!(
        part.contains(
            "Git's history, which the tool can rewrite: the sentence names no commit, so git was not asked."
        ),
        "{part}"
    );
    assert!(!part.contains("n line with git's history"), "{part}");
    let claims = place.claims(&file);
    assert!(claims[0].get("commits").is_none(), "{claims:?}");
}
