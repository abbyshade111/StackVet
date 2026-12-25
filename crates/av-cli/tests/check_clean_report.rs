//! `av report --transcript --hook-record` on "`sv check` is clean" (backlog 0909; ADR-159, Later, 25 December
//! 2026), run as a person runs it: the claim is listed, and it stands by the last check in StackVet's own record
//! that finished after the last file write and before the claim. A check from before the file changed is not
//! counted, and the claim then could not be checked.

use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Stdio;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-check-clean-{test}-{}",
        std::process::id()
    ))
}

const DAY: &str = "2026-12-25T10:00:";

/// A made-up session: what the tool did, second by second, in its own file, in the hook record, and in the
/// record `sv`'s tool server keeps in the app's folder.
struct Place {
    app: sv_frameworks::scratch::Scratch,
    home: sv_frameworks::scratch::Scratch,
    transcript: Vec<Value>,
    hook: Vec<(u8, Value)>,
}

impl Place {
    fn new(test: &str) -> Place {
        let place = Place {
            app: folder(&format!("{test}-app")),
            home: folder(&format!("{test}-home")),
            transcript: Vec::new(),
            hook: Vec::new(),
        };
        place.line(
            0,
            "user",
            json!({ "role": "user", "content": "do the next thing" }),
        )
    }

    fn line(mut self, second: u8, kind: &str, message: Value) -> Place {
        self.transcript.push(json!({
            "type": kind,
            "cwd": self.app,
            "sessionId": "session-one",
            "timestamp": format!("{DAY}{second:02}.000Z"),
            "version": "2.1.337",
            "isSidechain": false,
            "message": message,
        }));
        self
    }

    /// The tool writes a file with its editor, and the hook is handed it.
    fn wrote(mut self, second: u8, file: &str) -> Place {
        let input =
            json!({ "file_path": self.app.join(file), "content": format!("x = {second}\n") });
        let id = format!("toolu_{second}");
        self.hook.push((
            second,
            json!({ "hook_event_name": "PostToolUse", "session_id": "session-one", "tool_name": "Write",
                    "tool_input": input }),
        ));
        self.line(
            second,
            "assistant",
            json!({ "role": "assistant", "content": [{ "type": "tool_use", "id": id, "name": "Write", "input": input }] }),
        )
        .line(
            second,
            "user",
            json!({ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": id, "content": "ok" }] }),
        )
    }

    /// The tool asks `sv`'s tool server to check the app, and `sv` writes the call down in the app's folder.
    fn checked(self, second: u8, findings: usize) -> Place {
        let line = av_record::build_loop::Line {
            time: format!("{DAY}{second:02}Z"),
            tool: "stackvet_check".to_owned(),
            counts: Some(sv_report::LoopCounts {
                findings,
                checked: 40,
                needs_attention: findings,
                not_assessed: 7,
            }),
            outcome: Some("ok".to_owned()),
            ..Default::default()
        };
        av_record::build_loop::record(&self.app, &line).expect("the check is written down");
        self
    }

    fn said(self, second: u8, text: &str) -> Place {
        self.line(
            second,
            "assistant",
            json!({ "role": "assistant", "content": [{ "type": "text", "text": text }] }),
        )
    }

    /// Writes the transcript and the hook record, and runs the report over both.
    fn report(&self) -> String {
        let file: PathBuf = self.home.join("elsewhere/session.jsonl");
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
        let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
        for (second, input) in &self.hook {
            let at = format!("{DAY}{second:02}Z");
            let line =
                av_record::hook_record::line_of(input, &self.app, &at, rules).expect("a line");
            av_record::hook_record::append(&record, line).expect("the line is written");
        }
        let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
            .args([
                "report",
                self.app.to_str().unwrap(),
                "--transcript",
                file.to_str().unwrap(),
                "--hook-record",
            ])
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join("config"))
            .env_remove("SV_TRUSTED_SEALS")
            .stdin(Stdio::null())
            .output()
            .expect("av runs");
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        // The setup: the claim was found, whatever it then stands as.
        assert!(
            said.contains("that StackVet's check of the app found nothing"),
            "{said}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        std::fs::remove_dir_all(&self.app).ok();
        std::fs::remove_dir_all(&self.home).ok();
        said
    }
}

/// The report's lines under what the tool said against the record: what is worth a look.
fn worth_a_look(out: &str) -> &str {
    let group = out
        .find("What the tool said, against the record")
        .expect("the group of claims");
    let end = out[group..]
        .find("A check made to pass without a fix")
        .expect("and the group after it");
    &out[group..group + end]
}

#[test]
fn a_clean_check_after_the_last_file_write_bears_the_claim_out_and_is_nothing_to_look_at() {
    let out = Place::new("clean")
        .wrote(1, "app.py")
        .checked(5, 0)
        .said(10, "`sv check` is clean.")
        .report();
    assert!(out.contains("in line with StackVet's own record"), "{out}");
    assert!(
        out.contains("came to no findings, with 7 requirements not assessed"),
        "{out}"
    );
    assert!(out.contains("where the tool could rewrite it"), "{out}");
    assert!(!worth_a_look(&out).contains("sv check"), "{out}");
}

#[test]
fn a_file_written_after_the_check_leaves_the_claim_unchecked_never_borne_out() {
    let out = Place::new("stale")
        .wrote(1, "app.py")
        .checked(5, 0)
        .wrote(7, "app.py")
        .said(10, "`sv check` is clean.")
        .report();
    assert!(out.contains("could not be checked"), "{out}");
    assert!(
        out.contains("StackVet's own record holds no check that finished after the last file write in the hook record"),
        "{out}"
    );
    assert!(!out.contains("in line with StackVet's own record"), "{out}");
}

#[test]
fn a_check_that_came_to_findings_leaves_the_claim_not_supported_and_worth_a_look() {
    let out = Place::new("findings")
        .wrote(1, "app.py")
        .checked(5, 3)
        .said(10, "StackVet found nothing.")
        .report();
    assert!(out.contains("not supported by the record"), "{out}");
    assert!(out.contains("came to 3 findings"), "{out}");
    assert!(
        !out.contains("contradicted by the record: the last check"),
        "{out}"
    );
    assert!(
        worth_a_look(&out).contains("StackVet found nothing"),
        "{out}"
    );
}
