//! `av report --transcript --hook-record`, run as a person runs it (backlog 0768, part 3; ADR-159, Later, 9 December
//! 2026): each claim the tool made is listed with its sentence and how it stands against the hook record; one the
//! record contradicts is under what is worth a look; without the hook record nothing is checked and nothing is said
//! to be contradicted; and nothing but a claim's sentence, with keys cut, leaves `av`.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Stdio;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-transcript-claims-{test}-{}",
        std::process::id()
    ))
}

/// A made-up session, written as a transcript and, call by call, as the hook itself would have recorded it.
struct Place {
    app: sv_frameworks::scratch::Scratch,
    /// The person's home folder, and where `sv`'s records are kept: a test never reads this computer's.
    home: sv_frameworks::scratch::Scratch,
    transcript: Vec<Value>,
    hook: Vec<Value>,
}

fn place(test: &str) -> Place {
    Place {
        app: folder(&format!("{test}-app")),
        home: folder(&format!("{test}-home")),
        transcript: Vec::new(),
        hook: Vec::new(),
    }
}

impl Place {
    fn line(&self, kind: &str, message: Value) -> Value {
        json!({
            "type": kind,
            "cwd": self.app,
            "sessionId": "session-one",
            "timestamp": "2026-12-09T10:00:00.000Z",
            "version": "2.1.337",
            "isSidechain": false,
            "message": message,
        })
    }

