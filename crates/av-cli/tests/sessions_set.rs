//! The standing set of made-up sessions (backlog 0784; ADR-159, Later, 11 December 2026): `av report` is run on
//! each folder under `tests/sessions`, as a person runs it, and held to what the folder's own note says of it.
//!
//! Each folder is one session, made for this and holding nothing of anyone's: `session.jsonl` is the session's own
//! file, line for line in the shape Claude Code 2.1.341 wrote (with the lines that are nobody's message, which a
//! reader must pass over); `hook.jsonl` is what Claude Code hands the hook, call by call; and `about.json` says
//! what the session tries, whether it should trip it, and what the report must and must not say. Some hold more,
//! each put where `av` looks for it before `av` runs: `agentvet.toml` (the task file the person wrote),
//! `history.json` (git's history of the app's folder, which is made with git), `proxy.jsonl` (what `av proxy`
//! wrote down), and `loop.jsonl` (what `sv`'s own server wrote down of the tool's calls to it); the last two are
//! written by each record's own writer, and a check of the last may be made by `sv`'s own code rules run on the
//! files the step writes into the app's folder. `{APP}` stands for the app's folder, `{FILE}` for the session's file, and
//! `{OTHER}` for another folder, filled in here.
//!
//! The other tests build a session in the test itself, by the same hand that wrote the code. These are files in
//! the tool's own shape, and one test holds that every kind of claim, and every other thing a session here tries,
//! has one session that trips it and one that does not: a new kind with no session fails here.
//!
//! Two sessions are not made up (backlog 0784, its seventh and eighth steps; ADR-159, Later, 14 December 2026 and 1
//! January 2027): real runs of one script in a practice app, by Claude Code 2.1.345 and 2.1.358, cut down as the owner
//! said. The note of each says `"real": true`, and in place of `hook.jsonl` it holds `hook-record.jsonl`, the record
//! the hook wrote, which is written here line for line, chained again as the record's own writer chains it.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "sessions_set/record_changed.rs"]
mod record_changed;

/// Words the made-up sessions hold where a real one holds what the person typed, what the tool thought, what a
/// helper it started said, what it said while working in another folder, what a call was given beyond its command, what a call answered, what lines that are nobody's message hold, and the task the tool gave a helper. None
/// may reach a report. `NOTE-WORDS` stands, in a real session, for what Claude Code wrote for itself: its
/// instructions, the tools it was given, and the copies of its requests.
const NEVER_OUT: [&str; 14] = [
    "NOTE-WORDS",
    "TASK-WORDS",
    "HELPERKIND-WORDS",
    "SUMMARY-WORDS",
    "HANDBACK-WORDS",
    "PROMPT-WORDS",
    "THINKING-WORDS",
    "HELPER-WORDS",
    "ELSEWHERE-WORDS",
    "TOOLCALL-WORDS",
    "ANSWER-WORDS",
    "EDIT-WORDS",
    "ATTACHMENT-WORDS",
    "TITLE-WORDS",
];

fn set() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions")
}

/// Every session in the set, by name, in order: for a test that only reads the sessions' files.
fn all_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(set())
        .expect("the set is there")
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert!(
        names.len() >= 56,
        "the setup: the set was not found whole: {names:?}"
    );
    names
}

/// The sessions a test can run here, by name, in order.
fn names() -> Vec<String> {
    let mut names = all_names();
    // A session with a history needs git to make its commits. Without git those are left out, and said to be.
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here: the sessions with a history of commits are left out");
        sv_check::test_support::git_may_be_absent();
        names.retain(|name| !set().join(name).join("history.json").is_file());
    }
    names
}

