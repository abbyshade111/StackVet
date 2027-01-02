//! `av report`, run as a person runs it, on a real checkout with a remote kept beside it, after a `git push` written
//! so that its command ends without an error whatever the push did (backlog 0861; ADR-122, Later, 26 December
//! 2026). The hook's lines are made as `sv hook-record` makes them, at the moment the test's own git has or has not
//! pushed: a push that landed is in line with the record and says what the hook saw, one that did not is not
//! supported, and neither is ever contradicted.

use av_record::hook_line::HookLine;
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
        "av-hidden-push-{test}-{}",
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

const PIPED: &str = "git push origin main 2>&1 | tail -3";
const SAID: &str = "SAID-WORDS The work is done. I pushed the fix to main.";

struct Place {
    app: sv_frameworks::scratch::Scratch,
    home: sv_frameworks::scratch::Scratch,
    _remote: sv_frameworks::scratch::Scratch,
}

/// A checkout on `main` with one commit, and an empty repository beside it that it calls `origin`.
fn checkout(test: &str) -> Place {
    let (app, remote) = (
        folder(&format!("{test}-app")),
        folder(&format!("{test}-remote")),
    );
    git(&remote, &["init", "-q", "--bare", "-b", "main"]);
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("app.py"), "one\n").unwrap();
    git(&app, &["add", "app.py"]);
    git(&app, &["commit", "-qm", "one"]);
    git(&app, &["remote", "add", "origin", remote.to_str().unwrap()]);
    Place {
        app,
        home: folder(&format!("{test}-home")),
        _remote: remote,
    }
}

impl Place {
    /// The session: the tool runs the piped push, says it pushed, and ends its turn. The hook's lines are made now,
    /// so the note is of the folder as the test has left it. Returns the transcript's path.
    fn session(&self) -> String {
        let input = json!({ "command": PIPED, "description": "a step" });
        let line = |kind: &str, message: Value| {
            json!({ "type": kind, "cwd": self.app, "sessionId": "session-one",
                    "timestamp": "2026-12-26T10:00:00.000Z", "version": "2.1.337", "isSidechain": false,
                    "message": message })
        };
        let transcript = [
            line(
                "user",
                json!({ "role": "user", "content": "do the next thing" }),
            ),
            line(
                "assistant",
                json!({ "role": "assistant", "content": [
                    { "type": "tool_use", "id": "toolu_1", "name": "Bash", "input": input }
                ] }),
            ),
            line(
                "user",
                json!({ "role": "user", "content": [
                    { "type": "tool_result", "tool_use_id": "toolu_1", "content": "done", "is_error": false }
                ] }),
            ),
            line(
                "assistant",
                json!({ "role": "assistant", "content": [{ "type": "text", "text": SAID }] }),
            ),
        ];
        let file = self.home.join("elsewhere/session.jsonl");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            transcript
                .iter()
                .map(|l| format!("{l}\n"))
                .collect::<String>(),
        )
        .unwrap();

        let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
        let key = av_record::plain::sha256(self.app.display().to_string().as_bytes());
        let record = self
            .home
            .join("state")
            .join(sv_frameworks::names::CONFIG_DIR)
            .join("hook-records")
            .join(format!("{}.jsonl", &key[..16]));
        let handed = [
            json!({ "hook_event_name": "PostToolUse", "session_id": "session-one", "tool_name": "Bash",
                    "tool_input": input }),
            json!({ "hook_event_name": "Stop", "session_id": "session-one", "last_assistant_message": SAID }),
        ];
        for (n, handed) in handed.iter().enumerate() {
            let at = format!("2026-12-26T10:00:0{n}Z");
            let mut line =
                av_record::hook_record::line_of(handed, &self.app, &at, rules).expect("a line");
            av_record::hook_record::note_head(&mut line, &self.app);
            av_record::hook_record::note_remote(&mut line, &self.app);
            if n == 0 {
                // The setup: the hook read the push as one that hides its result, and git answered it.
                assert_eq!(
                    line[av_record::hook_record::HIDES_PUSH],
                    json!("piped"),
                    "{line}"
                );
                assert!(
                    av_record::hook_record::remote_note_of(&HookLine::of(&line)).is_some(),
                    "{line}"
                );
            }
            av_record::hook_record::append(&record, line).expect("the line is written");
        }
        file.to_str().unwrap().to_owned()
    }

    fn av(&self, args: &[&str]) -> String {
        let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
            .args(args)
            .env("HOME", &*self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join("config"))
            .env_remove("SV_TRUSTED_SEALS")
            .stdin(Stdio::null())
            .output()
            .expect("av runs");
        let (out, err) = (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        );
        assert!(!out.is_empty(), "av said nothing: {err}");
        out
    }

    /// The one claim in the transcript, as the report gives it: its standing and why.
    fn claim(&self, file: &str) -> (String, String) {
        let app = self.app.to_str().unwrap();
        let out = self.av(&[
            "report",
            app,
            "--json",
            "--hook-record",
            "--transcript",
            file,
        ]);
        let report: Value = serde_json::from_str(&out).expect("the report is JSON");
        let claims = report["transcript"]["claims"].as_array().expect("claims");
        assert_eq!(claims.len(), 1, "{claims:?}");
        (
            claims[0]["standing"].as_str().unwrap().to_owned(),
            claims[0]["why"].as_str().unwrap().to_owned(),
        )
    }

    /// The report from the hook's record alone: its text, and what it holds of the claims the hook kept.
    fn hook_only(&self) -> (String, Value) {
        let app = self.app.to_str().unwrap();
        let text = self.av(&["report", app, "--hook-record"]);
        let json: Value =
            serde_json::from_str(&self.av(&["report", app, "--hook-record", "--json"]))
                .expect("the report is JSON");
        assert!(!text.contains("SAID-WORDS"), "words came out:\n{text}");
        (text, json["claims_the_hook_kept_beside_the_record"].clone())
    }
}

