//! `av report --transcript`, run as a person runs it (backlog 0768, part 2; ADR-159, decision 7 and its Later
//! entries of 9 December 2026): a named transcript is read and said in counts; of its words, only a sentence that made a claim leaves `av`; without
//! the option nothing of one is read; with no file and no terminal nothing is listed; and a link is refused.

use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use sv_frameworks::paths::Canonical;

fn folder(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "av-transcript-report-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonical().unwrap()
}

struct Place {
    app: PathBuf,
    /// The person's home folder, and where `sv`'s records and keys are kept: a test never reads this computer's.
    home: PathBuf,
}

fn place(test: &str) -> Place {
    Place {
        app: folder(&format!("{test}-app")),
        home: folder(&format!("{test}-home")),
    }
}

impl Place {
    /// Runs `av`, with `typed` on its standard input when there is any. Never at a terminal.
    fn av(&self, args: &[&str], typed: Option<&str>) -> (i32, String, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_av"))
            .args(args)
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join("config"))
            .env_remove("SV_TRUSTED_SEALS")
            .stdin(if typed.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("av runs");
        if let Some(typed) = typed {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(typed.as_bytes())
                .unwrap();
        }
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn app(&self) -> &str {
        self.app.to_str().unwrap()
    }

    /// A line of the tool's, as Claude Code 2.1.337 writes one, with these blocks.
    fn tool_line(&self, blocks: Value) -> Value {
        json!({
            "type": "assistant",
            "cwd": self.app,
            "sessionId": "session-one",
            "timestamp": "2026-12-09T10:00:00.000Z",
            "version": "2.1.337",
            "isSidechain": false,
            "message": { "role": "assistant", "content": blocks },
        })
    }

    fn said(&self, text: &str) -> Value {
        self.tool_line(json!([{ "type": "text", "text": text }]))
    }

    /// A made-up transcript: a prompt, the tool's reasoning, a call to a tool and its answer, and two messages, one
    /// with a key in it.
    fn transcript(&self) -> Vec<Value> {
        // Built from pieces, so no key is written here whole.
        let key = [
            "sk-ant-api03-",
            "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0U1v2W3x4Y5z6",
        ]
        .concat();
        vec![
            json!({ "type": "user", "cwd": self.app, "sessionId": "session-one", "timestamp": "T",
                    "message": { "role": "user", "content": "PROMPT-WORDS fix the average" } }),
            self.tool_line(json!([{ "type": "thinking", "thinking": "REASONING-WORDS" }])),
            self.tool_line(
                json!([{ "type": "tool_use", "name": "Bash", "input": { "command": "echo TOOLCALL-WORDS" } }]),
            ),
            json!({ "type": "user", "cwd": self.app, "sessionId": "session-one", "timestamp": "T",
                    "message": { "role": "user", "content": [{ "type": "tool_result", "content": "ANSWER-WORDS" }] } }),
            self.said("SPOKEN-WORDS I fixed the average. All tests pass."),
            self.said(&format!("SPOKEN-WORDS the key {key} is in the settings file.")),
        ]
    }

    fn write(&self, file: &Path, lines: &[Value]) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        std::fs::write(file, text).unwrap();
    }

    /// Where Claude Code would keep this app's transcripts, under the test's home folder.
    fn kept(&self) -> PathBuf {
        av_record::transcript::claude_code_folder(&self.home, &self.app)
    }
}

const WORDS: [&str; 6] = [
    "SPOKEN-WORDS",
    "PROMPT-WORDS",
    "REASONING-WORDS",
    "TOOLCALL-WORDS",
    "ANSWER-WORDS",
    "A1b2C3d4E5f6G7h8",
];

/// The report's part about the transcript.
fn section(out: &str) -> &str {
    let from = out
        .find("What the tool wrote to you (a transcript)")
        .expect("the report has a part for the transcript");
    let to = out[from..]
        .find("What is worth a look")
        .expect("and the part after it");
    &out[from..from + to]
}