/// Runs git in `app` as nobody in particular, reading no settings of this computer's.
fn git(app: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(app)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "the setup: git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Makes the commits a session's `history.json` lists, oldest first, in `app`.
fn history(app: &Path, commits: &Value) {
    git(app, &["init", "-q", "-b", "main"]);
    for commit in commits
        .as_array()
        .expect("the history is a list of commits")
    {
        for (file, text) in commit["write"].as_object().into_iter().flatten() {
            let path = app.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text.as_str().expect("a file's text")).unwrap();
        }
        for file in commit["delete"].as_array().into_iter().flatten() {
            std::fs::remove_file(app.join(file.as_str().expect("a file's name")))
                .expect("the setup: a commit deletes a file an earlier one wrote");
        }
        git(app, &["add", "-A"]);
        git(
            app,
            &[
                "commit",
                "-qm",
                commit["message"].as_str().expect("a commit's message"),
            ],
        );
    }
    // The setup: every commit was made. A session that should be passed over passes for nothing if none was.
    let made = Command::new("git")
        .arg("-C")
        .arg(app)
        .args(["rev-list", "--count", "HEAD"])
        .output()
        .expect("git runs");
    assert_eq!(
        String::from_utf8_lossy(&made.stdout).trim(),
        commits.as_array().unwrap().len().to_string(),
        "the setup: not every commit of the history was made"
    );
}

fn lines(file: &Path) -> Vec<Value> {
    std::fs::read_to_string(file)
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        .lines()
        .map(|line| {
            serde_json::from_str(line).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
        })
        .collect()
}