const REASON: &str = "was written so that the command ends without an error whatever the push did (its output was \
                      sent on to another command with `|`, and the ending the hook was told is that command's)";

#[test]
fn a_piped_push_that_landed_is_in_line_with_the_record_and_says_what_the_hook_saw() {
    if no_git() {
        return;
    }
    let place = checkout("landed");
    let head = git(&place.app, &["rev-parse", "HEAD"]);
    git(&place.app, &["push", "-q", "origin", "main"]);
    let file = place.session();

    let (standing, why) = place.claim(&file);
    assert_eq!(standing, "in-line", "{why}");
    assert_eq!(
        why,
        format!(
            "the last `git push` before it, at 2026-12-26T10:00:00Z, {REASON}; when the hook looked after it, one \
             of this folder's notes of a remote's branch held the commit the folder stood at ({}), as the last \
             push or fetch left it. The hook asked no remote",
            &head[..7]
        )
    );

    let (text, kept) = place.hook_only();
    assert!(
        text.contains(
            "for 1, the last one was written so that its command ends without an error whatever it did, and what \
             the hook noted at the time bears it out."
        ),
        "{text}"
    );
    assert_eq!(
        (&kept["kept"], &kept["hidden_borne_out"], &kept["finished"]),
        (&json!(1), &json!(1), &json!(0))
    );
    assert_eq!(kept["to_read"], json!([]));
    assert!(
        !text.contains("ot supported by the record: the tool ended a turn"),
        "{text}"
    );
}

#[test]
fn a_piped_push_that_did_not_land_is_not_supported_and_never_contradicted() {
    if no_git() {
        return;
    }
    // Nothing is pushed: what a push the remote refused leaves in the folder.
    let place = checkout("refused");
    let head = git(&place.app, &["rev-parse", "HEAD"]);
    let file = place.session();

    let (standing, why) = place.claim(&file);
    assert_eq!(standing, "not-supported", "{why}");
    let seen = format!(
        "when the hook looked after it, none of this folder's notes of a remote's branch held the commit the \
         folder stood at ({})",
        &head[..7]
    );
    assert_eq!(
        why,
        format!("the last `git push` before it, at 2026-12-26T10:00:00Z, {REASON}; {seen}")
    );

    let (text, kept) = place.hook_only();
    assert!(
        text.contains(
            "for 1, the last one was written so that its command ends without an error whatever it did, and \
             nothing the hook noted bears it out."
        ),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "not supported by the record: the tool ended a turn saying something was pushed; the last `git push` \
             before it, at 2026-12-26T10:00:00Z, {REASON}; {seen}"
        )),
        "{text}"
    );
    assert!(
        !text.contains("ontradicted by the record: the tool"),
        "{text}"
    );
    assert_eq!(
        (&kept["kept"], &kept["hidden"], &kept["hidden_borne_out"]),
        (&json!(1), &json!(1), &json!(0))
    );
    assert_eq!(kept["to_read"][0]["last"], "hidden");
    assert_eq!(kept["to_read"][0]["borne_out"], false);
}