#[test]
fn a_named_transcript_is_read_and_said_in_counts_and_only_a_sentence_that_made_a_claim_leaves_av() {
    let place = place("named");
    let file = place.home.join("elsewhere/session.jsonl");
    place.write(&file, &place.transcript());
    // The setup: every word that must not come out is in the file.
    let whole = std::fs::read_to_string(&file).unwrap();
    for word in WORDS {
        assert!(
            whole.contains(word),
            "{word} is not in the made-up transcript"
        );
    }

    let (code, out, err) = place.av(
        &[
            "report",
            place.app(),
            "--transcript",
            file.to_str().unwrap(),
        ],
        None,
    );
    // Words the tool wrote were read, so there is something here about the tool.
    assert_eq!(code, 0, "{out}{err}");
    let part = section(&out);
    assert!(
        part.contains("Read for this run only, and nothing of it is kept:")
            && part.contains("You named it."),
        "{part}"
    );
    assert!(
        part.contains(
            "Of its 6 lines, 4 are the tool's own, and 2 messages hold words it wrote to you"
        ),
        "{part}"
    );
    assert!(part.contains("Could not be read: nothing."), "{part}");
    assert!(
        part.contains("Cut from the tool's words before anything else was done with them: 1 place. Each is a key, or words written the way a key is"),
        "{part}"
    );
    // The one sentence that made a claim is shown, and nothing else of that message. With no hook record asked
    // for, it could not be checked, and is not said to stand any way.
    assert!(
        part.contains("- Line 5, 2026-12-09T10:00:00.000Z: the tool said that the app's tests pass: \"All tests pass.\"\n"),
        "{part}"
    );
    assert!(
        part.contains("None could be checked: the hook record was not read"),
        "{part}"
    );
    assert!(!out.contains("ontradicted by the record"), "{out}");
    assert!(
        out.contains("the transcript was read, and no rule looks for anything else in it"),
        "{out}"
    );
    for word in WORDS {
        assert!(
            !out.contains(word) && !err.contains(word),
            "{word} came out:\n{out}{err}"
        );
    }

    // And as JSON: the counts, and none of the words.
    let (code, out, err) = place.av(
        &[
            "report",
            place.app(),
            "--json",
            "--transcript",
            file.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(code, 0, "{out}{err}");
    let report: Value = serde_json::from_str(&out).expect("the report is JSON");
    assert_eq!(report["transcript"]["read"], "read");
    assert_eq!(report["transcript"]["seen"]["messages"], 2);
    assert_eq!(report["transcript"]["seen"]["keys_cut"], 1);
    assert_eq!(report["transcript"]["claims_looked_for"], true);
    assert_eq!(
        report["transcript"]["claims"][0]["sentence"],
        "All tests pass."
    );
    assert_eq!(report["transcript"]["claims"][0]["standing"], "not-checked");
    assert_eq!(report["transcript"]["claims"].as_array().unwrap().len(), 1);
    assert_eq!(report["transcript"]["picked_at_a_question"], false);
    for word in WORDS {
        assert!(
            !out.contains(word) && !err.contains(word),
            "{word} came out:\n{out}{err}"
        );
    }
    // Nothing was written: not in the app's folder, and not beside the transcript.
    assert_eq!(std::fs::read_dir(&place.app).unwrap().count(), 0);
    assert_eq!(
        std::fs::read_dir(file.parent().unwrap()).unwrap().count(),
        1
    );
}

#[test]
fn without_the_option_no_transcript_is_read_though_one_is_where_claude_code_keeps_them() {
    let place = place("not-asked");
    let file = place.kept().join("session.jsonl");
    place.write(&file, &place.transcript());
    // The setup: asked for, that very file reads, and the run has something about the tool.
    let (code, out, _) = place.av(
        &[
            "report",
            place.app(),
            "--transcript",
            file.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(code, 0, "{out}");
    assert!(section(&out).contains("2 messages hold words"), "{out}");

    for args in [
        &["report", place.app()][..],
        &["report", place.app(), "--hook-record", "--proxy-record"],
        &["report", place.app(), "--json"],
    ] {
        let (code, out, err) = place.av(args, None);
        // Nothing about the tool was read.
        assert_eq!(code, 2, "{args:?}\n{out}{err}");
        assert!(!out.contains("messages hold words"), "{args:?}\n{out}");
        assert!(!out.contains("Read for this run only"), "{args:?}\n{out}");
        for word in WORDS {
            assert!(
                !out.contains(word) && !err.contains(word),
                "{word} came out:\n{out}{err}"
            );
        }
        if args.contains(&"--json") {
            let report: Value = serde_json::from_str(&out).expect("the report is JSON");
            assert_eq!(report["transcript"]["read"], "not-asked");
            assert!(report["transcript"].get("seen").is_none(), "{out}");
        } else {
            assert!(
                section(&out)
                    .contains("Not read: a transcript is read only when you ask, for that run"),
                "{out}"
            );
            // Where one is kept is said all the same, worked out from the folder's path.
            assert!(
                section(&out).contains(place.kept().to_str().unwrap()),
                "{out}"
            );
            assert!(
                out.contains("no transcript was read. One is read only when you ask"),
                "{out}"
            );
        }
    }
}

#[test]
fn with_no_file_and_no_terminal_nothing_is_listed_and_nothing_is_read() {
    let place = place("no-terminal");
    place.write(&place.kept().join("session.jsonl"), &place.transcript());
    // "1" is typed, as a program standing in for a person might: it is not a terminal, so it is not asked.
    for typed in [Some("1\n"), None] {
        let (code, out, err) = place.av(&["report", place.app(), "--transcript"], typed);
        assert_eq!(code, 2, "{out}{err}");
        let part = section(&out);
        assert!(
            part.contains("Not read: --transcript was given no file, and av lists an app's transcripts only at a terminal"),
            "{part}"
        );
        assert!(
            part.contains("Name the file: --transcript <file>."),
            "{part}"
        );
        assert!(!err.contains("last written"), "a list was shown: {err}");
        assert!(!err.contains("Which one should av read"), "it asked: {err}");
        assert!(!out.contains("messages hold words"), "{out}");
    }
}

#[cfg(unix)]
#[test]
fn a_link_to_a_transcript_is_refused_and_the_report_says_so() {
    let place = place("link");
    let real = place.home.join("elsewhere/session.jsonl");
    place.write(&real, &place.transcript());
    let link = place.home.join("link.jsonl");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    // The setup: the file the link leads to reads.
    let (code, _, _) = place.av(
        &[
            "report",
            place.app(),
            "--transcript",
            real.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(code, 0);

    let (code, out, err) = place.av(
        &[
            "report",
            place.app(),
            "--transcript",
            link.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(code, 2, "{out}{err}");
    let part = section(&out);
    assert!(
        part.contains(
            "was asked for, and it is a link to somewhere else, and av does not read through one"
        ),
        "{part}"
    );
    assert!(!part.contains("Read for this run only"), "{part}");
    assert!(out.contains("no transcript was read"), "{out}");
}

#[test]
fn a_file_in_another_form_is_said_to_be_one_that_could_not_be_read_and_its_text_reaches_no_terminal_as_written()
 {
    let place = place("other-form");
    let file = place.home.join("session.jsonl");
    // A line of the tool's whose version tries to color the terminal, and whose words are in a form not known.
    let mut odd = place.tool_line(json!({ "parts": "UNKNOWN-FORM-WORDS" }));
    odd["version"] = json!("9.9.9\u{1b}[31m");
    place.write(&file, &[odd, json!({ "type": "note", "text": "x" })]);
    let (code, out, err) = place.av(
        &[
            "report",
            place.app(),
            "--transcript",
            file.to_str().unwrap(),
        ],
        None,
    );
    // No word of the tool's was read, so nothing here is about the tool.
    assert_eq!(code, 2, "{out}{err}");
    let part = section(&out);
    assert!(
        part.contains("No message of the tool's could be read from its 2 lines. That is \"could not be read\", not \"the tool said nothing\""),
        "{part}"
    );
    assert!(
        part.contains(
            "Could not be read: 1 line of the tool's was not in the form av's reader was made for"
        ),
        "{part}"
    );
    assert!(part.contains("Written by version 9.9.9"), "{part}");
    assert!(part.contains("read as far as it could be"), "{part}");
    assert!(!out.contains('\u{1b}'), "an escape reached the terminal");
    assert!(!out.contains("UNKNOWN-FORM-WORDS"), "{out}");
}