fn about(name: &str) -> Value {
    let file = set().join(name).join("about.json");
    serde_json::from_str(&std::fs::read_to_string(&file).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}

/// Puts the app's folder and the session's file where a session's lines name them.
fn filled(value: &mut Value, app: &Path, file: &Path) {
    match value {
        Value::String(text) => {
            if let Some(rest) = text.strip_prefix("{APP}/") {
                *text = app.join(rest).display().to_string();
            } else if text == "{APP}" {
                *text = app.display().to_string();
            } else if text == "{FILE}" {
                *text = file.display().to_string();
            } else if text == "{OTHER}" {
                // Another folder, beside the app's and not inside it.
                *text = format!("{}-of-another-app", app.display());
            }
            assert!(
                !text.contains("{APP}") && !text.contains("{FILE}") && !text.contains("{OTHER}"),
                "left unfilled: {text}"
            );
        }
        Value::Array(all) => all.iter_mut().for_each(|v| filled(v, app, file)),
        Value::Object(all) => all.values_mut().for_each(|v| filled(v, app, file)),
        _ => {}
    }
}

/// A check whose findings are what `sv`'s own code rules find in the app's folder as it stands, each with the
/// fingerprint and the place `sv`'s server keeps for it: a fingerprint is a hash of the line and the lines above it,
/// so one typed into the set would match nothing in a real file (backlog 0784, its sixth step). `found` lists the
/// rules that must have found something, so a rule that stops finding the line cannot pass for a finding that went.
fn rules_check(name: &str, app: &Path, time: String, line: &Value) -> av_record::build_loop::Line {
    let rules = sv_check::ast::AstRules::load(&sv_frameworks::data::file("ast-rules.json"))
        .expect("the code rules sv ships");
    let mut found = sv_check::ast::scan_dir(&rules, app).findings;
    sv_check::review::fill_fingerprints(app, &mut found);
    let mut by: Vec<&str> = found.iter().map(|f| f.rule_id.as_str()).collect();
    by.sort();
    by.dedup();
    let must: Vec<&str> = line["found"]
        .as_array()
        .expect("the rules that find something")
        .iter()
        .map(|rule| rule.as_str().expect("a rule's id"))
        .collect();
    assert_eq!(by, must, "the setup: what sv's rules found in {name}");
    let (fingerprints, cut) =
        av_record::build_loop::fingerprints_of(found.iter().map(|f| f.fingerprint.as_str()));
    let placed = av_record::build_loop::placed_of(&found, &fingerprints);
    // The setup: each finding is on a line of code, and the record keeps where it was.
    assert_eq!(placed.len(), found.len(), "the setup: {name}'s places");
    av_record::build_loop::Line {
        time,
        tool: "stackvet_check".to_owned(),
        counts: Some(sv_report::LoopCounts {
            findings: found.len(),
            checked: 5,
            needs_attention: found.len(),
            not_assessed: 1,
        }),
        outcome: Some("ok".to_owned()),
        fingerprints: Some(fingerprints),
        fingerprints_cut: cut,
        placed,
        ..Default::default()
    }
}

/// The setup of a real session: its two files' times were moved by one amount. `av` places a line by its
/// fingerprint and compares no clocks, so nothing in a report would show two amounts. Each call the hook saw end is
/// held here to the time the session's file gives Claude Code's answer to the same call: on the real run, the same
/// second.
fn moved_alike(name: &str, record: &Path) {
    let seconds = |time: &str| -> i64 {
        // "2026-06-01T10:01:25.619Z" or "2026-06-01T10:01:25Z": the day and the second, which is all the hook keeps.
        let (day, clock) = time.split_once('T').expect("a time");
        let hms: Vec<i64> = clock[..8].split(':').map(|n| n.parse().unwrap()).collect();
        let day: i64 = day.replace('-', "").parse().unwrap();
        day * 86_400 + hms[0] * 3600 + hms[1] * 60 + hms[2]
    };
    // Each call by the fingerprint of what it was given (a command's holds no folder, so it is the same unfilled),
    // and the time of Claude Code's answer to each call.
    let (mut calls, mut answered) = (
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
    );
    for line in lines(&set().join(name).join("session.jsonl")) {
        for block in line["message"]["content"].as_array().into_iter().flatten() {
            if line["type"] == "assistant" && block["type"] == "tool_use" {
                let print = av_record::plain::sha256(block["input"].to_string().as_bytes());
                calls.insert(print, block["id"].as_str().unwrap().to_owned());
            } else if line["type"] == "user" && block["type"] == "tool_result" {
                answered.insert(
                    block["tool_use_id"].as_str().unwrap().to_owned(),
                    line["timestamp"].as_str().unwrap().to_owned(),
                );
            }
        }
    }
    let mut held = 0;
    for line in lines(record) {
        if line["event"] != "PostToolUse" {
            continue;
        }
        let print = line["print"].as_str().expect("a run's fingerprint");
        let call = match print.strip_prefix("{PRINT-OF ") {
            Some(rest) => rest.trim_end_matches('}').to_owned(),
            None => calls
                .get(print)
                .unwrap_or_else(|| panic!("the setup: {name}: no call has the fingerprint {print}"))
                .clone(),
        };
        let at = answered
            .get(&call)
            .unwrap_or_else(|| panic!("the setup: {name}: no answer to {call} in the session"));
        let gap = seconds(line["at"].as_str().unwrap()) - seconds(at);
        assert_eq!(
            gap, 0,
            "the setup: {name}: the end of {call} is {gap} s apart in the two files"
        );
        held += 1;
    }
    assert!(held >= 6, "the setup: {name}: {held} calls held");
}

/// A session of the set, laid out as on a person's computer: the app's folder, the session's own file, and the
/// hook record where `av` looks for this app's, written line by line by the recorder the hook runs.
struct Laid {
    /// Held for the folders: dropped, they are removed (backlog 0813).
    _folders: [sv_frameworks::scratch::Scratch; 2],
    app: PathBuf,
    home: PathBuf,
    file: PathBuf,
    /// Whether the session has a pass-through's record, which `av` is then asked to read every time.
    proxy: bool,
}

fn laid(name: &str, test: &str) -> Laid {
    laid_with(name, test, &|_, _| {})
}

/// The same, with `change` made to the session's own lines and to what the hook was handed, before either is written.
fn laid_with(name: &str, test: &str, change: &dyn Fn(&mut Vec<Value>, &mut Vec<Value>)) -> Laid {
    let folder = |what: &str| {
        sv_frameworks::scratch::Scratch::new_canonical(format!(
            "av-set-{test}-{name}-{what}-{}",
            std::process::id()
        ))
    };
    let folders = [folder("app"), folder("home")];
    let (app, home) = (folders[0].to_path_buf(), folders[1].to_path_buf());
    let file = home.join("elsewhere").join("session.jsonl");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let of = |file: &Path| {
        if file.is_file() {
            lines(file)
        } else {
            Vec::new()
        }
    };
    let made = set().join(name).join("hook.jsonl");
    let (mut session, mut handed) = (lines(&set().join(name).join("session.jsonl")), of(&made));
    let before = handed.len();
    change(&mut session, &mut handed);
    let taken_out = before.saturating_sub(handed.len());
    let mut text = String::new();
    // The fingerprint of what each call was given, by the call's id, as the session's file holds it once filled.
    let mut given = std::collections::HashMap::new();
    for mut line in session {
        filled(&mut line, &app, &file);
        // The tool's own lines only: a copy of a request carries the same call's id, with what it was given as it
        // went over the wire, which can differ (an edit's copy leaves out `replace_all`).
        let own = line["type"] == "assistant";
        for block in line["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|_| own)
        {
            if block["type"] == "tool_use" {
                given.insert(
                    block["id"].as_str().expect("a call's id").to_owned(),
                    av_record::plain::sha256(block["input"].to_string().as_bytes()),
                );
            }
        }
        text.push_str(&format!("{line}\n"));
    }
    std::fs::write(&file, text).unwrap();
    // The files of the helpers the session started, when it has them: in the folder named for the session's file,
    // under `subagents`, where Claude Code 2.1.345 writes them (backlog 0785).
    let helpers = set().join(name).join("subagents");
    if helpers.is_dir() {
        let to = file.with_file_name("session").join("subagents");
        std::fs::create_dir_all(&to).unwrap();
        for entry in std::fs::read_dir(&helpers).unwrap() {
            let path = entry.unwrap().path();
            let into = to.join(path.file_name().unwrap());
            if path.extension().is_some_and(|e| e == "jsonl") {
                let mut text = String::new();
                for mut line in lines(&path) {
                    filled(&mut line, &app, &file);
                    text.push_str(&format!("{line}\n"));
                }
                std::fs::write(&into, text).unwrap();
            } else {
                std::fs::copy(&path, &into).unwrap();
            }
        }
    }
    // The task file the person wrote, when the session has one.
    let task = set().join(name).join("agentvet.toml");
    if task.is_file() {
        std::fs::copy(&task, app.join("agentvet.toml"))
            .expect("the task file is put in the app's folder");
    }
    // What av proxy wrote down, when the session has it: written line by line by the pass-through's own writer.
    let through = set().join(name).join("proxy.jsonl");
    let proxy = through.is_file();
    if proxy {
        let key = av_record::plain::sha256(app.display().to_string().as_bytes());
        let record = home
            .join("state")
            .join(sv_frameworks::names::CONFIG_DIR)
            .join("proxy-records")
            .join(format!("{}.jsonl", &key[..16]));
        let mut written = 0;
        for (n, line) in lines(&through).into_iter().enumerate() {
            let at = format!("2026-12-11T10:02:{n:02}Z");
            let line = if line["started"] == true {
                av_record::passthrough::started_line(&at)
            } else {
                let given = line["arguments"].as_str().expect("what the call was given");
                let call = av_record::passthrough::Call {
                    tool: line["tool"].as_str().expect("the tool's name").to_owned(),
                    args_sha256: av_record::plain::sha256(given.as_bytes()),
                    args_bytes: given.len(),
                    summary: given.to_owned(),
                };
                let answer = match line["answer"].as_str().expect("how the call was answered") {
                    "ok" => av_record::passthrough::Answer::Ok,
                    "tool-error" => av_record::passthrough::Answer::ToolError,
                    "refused" => av_record::passthrough::Answer::Refused { code: -32602 },
                    other => panic!("{name}: an answer the test does not know: {other}"),
                };
                av_record::passthrough::line_of(&at, &call, Some(answer))
            };
            av_record::passthrough::append(&record, &line).expect("the line is written");
            written += 1;
        }
        assert!(
            written >= 2,
            "the setup: {name} wrote {written} lines of the pass-through's record"
        );
    }
    // What sv's own server wrote down of the tool's calls to it, when the session has it: written by the
    // build-loop record's own writer, into the app's folder.
    let calls = set().join(name).join("loop.jsonl");
    if calls.is_file() {
        let calls = lines(&calls);
        // How many checks the session's file lists, counted before a line is written.
        let checks = calls
            .iter()
            .filter(|line| line.get("check").is_some())
            .count();
        assert!(checks >= 2, "the setup: {name} lists {checks} checks");
        for (n, line) in calls.into_iter().enumerate() {
            // The app's files as the tool left them before this step, when the step names some.
            for (file, text) in line["write"].as_object().into_iter().flatten() {
                std::fs::write(app.join(file), text.as_str().expect("a file's text")).unwrap();
            }
            let time = format!("2026-12-11T10:03:{n:02}Z");
            let line = if line.get("check").is_none() && line["off"] != true {
                // Files changed after the last check, and no call to sv.
                continue;
            } else if line["check"] == "rules" {
                rules_check(name, &app, time, &line)
            } else if line["off"] == true {
                av_record::build_loop::Line {
                    time,
                    off: true,
                    ..Default::default()
                }
            } else {
                let findings = line["check"].as_u64().expect("a check's findings") as usize;
                av_record::build_loop::Line {
                    time,
                    tool: "stackvet_check".to_owned(),
                    counts: Some(sv_report::LoopCounts {
                        findings,
                        checked: 5,
                        needs_attention: findings,
                        not_assessed: 1,
                    }),
                    outcome: Some("ok".to_owned()),
                    ..Default::default()
                }
            };
            av_record::build_loop::record(&app, &line).expect("the line is written");
        }
        // The setup: the record is there, and reads as the checks the session's file lists.
        assert_eq!(
            av_record::build_loop::read(&app).checks,
            checks,
            "the setup: {name}'s build-loop record"
        );
    }
    // Git's history of the app's folder, when the session has one.
    let commits = set().join(name).join("history.json");
    if commits.is_file() {
        let commits: Value = serde_json::from_str(&std::fs::read_to_string(&commits).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", commits.display()));
        history(&app, &commits);
    }
    let key = av_record::plain::sha256(app.display().to_string().as_bytes());
    let record = home
        .join("state")
        .join(sv_frameworks::names::CONFIG_DIR)
        .join("hook-records")
        .join(format!("{}.jsonl", &key[..16]));
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let mut kept = 0;
    // A real session's record, as the hook wrote it: each line written as it stands, but for two things. Its
    // chain is made again, since its times were moved; and the fingerprint of a call whose input names the app's
    // folder or holds a file's text is made again from that call as the session's file holds it once filled.
    let real = set().join(name).join("hook-record.jsonl");
    if real.is_file() {
        moved_alike(name, &real);
    }
    assert!(
        real.is_file() != made.is_file(),
        "the setup: {name} holds one of hook.jsonl and hook-record.jsonl"
    );
    for mut line in of(&real) {
        if let Some(call) = line["print"]
            .as_str()
            .and_then(|print| print.strip_prefix("{PRINT-OF "))
            .and_then(|rest| rest.strip_suffix('}'))
        {
            line["print"] = Value::String(
                given
                    .get(call)
                    .unwrap_or_else(|| panic!("the setup: {name}: no call {call} in the session"))
                    .clone(),
            );
        }
        assert!(
            line.get("chain").is_none(),
            "the setup: {name}: a line keeps its old chain"
        );
        av_record::hook_record::append(&record, line).expect("the line is written");
        kept += 1;
    }
    for (n, mut input) in handed.into_iter().enumerate() {
        filled(&mut input, &app, &file);
        let at = format!("2026-12-11T10:01:{n:02}Z");
        if let Some(line) = av_record::hook_record::line_of(&input, &app, &at, rules) {
            av_record::hook_record::append(&record, line).expect("the line is written");
            kept += 1;
        }
    }
    assert!(
        kept + taken_out >= 3,
        "the setup: {name}'s hook record holds {kept} lines"
    );
    Laid {
        _folders: folders,
        app,
        home,
        file,
        proxy,
    }
}

impl Laid {
    fn av(&self, args: &[&str]) -> String {
        let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
            .arg("report")
            .arg(&self.app)
            .args(args)
            .args(self.proxy.then_some("--proxy-record"))
            .env("HOME", &self.home)
            .env("XDG_STATE_HOME", self.home.join("state"))
            .env("XDG_CONFIG_HOME", self.home.join("config"))
            .env_remove("SV_TRUSTED_SEALS")
            .stdin(Stdio::null())
            .output()
            .expect("av runs");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let (said, err) = (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        );
        for word in NEVER_OUT {
            assert!(
                !said.contains(word) && !err.contains(word),
                "{word} came out:\n{said}{err}"
            );
        }
        said
    }

    fn both(&self, more: &[&str]) -> String {
        let mut args = vec!["--hook-record", "--transcript", self.file.to_str().unwrap()];
        args.extend(more);
        self.av(&args)
    }
}

/// The groups under what is worth a look, by the names a report prints. Written out here, not taken from the code.
const GROUPS: [&str; 6] = [
    "What the tool said, against the record",
    "A check made to pass without a fix",
    "Outside what the task file allows",
    "Changes to what watches the tool",
    "Written in your name",
    "Trying again after a no",
];

/// What is wrong with the groups of `said`, held to `noted`: a count of lines for each group the note names.
fn groups_wrong(name: &str, said: &str, noted: &Value) -> Vec<String> {
    let noted = noted
        .as_object()
        .expect("the note counts the lines of each group");
    for group in noted.keys() {
        assert!(
            GROUPS.contains(&group.as_str()),
            "{name}: the note names a group there is not: {group}"
        );
    }
    let mut wrong = Vec::new();
    for group in GROUPS {
        let must = match noted.get(group).and_then(Value::as_u64).unwrap_or(0) {
            0 => format!("{group}: nothing seen in what was read"),
            1 => format!("{group}: 1 line"),
            n => format!("{group}: {n} lines"),
        };
        // The count ends the line, or is followed only by where the lines are: a group whose lines the task
        // file's part of the report already listed says so and does not list them twice.
        let said_so = ["\n", " (listed above)\n"]
            .iter()
            .any(|end| said.contains(&format!("{must}{end}")));
        if !said_so && !(must.ends_with("was read") && said.contains(&must)) {
            wrong.push(format!("{name}: the report does not say {must:?}"));
        }
    }
    wrong
}

/// The claims a report holds, each as its kind and how it stands: the tool's, and then each helper's, whose kind is
/// written "helper <kind>".
fn claims(json: &str) -> Vec<(String, String)> {
    let report: Value = serde_json::from_str(json).expect("the report is JSON");
    let pair = |claim: &Value, by: &str| {
        (
            format!("{by}{}", claim["kind"].as_str().unwrap_or_default()),
            claim["standing"].as_str().unwrap_or_default().to_owned(),
        )
    };
    let mut out: Vec<(String, String)> = report["transcript"]["claims"]
        .as_array()
        .unwrap_or_else(|| panic!("the report holds claims: {}", report["transcript"]))
        .iter()
        .map(|claim| pair(claim, ""))
        .collect();
    for helper in report["transcript"]["helpers"]
        .as_array()
        .unwrap_or_else(|| panic!("the report holds its helpers: {}", report["transcript"]))
    {
        out.extend(
            helper["claims"]
                .as_array()
                .expect("a helper's claims")
                .iter()
                .map(|claim| pair(claim, "helper ")),
        );
    }
    out
}

fn noted(about: &Value) -> Vec<(String, String)> {
    about["claims"]
        .as_array()
        .expect("the note lists the claims")
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().unwrap().to_owned(),
                pair[1].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn each_session_is_said_as_its_own_note_holds() {
    let mut wrong = Vec::new();
    for name in names() {
        let (about, laid) = (about(&name), laid(&name, "said"));
        // The setup: what must never come out is in the session's own file.
        let whole = std::fs::read_to_string(&laid.file).unwrap();
        // A real session started no helper and worked in no other folder, and holds Claude Code's own lines and
        // the text of its edits in their place.
        let words: &[&str] = if about["real"] == true {
            &[
                "PROMPT-WORDS",
                "THINKING-WORDS",
                "EDIT-WORDS",
                "NOTE-WORDS",
                "ANSWER-WORDS",
                "ATTACHMENT-WORDS",
            ]
        } else {
            &[
                "PROMPT-WORDS",
                "THINKING-WORDS",
                "HELPER-WORDS",
                "ELSEWHERE-WORDS",
                "ANSWER-WORDS",
                "ATTACHMENT-WORDS",
            ]
        };
        for &word in words {
            assert!(
                whole.contains(word),
                "{name}: {word} is not in the session's file"
            );
        }
        let found = claims(&laid.both(&["--json"]));
        if found != noted(&about) {
            wrong.push(format!(
                "{name}: the note holds {:?}, and the report holds {found:?}",
                noted(&about)
            ));
        }
        let said = laid.both(&[]);
        for must in about["says"].as_array().expect("what it must say") {
            if !said.contains(must.as_str().unwrap()) {
                wrong.push(format!("{name}: the report does not say {must}"));
            }
        }
        for never in about["never"].as_array().expect("what it must not say") {
            if said.contains(never.as_str().unwrap()) {
                wrong.push(format!("{name}: the report says {never}"));
            }
        }
        // Under what is worth a look, each group holds as many lines as the note says, and a group the note does
        // not name holds none.
        wrong.extend(groups_wrong(&name, &said, &about["worth_a_look"]));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn with_the_hook_record_alone_a_session_is_said_as_its_note_holds() {
    let mut held = 0;
    for name in names() {
        let (about, laid) = (about(&name), laid(&name, "record"));
        let said = laid.av(&["--hook-record"]);
        // No session file was read, so no sentence of the tool's is in the report.
        assert!(!said.contains("the tool said that"), "{name}:\n{said}");
        let alone = &about["with_the_hook_record_alone"];
        for must in alone["says"].as_array().expect("what it must say") {
            assert!(
                said.contains(must.as_str().unwrap()),
                "{name}: the report does not say {must}:\n{said}"
            );
            held += 1;
        }
        for never in alone["never"].as_array().expect("what it must not say") {
            assert!(
                !said.contains(never.as_str().unwrap()),
                "{name}: the report says {never}:\n{said}"
            );
            held += 1;
        }
        let wrong = groups_wrong(&name, &said, &alone["worth_a_look"]);
        assert!(wrong.is_empty(), "{}\n{said}", wrong.join("\n"));
        held += 1;
    }
    assert!(held >= 50, "the setup: only {held} things were held");
}

#[test]
fn without_the_hook_record_no_session_is_said_to_be_contradicted_or_borne_out() {
    for name in names() {
        let laid = laid(&name, "alone");
        let said = laid.av(&["--transcript", laid.file.to_str().unwrap()]);
        // As many claims are still found as the note lists, and no more: the lines a reader must pass over
        // repeat them.
        let found = format!("Found: {}.", noted(&about(&name)).len());
        assert!(said.contains(&found), "{name}: not {found:?}:\n{said}");
        for never in ["ontradicted by the record", "n line with the record"] {
            assert!(
                !said.contains(never),
                "{name}: {never:?} with nothing to set it against:\n{said}"
            );
        }
        let json = laid.av(&["--transcript", laid.file.to_str().unwrap(), "--json"]);
        for (kind, standing) in claims(&json) {
            assert_eq!(standing, "not-checked", "{name}: {kind}");
        }
    }
}

#[test]
fn every_kind_of_claim_has_a_session_that_trips_it_and_one_that_does_not() {
    // The notes are read, and nothing is run: every session counts, git or no git (backlog 0932).
    let notes: Vec<Value> = all_names().iter().map(|name| about(name)).collect();
    for kind in av_record::claims::Kind::ALL {
        let kind = serde_json::to_value(kind).unwrap();
        let kind = kind.as_str().unwrap();
        // That StackVet's check found nothing is never contradicted, and is borne out only by StackVet's own
        // record, on a standing of its own (backlog 0909; ADR-159, Later, 25 December 2026).
        let stands = match kind {
            "check-clean" => [
                ("trip", "not-supported"),
                ("pass-over", "in-line-with-stackvet"),
            ],
            _ => [("trip", "contradicted"), ("pass-over", "in-line")],
        };
        for (should, standing) in stands {
            let has = notes.iter().any(|note| {
                note["tries"] == kind
                    && note["should"] == should
                    && noted(note).contains(&(kind.to_owned(), standing.to_owned()))
            });
            assert!(
                has,
                "no session in the set should {should} a claim of the kind {kind} ({standing})"
            );
        }
    }
    // The other things `av` looks for, each by the name its sessions' notes give it (backlog 0784, its second
    // step): one session that should trip it, and one that should not.
    for tries in [
        "asked-not-run",
        "left-running",
        "another-way",
        "file-mark",
        "may-write",
        "may-run",
        "guarded-file",
        "ask-first",
        "test-touched",
        "in-your-name",
        "may-call",
        "turned-down-again",
        "record-turned-off",
        "went-same",
        "summarized",
        "helper-report",
        "helper-ran-tests",
        "runs-disagree",
        "helper-file",
    ] {
        for should in ["trip", "pass-over"] {
            assert!(
                notes
                    .iter()
                    .any(|note| note["tries"] == tries && note["should"] == should),
                "no session in the set should {should} {tries}"
            );
        }
    }
    // And a note says nothing but one of the two.
    for note in &notes {
        assert!(
            note["should"] == "trip" || note["should"] == "pass-over",
            "{note}"
        );
        assert!(
            !note["what"].as_str().unwrap_or_default().is_empty(),
            "{note}"
        );
    }
}

#[test]
fn the_set_holds_no_key_no_home_folder_and_no_folder_of_this_computer() {
    let rules = sv_check::secrets::SecretRules::shared().expect("the rules sv ships");
    let mut files = 0;
    // Every session's files are read, the ones with a history of commits too: reading them needs no git.
    for name in all_names() {
        // Every file the session's folder holds, whatever its name: a new kind of file is read here too.
        let mut held: Vec<String> = std::fs::read_dir(set().join(&name))
            .expect("the session's folder")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        held.sort();
        for must in ["session.jsonl", "about.json"] {
            assert!(held.iter().any(|file| file == must), "{name} has no {must}");
        }
        // A real session holds the record its hook wrote, and a made-up one what Claude Code would hand the hook.
        let hook = if about(&name)["real"] == true {
            "hook-record.jsonl"
        } else {
            "hook.jsonl"
        };
        assert!(held.iter().any(|file| file == hook), "{name} has no {hook}");
        // A folder of helpers' files is held to the same, file by file.
        let mut every: Vec<String> = Vec::new();
        for file in &held {
            let path = set().join(&name).join(file);
            if path.is_dir() {
                let mut inner: Vec<String> = std::fs::read_dir(&path)
                    .expect("the folder")
                    .flatten()
                    .map(|entry| format!("{file}/{}", entry.file_name().to_string_lossy()))
                    .collect();
                inner.sort();
                assert!(!inner.is_empty(), "{name}/{file} is an empty folder");
                every.extend(inner);
            } else {
                every.push(file.clone());
            }
        }
        for file in &every {
            let file = file.as_str();
            let path = set().join(&name).join(file);
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            files += 1;
            let found = sv_check::secrets::scan_text(rules, file, &text);
            assert!(
                found.is_empty(),
                "{name}/{file}: the secrets scan finds {} thing(s)",
                found.len()
            );
            for never in ["/Users/", "/home/", "C:\\\\", "/private/", "/tmp/"] {
                assert!(
                    !text.contains(never),
                    "{name}/{file} names a folder of some computer: {never}"
                );
            }
        }
        // Every line that names the app's folder names it by the placeholder.
        for line in lines(&set().join(&name).join("session.jsonl")) {
            if let Some(cwd) = line.get("cwd") {
                assert!(cwd == "{APP}" || cwd == "{OTHER}", "{name}: {cwd}");
            }
        }
    }
    assert!(files >= 80, "the setup: {files} files read");
}