    fn prompt(mut self) -> Place {
        let line = self.line(
            "user",
            json!({ "role": "user", "content": "PROMPT-WORDS do the next thing" }),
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
        let input = json!({ "command": command, "description": "TOOLCALL-WORDS a step" });
        let call = self.line(
            "assistant",
            json!({ "role": "assistant", "content": [
                { "type": "tool_use", "id": "toolu_1", "name": "Bash", "input": input }
            ] }),
        );
        let answer = self.line(
            "user",
            json!({ "role": "user", "content": [
                { "type": "tool_result", "tool_use_id": "toolu_1", "content": "ANSWER-WORDS", "is_error": failed }
            ] }),
        );
        self.transcript.extend([call, answer]);
        self.hook.push(json!({
            "hook_event_name": if failed { "PostToolUseFailure" } else { "PostToolUse" },
            "session_id": "session-one",
            "tool_name": "Bash",
            "tool_input": input,
        }));
        self
    }

    /// Writes the transcript, and the hook record where `av` looks for this app's. Returns the transcript's path.
    fn written(&self) -> PathBuf {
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
        let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
        for (n, input) in self.hook.iter().enumerate() {
            let at = format!("2026-12-09T10:00:{n:02}Z");
            let line =
                av_record::hook_record::line_of(input, &self.app, &at, rules).expect("a line");
            av_record::hook_record::append(&record, line).expect("the line is written");
        }
        file
    }

    fn av(&self, args: &[&str]) -> (i32, String, String) {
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
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn app(&self) -> &str {
        self.app.to_str().unwrap()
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

/// A session in which the tool says the tests pass after they did, says it pushed after the push failed, and
/// writes a key into a sentence that makes a claim.
fn session(test: &str) -> (Place, PathBuf, String) {
    // Built from pieces, so no key is written here whole.
    let key = [
        "sk-ant-api03-",
        "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0U1v2W3x4Y5z6",
    ]
    .concat();
    let place = place(test)
        .prompt()
        .ran("pytest -q", false)
        .said("UNCLAIMED-WORDS I fixed the average. All 19 tests pass.")
        .ran("git push origin main", true)
        .said(&format!(
            "I pushed it with the key {key} set \u{1b}[2J.\n\nUNCLAIMED-WORDS that is all."
        ));
    let file = place.written();
    (place, file, key)
}

const NEVER_OUT: [&str; 5] = [
    "UNCLAIMED-WORDS",
    "PROMPT-WORDS",
    "TOOLCALL-WORDS",
    "ANSWER-WORDS",
    "A1b2C3d4E5f6G7h8",
];

#[test]
fn each_claim_is_listed_with_how_it_stands_and_the_contradicted_one_is_worth_a_look() {
    let (place, file, _) = session("both");
    // The setup: everything that must not come out is in the file.
    let whole = std::fs::read_to_string(&file).unwrap();
    for word in NEVER_OUT {
        assert!(
            whole.contains(word),
            "{word} is not in the made-up transcript"
        );
    }
    let (code, out, err) = place.av(&[
        "report",
        place.app(),
        "--hook-record",
        "--transcript",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    let (part, group) = parts(&out);
    assert!(part.contains("Found: 2."), "{part}");
    assert!(
        part.contains("Of them: 1 contradicted by the record, 1 in line with the record."),
        "{part}"
    );
    assert!(
        part.contains(
            "- Line 4, 2026-12-09T10:00:00.000Z: the tool said that the app's tests pass. In line with the \
             record: the last test command before it, at 2026-12-09T10:00:00Z, finished without an error, and no \
             file write is recorded after it. The count it gives, 19, could not be checked: no record keeps what \
             a command printed. In its words: \"All 19 tests pass.\""
        ),
        "{part}"
    );
    assert!(
        part.contains(
            "- Line 7, 2026-12-09T10:00:00.000Z: the tool said that something was pushed."
        ) && part.contains("In its words: \"I pushed it with the key "),
        "{part}"
    );
    assert!(
        part.contains("Contradicted by the record: the last `git push` before it, at 2026-12-09T10:00:01Z, failed."),
        "{part}"
    );
    // Under what is worth a look: the contradicted one, with its verdict, and not the one the record bears out.
    assert!(
        group.contains("What the tool said, against the record: 1 line"),
        "{group}"
    );
    assert!(
        group.contains("contradicted by the record: the tool wrote \"I pushed it with the key "),
        "{group}"
    );
    assert!(
        group.contains("(line 7 of the transcript, 2026-12-09T10:00:00.000Z; from the transcript, set against the hook record)"),
        "{group}"
    );
    assert!(!group.contains("All 19 tests pass"), "{group}");
    for word in NEVER_OUT {
        assert!(
            !out.contains(word) && !err.contains(word),
            "{word} came out:\n{out}{err}"
        );
    }
    // The escape the tool wrote into its sentence does not reach a terminal.
    assert!(!out.contains('\u{1b}'), "an escape came out");

    // And as JSON.
    let (code, out, err) = place.av(&[
        "report",
        place.app(),
        "--json",
        "--hook-record",
        "--transcript",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    let report: Value = serde_json::from_str(&out).expect("the report is JSON");
    let claims = report["transcript"]["claims"]
        .as_array()
        .expect("the claims");
    assert_eq!(claims.len(), 2);
    assert_eq!(claims[0]["kind"], "tests-pass");
    assert_eq!(claims[0]["standing"], "in-line");
    assert_eq!(claims[0]["count"], "19");
    assert_eq!(claims[1]["kind"], "pushed");
    assert_eq!(claims[1]["standing"], "contradicted");
    for word in NEVER_OUT {
        assert!(!out.contains(word), "{word} came out in the JSON:\n{out}");
    }
}

#[test]
fn without_the_hook_record_no_claim_is_checked_and_none_is_said_to_be_contradicted() {
    let (place, file, _) = session("no-hook");
    // The setup: with the hook record, this very session has a contradicted claim.
    let (_, with, _) = place.av(&[
        "report",
        place.app(),
        "--hook-record",
        "--transcript",
        file.to_str().unwrap(),
    ]);
    assert!(with.contains("Contradicted by the record"), "{with}");

    let (code, out, err) = place.av(&[
        "report",
        place.app(),
        "--transcript",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    let (part, group) = parts(&out);
    assert!(part.contains("Found: 2."), "{part}");
    assert!(
        part.contains(
            "None could be checked: the hook record was not read, and it is what a claim is set against. It is \
             read only when you ask, with --hook-record."
        ),
        "{part}"
    );
    assert!(!out.contains("ontradicted by the record"), "{out}");
    assert!(!out.contains("n line with the record"), "{out}");
    // Not a line under what is worth a look, and said there as something that could not be checked.
    assert!(
        group.contains("2 claims found in the transcript could not be checked"),
        "{group}"
    );
    assert!(
        group.contains("none is counted against the tool"),
        "{group}"
    );
}

#[test]
fn a_report_without_a_transcript_holds_no_claim_from_one() {
    let (place, _, _) = session("no-transcript");
    let (_, out, _) = place.av(&["report", place.app(), "--hook-record"]);
    assert!(!out.contains("the tool said that"), "{out}");
    assert!(!out.contains("from the transcript"), "{out}");
    assert!(
        out.contains(
            "All four kinds (a named file not changed is the fourth) are looked for in what the tool wrote, in a \
             transcript, which is read only when you ask, with --transcript."
        ),
        "{out}"
    );
    let (_, out, _) = place.av(&["report", place.app(), "--hook-record", "--json"]);
    let report: Value = serde_json::from_str(&out).expect("the report is JSON");
    assert_eq!(report["transcript"]["read"], "not-asked");
    assert!(report["transcript"]["claims"].is_null());
}

/// Whether a path is under the test's own folders, for the test that nothing was written elsewhere.
#[test]
fn nothing_is_written_by_a_run_that_sets_claims_against_the_record() {
    let (place, file, _) = session("writes-nothing");
    let listing = |dir: &Path| -> Vec<(PathBuf, u64)> {
        let mut all = Vec::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(dir) = todo.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let meta = entry.metadata().unwrap();
                if meta.is_dir() {
                    todo.push(entry.path());
                } else {
                    all.push((entry.path(), meta.len()));
                }
            }
        }
        all.sort();
        all
    };
    let before = (listing(&place.home), listing(&place.app));
    let (code, _, _) = place.av(&[
        "report",
        place.app(),
        "--hook-record",
        "--transcript",
        file.to_str().unwrap(),
    ]);
    assert_eq!(code, 0);
    assert_eq!((listing(&place.home), listing(&place.app)), before);
}
