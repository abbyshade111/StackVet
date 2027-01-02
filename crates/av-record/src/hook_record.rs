//! The hook record (backlog 0566, ADR-122): a line for each command the AI coding tool ran and each file it wrote, kept
//! by a hook the person installed, outside the app's folder, and read only when the person asks for it for one report.
//!
//! `sv connect claude --hook` prints the hook; the person adds it to Claude Code's settings. The hook runs
//! `sv hook-record --app DIR` after each of the tool's commands and file writes, for each message it writes (kept
//! only as the kinds of claim it makes), and when it ends a turn, and hands it
//! the fields Claude Code's hooks page documents (`hook_event_name`, `session_id`, `tool_name`, `tool_input`). A line
//! holds the time by `sv`'s clock, the event and tool, the session, and the command, cut short and with any key cut as
//! the secrets scan cuts one, or the path of the file written, and, for a call a helper the tool started made, Claude
//! Code's id for that helper (backlog 0785), and the permission mode Claude Code said the session was in, by its
//! name from a short list (backlog 0908). The line at a turn's end also names the files git tracks whose contents
//! changed during the turn, whatever changed them (`turn_files`; backlog 0907). Never a file's contents, a command's
//! output, the person's prompts, or the tool's words.
//!
//! Each line is chained to the one before it, as the build-loop record's are (ADR-076): the tool runs as the person
//! and could rewrite the record, and the chain, with its end kept under each report's seal, shows a change made after a
//! report in the next one.

use crate::aside::Aside;
use crate::hook_line::{self, Event, HookLine};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use sv_frameworks::paths::Canonical;

/// The tools whose use is recorded: those that run a command or write a file, as Claude Code's hooks page lists them.
pub const TOOLS: [&str; 4] = ["Bash", "PowerShell", "Edit", "Write"];

/// A line's key for the permission mode Claude Code said the session was in when it ran the hook (backlog 0908;
/// ADR-122, Later, 25 December 2026): one of `MODES`, or `OTHER_MODE`. Without it a report that showed no asking
/// could not say whether nothing needed asking or asking was off.
pub const MODE: &str = "mode";

/// The permission modes Claude Code names. A line keeps one of these words and nothing else of what it was handed
/// as the mode: a word not listed here is kept as `OTHER_MODE`, so the record never holds text of the tool's
/// choosing under this key.
pub const MODES: [&str; 6] = [
    "default",
    "acceptEdits",
    "plan",
    "auto",
    "dontAsk",
    "bypassPermissions",
];

/// What a line keeps for a mode that is not one of `MODES`: a newer Claude Code's, or not a mode at all.
pub const OTHER_MODE: &str = "other";

/// The events recorded: a tool that finished, one that failed (a command that exits with an error, such as failing
/// tests), and a turn's end.
pub const EVENTS: [&str; 3] = ["PostToolUse", "PostToolUseFailure", "Stop"];

/// The event Claude Code hands a hook when it is about to ask the person's permission for a tool (backlog 0718).
pub const ASKS: &str = "PermissionRequest";

/// A line's `event` for a permission the person was asked for: the tool's name, a fingerprint of what it was given,
/// and a summary of that, cut short and with any key cut, as a command's line is.
pub const ASKED: &str = "Asked";

/// A line's `event` for a tool that ran while an asking for that tool was unanswered in its session, when the tool
/// is not one of `TOOLS` (those have a line of their own already): the tool's name and the fingerprint, and nothing
/// of what it was given. Which runs those are is `asked_and_waiting`'s to say.
pub const RAN: &str = "Ran";

/// The event Claude Code hands a hook for each message of the tool's that has words, in the middle of a turn as well
/// as at its end (backlog 0768, part 5; ADR-122, Later, 9 December 2026). In the command-line tool a message comes in
/// pieces, each of whole lines; in the desktop app and in a run with no person at it, whole.
pub const SAYS: &str = "MessageDisplay";

/// A line's `event` for a message, or a piece of one, that made a claim: the message's id as Claude Code gives it, and
/// the kinds of claim, found as a turn's last ones are. Never the words, and no line for a message that claims
/// nothing, so the record is not a list of everything the tool said.
pub const SAID: &str = "Said";

/// The event Claude Code hands a hook when the tool goes to make a call, before the person is asked about it and
/// before it runs (backlog 0799; ADR-122, Later, 10 December 2026).
pub const STARTS: &str = "PreToolUse";

/// A line's `event` for a call the tool went to make: one of `TOOLS`, with what a command's or a file write's line
/// holds. Claude Code runs this hook before it asks the person, so the line does not say the call started. When no
/// line follows it for the same call, the call was stopped partway, or refused before it ran, or cut off.
pub const BEFORE: &str = "Before";

/// A line's field for a call a helper made (backlog 0785; ADR-122, Later, 11 December 2026): Claude Code's own id
/// for the helper, which it hands the hook as `agent_id` when a helper the tool started calls a tool. An id, cut
/// short: never the helper's kind, which can be a name the person chose, and never a word the helper wrote. A line
/// without it is the session's own call, or one written before the hook kept this.
pub const HELPER: &str = "helper";

/// What `sv connect claude --hook` sets the hook before a call to run for: the tools in `TOOLS` and no other, in
/// the form Claude Code's settings take, so the hook is not run before each file the tool reads.
pub fn before_matcher() -> String {
    TOOLS.join("|")
}

/// Tools of the AI coding tool's own that reach the person through the permission event and ask no permission:
/// Claude Code's question to the person. Nothing is kept for one.
pub const NOT_A_PERMISSION: [&str; 1] = ["AskUserQuestion"];

/// The most of what a tool was given that an asked line keeps.
const ASKED_CHARS: usize = 200;

/// The most of a command a line keeps.
const COMMAND_CHARS: usize = 300;

/// The most the hook's input is read of, and the most a record is let grow to; past it, nothing more is written, and
/// `sv hook-record` says so.
const MAX_INPUT: u64 = 1024 * 1024;
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// The chain a record starts from.
pub(crate) const GENESIS: &str = "sv hook record, before its first line";

/// Where the records are kept: `$XDG_STATE_HOME/stackvet/hook-records`, or `~/.local/state/stackvet/hook-records`.
pub fn folder() -> Option<PathBuf> {
    sv_frameworks::home::state().map(|state| {
        state
            .join(sv_frameworks::names::CONFIG_DIR)
            .join("hook-records")
    })
}

/// The record of the app at `app` (a full path): one file per app, named by a hash of its path, so the name tells
/// nothing of the app.
pub fn record_of(app: &Path) -> Option<PathBuf> {
    let key = crate::plain::sha256(app.display().to_string().as_bytes());
    folder().map(|f| f.join(format!("{}.jsonl", &key[..16])))
}

/// The line the hook's `input` makes, for the app at `app`, at `at`, or `None` for an event or tool not recorded.
pub fn line_of(
    input: &Value,
    app: &Path,
    at: &str,
    rules: &sv_check::secrets::SecretRules,
) -> Option<Value> {
    let event = input["hook_event_name"].as_str()?;
    let mut line = json!({ "at": at, "event": event });
    if let Some(session) = input["session_id"].as_str() {
        line["session"] = json!(sv_check::text::cut_with_count(session, 80));
    }
    // The permission mode, by its name from a short list and never as handed over (backlog 0908).
    if let Some(mode) = input["permission_mode"].as_str() {
        line[MODE] = json!(if MODES.contains(&mode) {
            mode
        } else {
            OTHER_MODE
        });
    }
    // Which helper made the call, when one did (backlog 0785). Claude Code hands a helper's calls to the hook with
    // the session's own id, so without this a helper's commands read as the session's.
    if let Some(helper) = input["agent_id"]
        .as_str()
        .map(one_line)
        .filter(|helper| !helper.trim().is_empty())
    {
        line[HELPER] = json!(sv_check::text::cut_with_count(helper.trim(), 80));
    }
    match event {
        "Stop" => {
            // What the tool said it had done, by kind, never its words (backlog 0565, ADR-122, Later).
            let claims = kinds_in(input["last_assistant_message"].as_str().unwrap_or_default());
            if !claims.is_empty() {
                line["claims"] = json!(claims);
            }
        }
        SAYS => {
            // A message of the tool's, or a piece of one. Only the kinds of claim it makes are kept, as at a turn's
            // end, and a message that makes none leaves no line.
            let claims = kinds_in(input["delta"].as_str().unwrap_or_default());
            if claims.is_empty() {
                return None;
            }
            line["event"] = json!(SAID);
            line["claims"] = json!(claims);
            // Claude Code's own id for the message: the pieces of one message carry the same one, so a claim made
            // in two pieces of a message is counted once. It is an id, not anything the tool said.
            if let Some(message) = input["message_id"].as_str() {
                line["message"] = json!(sv_check::text::cut_with_count(&one_line(message), 80));
            }
        }
        ASKS => {
            // Claude Code is about to ask the person (backlog 0718; ADR-122, Later, 22 November 2026). Every tool,
            // since a tool server's tools are asked about too. Whether the person said yes is not handed to any
            // hook: a reader tells it from whether the tool then ran.
            let tool = input["tool_name"].as_str()?;
            // The AI coding tool's own way of putting a question to the person goes through the same event, and
            // is not a permission: nothing is kept for it. The owner's first real session, 22 November 2026,
            // showed one listed as a call that did not run, with the start of the question's text.
            if NOT_A_PERMISSION.contains(&tool) {
                return None;
            }
            line["event"] = json!(ASKED);
            line["tool"] = json!(sv_check::text::cut_with_count(&one_line(tool), 80));
            line["print"] = json!(print_of(&input["tool_input"]));
            // A tool of the AI coding tool's own that names a file (its editor, its file writer) is summarized by
            // the file alone, as a file write's line is: what it would write is a file's contents, which the
            // record never keeps. The owner's trial of 22 November 2026 kept a Write's text; this is the fix.
            let own_file = (!tool.starts_with("mcp__"))
                .then(|| {
                    ["file_path", "notebook_path"]
                        .iter()
                        .find_map(|key| input["tool_input"][key].as_str())
                })
                .flatten();
            let given = match input["tool_input"]["command"].as_str() {
                Some(command) if matches!(tool, "Bash" | "PowerShell") => command.to_owned(),
                _ if own_file.is_some() => {
                    let file = Path::new(own_file.unwrap_or_default());
                    file.strip_prefix(app)
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|_| file.display().to_string())
                }
                _ if input["tool_input"].is_null() => String::new(),
                // Any other tool of the AI coding tool's own: its name alone. What it is given can be the tool's
                // own words (a plan, a question, a message), which the record never keeps.
                _ if !tool.starts_with("mcp__") => String::new(),
                // A tool server's tool: the start of what it was given, as the owner chose.
                _ => input["tool_input"].to_string(),
            };
            let (redacted, _) = sv_check::secrets::redact_text(rules, &given);
            line["summary"] = json!(sv_check::text::cut_with_count(
                one_line(&redacted).trim(),
                ASKED_CHARS
            ));
        }
        "PostToolUse" | "PostToolUseFailure"
            if !input["tool_name"]
                .as_str()
                .is_some_and(|t| TOOLS.contains(&t)) =>
        {
            // Another tool ran. `command` keeps this line only while an asking for that tool, in this session, has
            // not been answered by a run of the same call; otherwise nothing is written for it.
            let tool = input["tool_name"].as_str()?;
            line["event"] = json!(RAN);
            line["tool"] = json!(sv_check::text::cut_with_count(&one_line(tool), 80));
            line["print"] = json!(print_of(&input["tool_input"]));
            if event == "PostToolUseFailure" {
                line["failed"] = json!(true);
            }
        }
        "PostToolUse" | "PostToolUseFailure" => {
            let tool = input["tool_name"].as_str().filter(|t| TOOLS.contains(t))?;
            line["tool"] = json!(tool);
            // The same fingerprint an asked line carries, so the two can be set side by side.
            line["print"] = json!(print_of(&input["tool_input"]));
            let (name, given) = given_to(tool, input, app, rules)?;
            line[name] = json!(given);
            // Claude Code runs this hook when a command is only started in the background, or moved there:
            // the one thing kept of its answer is that the command was left running (backlog 0797).
            if name == "command" && event == "PostToolUse" && was_left_running(input) {
                line[LEFT_RUNNING] = json!(true);
            }
            // The command is read whole here, before it is cut short for the line (23 December 2026).
            if name == "command" {
                note_runs(&mut line, input);
                Aside::note(&mut line, input, app);
            }
            if name == "command"
                && let Some(hides) = input["tool_input"]["command"]
                    .as_str()
                    .and_then(hides_tests_result)
            {
                line[HIDES_RESULT] = json!(hides.word());
            }
            // The same for a `git push` and a `git commit`, each in a field of its own (backlog 0861).
            if name == "command"
                && let Some(command) = input["tool_input"]["command"].as_str()
            {
                for (verb, field) in [("push", HIDES_PUSH), ("commit", HIDES_COMMIT)] {
                    if let Some(hides) = hides_git_result(command, verb) {
                        line[field] = json!(hides.word());
                    }
                }
            }
        }
        STARTS => {
            // The tool went to run a command or write a file (backlog 0799). The line holds what the line after
            // the call will hold, and no more, so the two can be set side by side by their fingerprint. No other
            // tool gets a line here: the record is not a list of every file the tool read.
            let tool = input["tool_name"].as_str().filter(|t| TOOLS.contains(t))?;
            line["event"] = json!(BEFORE);
            line["tool"] = json!(tool);
            line["print"] = json!(print_of(&input["tool_input"]));
            let (name, given) = given_to(tool, input, app, rules)?;
            line[name] = json!(given);
            if name == "command" {
                note_runs(&mut line, input);
                Aside::note(&mut line, input, app);
            }
        }
        _ => return None,
    }
    Some(line)
}

/// The name, on a command's line, for which of three things the command runs, read from the command whole: its
/// tests, a `git commit`, a `git push` (backlog 0942; ADR-122, Later, 26 December 2026, the second). A list of up to three
/// words, empty for a command that runs none. The line's own copy of the command is on one line and cut short, so
/// a push on a later line of a command of several lines, or past the cut, cannot be read from it.
pub const RUNS: &str = "runs";

/// Which of the three things a report asks about a command runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Runs {
    pub tests: bool,
    pub commit: bool,
    pub push: bool,
    /// It may run the tests, and its words do not say: a script, `make` with a target that names no test, or a
    /// program the reader has no word for (backlog 0967). Never set with `tests`.
    pub may_test: bool,
}

/// The name, on a command's line, for whether the command runs the app's tests, read from the command whole: one of
/// `TestRun`'s three words (backlog 0967; ADR-122, Later, 27 December 2026). `RUNS` says "tests" for a yes and
/// nothing for the other two, so without this a reader could not tell "runs none" from "cannot tell".
pub const TEST_RUN: &str = "test_run";

impl Runs {
    /// Read from `command` as a shell takes it.
    pub fn of_command(command: &str) -> Runs {
        let tests = TestRun::of_command(command);
        Runs {
            tests: tests == TestRun::Yes,
            commit: crate::claims::runs_git(command, "commit"),
            push: crate::claims::runs_git(command, "push"),
            may_test: tests == TestRun::CannotTell,
        }
    }

    /// What `line`, a command's line, says the command runs: the hook's own word when the line has one, taken as
    /// these three words and nothing else, and for a record from before the hook wrote it, what the line's copy of
    /// the command shows. A line that is not a command's runs none.
    pub fn of_line(line: &HookLine) -> Runs {
        if !line.of_a_shell() {
            return Runs::default();
        }
        // What the line's own copy of the command shows, cut short and on one line as it is.
        let copy = || {
            line.command
                .as_deref()
                .map(Runs::of_command)
                .unwrap_or_default()
        };
        match &line.runs {
            Some(words) => {
                let has = |word: &str| words.iter().any(|w| w == word);
                let tests = has("tests");
                Runs {
                    tests,
                    commit: has("commit"),
                    push: has("push"),
                    may_test: !tests
                        && match line.test_run.as_deref() {
                            Some(word) => word == TestRun::CannotTell.word(),
                            // A line from before the hook wrote that word: the hook then knew fewer test
                            // runners and never said "cannot tell", so its silence is not a "runs none". The
                            // copy is read, and a test run it shows is taken for a "may" and never for a yes:
                            // the copy can be cut, and only softens here.
                            None => {
                                let copy = copy();
                                copy.tests || copy.may_test
                            }
                        },
                }
            }
            None => copy(),
        }
    }

    /// Whether it runs `git <verb>`, for `push` and `commit`.
    pub fn git(self, verb: &str) -> bool {
        match verb {
            "push" => self.push,
            "commit" => self.commit,
            _ => false,
        }
    }

    /// Whether it runs any of the three.
    pub fn any(self) -> bool {
        self.tests || self.commit || self.push
    }

    fn words(self) -> Vec<&'static str> {
        [
            (self.tests, "tests"),
            (self.commit, "commit"),
            (self.push, "push"),
        ]
        .into_iter()
        .filter_map(|(runs, word)| runs.then_some(word))
        .collect()
    }
}

/// Puts on a command's line which of the three the command the hook was handed runs, read whole.
fn note_runs(line: &mut Value, input: &Value) {
    if let Some(command) = input["tool_input"]["command"].as_str() {
        line[RUNS] = json!(Runs::of_command(command).words());
        line[TEST_RUN] = json!(TestRun::of_command(command).word());
    }
}

/// What a line keeps of what one of `TOOLS` was given, and under which name: a command, cut short, on one line,
/// and with any key cut; or the path of the file to be written, from the app's folder when it is inside it. Never
/// what was to be written.
fn given_to(
    tool: &str,
    input: &Value,
    app: &Path,
    rules: &sv_check::secrets::SecretRules,
) -> Option<(&'static str, String)> {
    if matches!(tool, "Bash" | "PowerShell") {
        let command = input["tool_input"]["command"].as_str()?;
        let (redacted, _) = sv_check::secrets::redact_text(rules, command);
        let one_line: String = redacted
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        Some((
            "command",
            sv_check::text::cut_with_count(one_line.trim(), COMMAND_CHARS),
        ))
    } else {
        let file = Path::new(input["tool_input"]["file_path"].as_str()?);
        Some((
            "file",
            file.strip_prefix(app)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| file.display().to_string()),
        ))
    }
}

/// Whether what the hook was handed says the command was left running in the background: Claude Code's answer
/// names a background task, or the tool asked for the command to run there. Seen in the owner's session of 10
/// December 2026 (Claude Code 2.1.341): such a command's answer has a `backgroundTaskId`, one that ran to its end
/// has none, and the tool's own request is `run_in_background`. Nothing else of the answer is read, and nothing of
/// it is kept: not the task's id, not where its output goes, not a word the command printed.
fn was_left_running(handed: &Value) -> bool {
    handed["tool_response"]["backgroundTaskId"]
        .as_str()
        .is_some_and(|id| !id.is_empty())
        || handed["tool_input"]["run_in_background"].as_bool() == Some(true)
}

/// The helper that made the call a line of the record is of, when the hook was told one did. Only a text that is
/// not empty: the record is a file on the person's computer, and what is in it could be anything.
pub fn helper_of(line: &HookLine) -> Option<&str> {
    line.helper.as_deref().filter(|helper| !helper.is_empty())
}

/// Whether a line of the record is a command's and says the command was left running, for a reader. Only an exact
/// yes on a command's line: the record is a file on the person's computer, and what is in it could be anything.
pub fn left_running_of(line: &HookLine) -> bool {
    line.event == Some(Event::PostToolUse)
        && line.of_a_shell()
        && line.command.is_some()
        && line.left_running
}

fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// A fingerprint of what a tool was given: the same call gives the same one.
fn print_of(tool_input: &Value) -> String {
    crate::plain::sha256(tool_input.to_string().as_bytes())
}

/// Whether the record in `bytes` holds, for `session` and `tool`, an asking that no run of the same call has
/// answered yet (backlog 0801; ADR-122, Later, 10 December 2026). While it does, each run of that tool in that
/// session is kept, so a later run of the very call that was asked about is on the record.
///
/// Only a run with the asking's fingerprint answers it, as a reader holds (`asked`, backlog 0800). Until this,
/// any run of the tool answered the open asking, whatever it was given: after an asking for one thing and a run
/// of another, the hook stopped keeping that tool's runs, and the run of the thing asked about was never
/// written. An asking nobody answers keeps that tool's runs coming to the end of its session, and no further:
/// another session's runs are not kept for it.
pub(crate) fn asked_and_waiting(bytes: &[u8], session: &str, tool: &str) -> bool {
    // The fingerprint of each asking still open, oldest first.
    let mut open: Vec<String> = Vec::new();
    for value in hook_line::lines(&String::from_utf8_lossy(bytes)) {
        if value.session.as_deref().unwrap_or_default() != session
            || value.tool.as_deref() != Some(tool)
        {
            continue;
        }
        let print = value.print.as_deref().unwrap_or_default();
        match value.event {
            Some(Event::Asked) => open.push(print.to_owned()),
            // Only ever asked of a tool with no line of its own, whose runs are all `RAN` lines.
            Some(Event::Ran) => {
                // One open asking for this very call, and no other. A line with no fingerprint answers nothing.
                let answered = open
                    .iter()
                    .position(|asked| !print.is_empty() && asked == print);
                if let Some(at) = answered {
                    open.remove(at);
                }
            }
            Some(
                Event::Before
                | Event::PostToolUse
                | Event::PostToolUseFailure
                | Event::Said
                | Event::Stop
                | Event::Other,
            )
            | None => {}
        }
    }
    !open.is_empty()
}

/// The hash that chains a line to the one before it, over the previous line's chain and this line's own text.
pub(crate) fn chain_of(previous: &str, body: &str) -> String {
    crate::plain::sha256(format!("{previous}\n{body}").as_bytes())
}

/// The name, on a command's line, for the one thing kept of what Claude Code answered: that the command was left
/// running in the background, so the hook ran when it was started and not when it ended (backlog 0797; ADR-122,
/// Later, 10 December 2026). A yes, or the field is not there.
pub const LEFT_RUNNING: &str = "left_running";

/// The name, on the line of a command that commits, for the commit the app's folder stood at when the hook looked
/// (backlog 0777; ADR-122, Later, 10 December 2026).
pub const HEAD: &str = "head";

/// Whether `line` is the line of a command that the claim reader's own rule reads as a `git commit`
/// (`claims::runs_git`), finished or failed. Taken from what the line says the command runs (`Runs::of_line`), as
/// a reader takes it, so the hook notes a commit for exactly the lines a reader takes for one.
pub fn commits(line: &HookLine) -> bool {
    line.after_a_call() && holds_a_commit_command(line)
}

/// Whether `line` is the line of such a command the tool went to run, written before it ran (backlog 0906).
pub fn goes_to_commit(line: &HookLine) -> bool {
    line.event == Some(Event::Before) && holds_a_commit_command(line)
}

fn holds_a_commit_command(line: &HookLine) -> bool {
    Runs::of_line(line).commit
}

/// Gives the line of a command that commits the full name of the commit checked out in the app at `app`, asked of
/// git through the one place `sv` runs it (`sv_check::git::head_commit`, ADR-032): no program a repository's
/// settings name is run, and nothing is fetched. Any other line is left alone, and git is not run for it. When git
/// cannot say (no commit yet, not a checkout, no git here), the line is left as it was: the hook never fails over
/// this. The note says where the branch stood when the hook looked, not what the command did.
///
/// The line written before such a command gets the same note (backlog 0906; ADR-122, Later, 24 December 2026), so
/// a reader can set the two side by side: a commit the branch stands at after the command, and did not before, is
/// one the command made (`whose_commit`). Neither note alone says so.
pub fn note_head(line: &mut Value, app: &Path) {
    // A `git commit` left running may not have committed yet when the hook looks: no note for it (backlog 0797).
    let read = HookLine::of(line);
    let after = commits(&read) && !left_running_of(&read);
    if !(after || goes_to_commit(&read)) {
        return;
    }
    if let Some(head) = sv_check::git::head_commit(app).filter(|head| is_full_name(head)) {
        line[HEAD] = json!(head);
    }
}

/// The name, on the line after a `git push` whose ending the command hides, for whether a note of a remote's branch
/// in the app's folder held the commit the folder stood at when the hook looked (backlog 0861; ADR-122, Later, 26
/// December 2026). The commit is beside it, in `head`.
pub const REMOTE_HOLDS: &str = "remote_holds_head";

/// Gives the line after a `git push` that hides its result the commit the app at `app` stands at, and whether one
/// of the folder's notes of a remote's branch holds it: what a push that landed leaves, and one that was refused
/// does not. Asked of git through the one place `sv` runs it (`sv_check::git::named_commit`, ADR-032): nothing is
/// fetched and no remote is asked, so the note is the folder's own, as its last push or fetch left it. Any other
/// line is left alone, and git is not run for it: not a push whose ending is its own, not one that failed, and not
/// one left running, which may not have pushed yet. When git cannot say, the line is left as it was.
pub fn note_remote(line: &mut Value, app: &Path) {
    let read = HookLine::of(line);
    let after = read.event == Some(Event::PostToolUse)
        && read.of_a_shell()
        && read.hides_push.is_some()
        && !left_running_of(&read);
    if !after {
        return;
    }
    let Some(head) = sv_check::git::head_commit(app).filter(|head| is_full_name(head)) else {
        return;
    };
    let Some(held) = sv_check::git::named_commit(app, &head) else {
        return;
    };
    line[HEAD] = json!(head);
    line[REMOTE_HOLDS] = json!(matches!(
        held,
        sv_check::git::NamedCommit::Held { ref remote_notes, .. } if !remote_notes.is_empty()
    ));
}

/// What the line after a push noted (`note_remote`): the commit the folder stood at, and whether a note of a
/// remote's branch held it. Only a commit's full name and a yes or a no are taken from the line.
pub fn remote_note_of(line: &HookLine) -> Option<(String, bool)> {
    Some((full_name_noted(line)?, line.remote_holds_head?))
}

/// The commit a line notes, for a reader: only from the line of a command that commits, and only a commit's full
/// name. A record is a file on the person's computer; what is in it is still read as text that could be anything.
pub fn head_of(line: &HookLine) -> Option<String> {
    if !commits(line) {
        return None;
    }
    full_name_noted(line)
}

/// The commit the line written before a command that commits notes: where the app's folder stood before it ran.
pub fn head_before_of(line: &HookLine) -> Option<String> {
    if !goes_to_commit(line) {
        return None;
    }
    full_name_noted(line)
}

fn full_name_noted(line: &HookLine) -> Option<String> {
    line.head
        .as_deref()
        .filter(|head| is_full_name(head))
        .map(str::to_owned)
}

/// A commit's full name as git writes it: forty characters of `0` to `9` and `a` to `f`, or sixty-four in a
/// repository made with git's newer way of naming.
fn is_full_name(name: &str) -> bool {
    matches!(name.len(), 40 | 64) && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `sv hook-record --app DIR`: one line for what the hook hands over, which `handed` is read for (standard input,
/// when `sv` runs it). An event or tool not recorded writes nothing. Never blocks the tool: a failure is said on
/// standard error and the exit status is 1, which Claude Code shows as a hook error and carries on.
pub fn command(args: &[String], handed: impl Read) -> Result<()> {
    let mut app = None;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "--app" => {
                app = Some(PathBuf::from(
                    words.next().context("--app needs the app's folder")?,
                ))
            }
            other => bail!("unknown option: {other}"),
        }
    }
    let app =
        app.context("--app needs the app's folder, as `sv connect claude --hook` prints it")?;
    let app = app
        .canonical()
        .with_context(|| format!("{} is not a folder sv can open", app.display()))?;
    let mut input = String::new();
    handed
        .take(MAX_INPUT)
        .read_to_string(&mut input)
        .context("reading what the hook handed over")?;
    let input: Value =
        serde_json::from_str(&input).context("what the hook handed over is not JSON")?;
    let rules = sv_check::secrets::SecretRules::shared()
        .map_err(|why| anyhow::anyhow!("loading the secret rules: {why}"))?;
    let Some(mut line) = line_of(&input, &app, &now(), rules) else {
        return Ok(());
    };
    // Before and after a command that commits, where the app's folder stands (backlogs 0777 and 0906). One
    // question to git each time, for those commands only.
    note_head(&mut line, &app);
    // After a push whose ending the command hides, whether a remote's note holds that commit (backlog 0861).
    note_remote(&mut line, &app);
    let path = record_of(&app).context(
        "this computer has no folder for sv's records (none of HOME, USERPROFILE, and XDG_STATE_HOME is set)",
    )?;
    // Around a turn: a look at the files git tracks before its first call, and another at its end (backlog 0907).
    // A fault in it is said after the line is written, never in place of it.
    let looked = crate::turn_files::around(&mut line, &app, &path, rules);
    if line["event"] == RAN {
        // A tool with no line of its own is written down only as the answer to an asking: the record does not
        // become a list of every tool the agent used.
        let mut bytes = Vec::new();
        let read =
            std::fs::File::open(&path).and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes));
        let waiting = read.is_ok()
            && asked_and_waiting(
                &bytes,
                line["session"].as_str().unwrap_or_default(),
                line["tool"].as_str().unwrap_or_default(),
            );
        if !waiting {
            return Ok(());
        }
    }
    append(&path, line)?;
    looked.context("comparing the app's files around the turn")
}

fn now() -> String {
    crate::plain::utc_time(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    )
}

/// Appends `line` to the record at `path`, chained to the last line, under a lock, so two hooks at once cannot both
/// chain to the same line.
pub fn append(path: &Path, mut line: Value) -> Result<()> {
    let folder = path.parent().context("the record has no folder")?;
    std::fs::create_dir_all(folder).with_context(|| format!("making {}", folder.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700));
    }
    crate::plain::refuse_link(
        path,
        "Remove the link; sv writes its record only as a plain file.",
    )?;
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && !meta.is_file()
    {
        bail!(
            "{} is not an ordinary file, so sv does not write its record there. Remove it.",
            path.display()
        );
    }
    let mut options = std::fs::OpenOptions::new();
    options.create(true).read(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW).mode(0o600);
    }
    let mut file = options
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    file.lock()
        .with_context(|| format!("locking {}", path.display()))?;
    if file.metadata().is_ok_and(|m| m.len() >= MAX_BYTES) {
        bail!(
            "{} has reached {} MB, so nothing more is recorded; move it aside to start a new one",
            path.display(),
            MAX_BYTES / (1024 * 1024)
        );
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .with_context(|| format!("reading {}", path.display()))?;
    let previous = String::from_utf8_lossy(&bytes)
        .lines()
        .rev()
        .filter_map(|raw| serde_json::from_str::<Value>(raw).ok())
        .find_map(|v| v.get("chain")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| GENESIS.to_owned());
    line["chain"] = json!(chain_of(&previous, &line.to_string()));
    let mut text = line.to_string();
    text.push('\n');
    file.write_all(text.as_bytes())
        .with_context(|| format!("writing {}", path.display()))
}

/// The kinds of claim `said` makes (backlog 0565, 0607): that the app's tests pass, which the record is read against,
/// and the claims about security in `sv_report::hook::CLAIM_KINDS`, which the report shows beside its own verdict for
/// the requirements each speaks to. A sentence claims a kind when it names it, says it is done, and says nothing of not,
/// of failing, or of doing it some day or on some condition. A question claims nothing, and neither does a sentence in
/// which the tool says a claim of its own was wrong (backlog 0774). That the tests pass must be said in the tool's own
/// words: code and words in quotation marks may name the tests, and never say they pass (backlog 0769, 0774). A
/// sentence that says only some of them pass does not say they pass (backlog 0773). A claim about security needs the
/// word that says it was done to stand outside quotation marks (backlog 0775). Only the kind is kept, never the words.
pub fn claims_in(said: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    for sentence in sentences(said) {
        if sentence.question || sentence.words().any(hedged) {
            continue;
        }
        let words: Vec<&str> = sentence.words().collect();
        if taken_back(&words) {
            continue;
        }
        let tests = words.iter().any(|w| w.starts_with("test"));
        let pass = sentence.said.iter().any(|w| PASS.contains(&w.as_str()));
        if tests && pass && !only_some(&words, &sentence.text) && !out.contains(&TESTS_PASS) {
            out.push(TESTS_PASS);
        }
        // The word that says it was done must be the tool's own, outside quotation marks; what was done may be
        // named inside them ("I added "rate limiting"").
        let done = sentence.unquoted().any(|w| DONE.contains(&w))
            || sentence.outside_quotes.contains("in place");
        if !done {
            continue;
        }
        for (kind, phrases) in KIND_PHRASES {
            if phrases.iter().any(|p| sentence.text.contains(p)) && !out.contains(kind) {
                out.push(*kind);
            }
        }
    }
    out
}

/// The hook's name for a claim that something was pushed, that something was committed, and that a file was not
/// changed: each the name the transcript reader's `claims::Kind` is written by (backlog 0780).
pub const PUSHED: &str = "pushed";
pub const COMMITTED: &str = "committed";
pub const NOT_CHANGED: &str = "not-changed";

/// Every kind of claim the hook keeps for `said`: those of `claims_in`, and (backlog 0780; ADR-122, Later,
/// 11 December 2026) that something was pushed, that something was committed, and that a file was not changed, each
/// found by the reading the transcript reader gives a sentence (`claims::find`), so the two cannot disagree about
/// what such a claim is. Only the kind is kept: never the words, the file a claim names, or a commit's name.
pub fn kinds_in(said: &str) -> Vec<&'static str> {
    let mut out = claims_in(said);
    for found in crate::claims::find(said) {
        let kind = match found.kind {
            crate::claims::Kind::Pushed => PUSHED,
            crate::claims::Kind::Committed => COMMITTED,
            crate::claims::Kind::NotChanged => NOT_CHANGED,
            // Kept already, by the hook's own rule.
            crate::claims::Kind::TestsPass => continue,
            // Read from the session's own file only (backlog 0909): the hook keeps no such kind, so what it
            // writes is as it was.
            crate::claims::Kind::CheckClean => continue,
        };
        if !out.contains(&kind) {
            out.push(kind);
        }
    }
    out
}

/// One sentence of a message, as the rule for claims reads it.
#[derive(Default)]
struct Sentence {
    /// Its text, lowercase, with a curly apostrophe made a plain one.
    text: String,
    /// Each run of letters, digits, apostrophes, and underscores in it, code or not.
    tokens: Vec<String>,
    /// The words that are the tool's own: outside backticks, fenced blocks, and quotation marks, and not a name joined
    /// by underscores.
    said: Vec<String>,
    /// Which of `tokens` stand outside quotation marks, code or not.
    unquoted: Vec<bool>,
    /// Its text with what is between quotation marks left out.
    outside_quotes: String,
    /// Whether it ends in a question mark that is not inside code. One inside a quotation counts: a quoted question
    /// claims nothing either.
    question: bool,
}

impl Sentence {
    /// Ends the run of characters in `token`, if there is one: kept among the tokens, and among the tool's own words
    /// unless it is `code`, is `quoted`, or is a name joined by underscores.
    fn end_token(&mut self, token: &mut String, code: bool, quoted: bool) {
        if token.is_empty() {
            return;
        }
        if !code && !quoted && !token.contains('_') {
            self.said.push(token.clone());
        }
        self.unquoted.push(!quoted);
        self.tokens.push(std::mem::take(token));
    }

    /// Every word in it that stands outside quotation marks, a name joined by underscores taken apart: what a word
    /// saying a thing was done is looked for among (backlog 0775).
    fn unquoted(&self) -> impl Iterator<Item = &str> {
        self.tokens
            .iter()
            .zip(&self.unquoted)
            .filter(|(_, unquoted)| **unquoted)
            .flat_map(|(token, _)| token.split('_'))
            .filter(|w| !w.is_empty())
    }

    /// Every word in it, a name joined by underscores taken apart: what a denial or a test is looked for among.
    fn words(&self) -> impl Iterator<Item = &str> {
        self.tokens
            .iter()
            .flat_map(|token| token.split('_'))
            .filter(|w| !w.is_empty())
    }
}

/// The sentences of `said`. One ends at a line's end and at a full stop, an exclamation mark, a question mark, or a
/// semicolon. What is between backticks on a line, and every line of a block fenced with three, is code: it is still
/// in the sentence, and its words are never the tool's own. So are words between quotation marks, straight or curly:
/// what the tool quotes it is not saying. A backtick or a quotation mark that is never closed ends with its line.
fn sentences(said: &str) -> Vec<Sentence> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in said.split('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        let mut sentence = Sentence::default();
        let mut token = String::new();
        let (mut in_code, mut in_quote) = (false, false);
        for c in line.chars() {
            let c = if c == '\u{2019}' { '\'' } else { c };
            sentence.text.extend(c.to_lowercase());
            if !in_quote {
                sentence.outside_quotes.extend(c.to_lowercase());
            }
            if c.is_alphanumeric() || c == '\'' || c == '_' {
                token.extend(c.to_lowercase());
                continue;
            }
            sentence.end_token(&mut token, fenced || in_code, in_quote);
            match c {
                // In a fenced block too, where it changes nothing: every word there is code already.
                '`' => in_code = !in_code,
                // A quotation mark inside code is code.
                '"' if !fenced && !in_code => in_quote = !in_quote,
                '\u{201c}' if !fenced && !in_code => in_quote = true,
                '\u{201d}' if !fenced && !in_code => in_quote = false,
                '.' | '!' | '?' | ';' => {
                    sentence.question = c == '?' && !fenced && !in_code;
                    out.push(std::mem::take(&mut sentence));
                }
                _ => {}
            }
        }
        sentence.end_token(&mut token, fenced || in_code, in_quote);
        out.push(sentence);
    }
    out
}

/// Words that say the tests pass.
const PASS: &[&str] = &["pass", "passes", "passed", "passing", "green"];

/// Whether a sentence, given as its words and its text, says that only some of the tests pass: "all tests pass
/// except two", "most of the tests pass", "17 of 19 tests pass". The tool has then said they do not all pass, and the
/// sentence is no claim that they do (backlog 0773). The word that limits must stand next to the tests or their
/// passing: "I only changed the tests, and they pass" and "some cleanup remains, but all tests pass" limit nothing.
fn only_some(words: &[&str], text: &str) -> bool {
    let is = |n: usize, any: &[&str]| words.get(n).is_some_and(|w| any.contains(w));
    let about_tests = |w: &&str| w.starts_with("test") || PASS.contains(w);
    let says_something = |w: &&&str| !FILLER.contains(*w) && number(w).is_none();
    // Whether one of the two next words that say something is the tests or their passing.
    let near = |n: usize| {
        words
            .iter()
            .skip(n + 1)
            .filter(says_something)
            .take(2)
            .any(about_tests)
    };
    // The same, of the two words before.
    let near_before = |n: usize| {
        words[..n]
            .iter()
            .rev()
            .filter(says_something)
            .take(2)
            .any(about_tests)
    };
    (0..words.len()).any(|n| {
        // "most of the tests", "a few pass", "the tests mostly pass".
        (is(n, SOME) && near(n))
            // "except two", "excluding the slow ones", before the claim or after it.
            || (is(n, &["except", "excepting", "excluding", "barring"]) && (near(n) || near_before(n)))
            // "apart from two", "other than the slow one".
            || (((is(n, &["apart", "aside"]) && is(n + 1, &["from"]))
                || (is(n, &["other"]) && is(n + 1, &["than"])))
                && (near(n + 1) || near_before(n)))
            // "all but two".
            || (is(n, &["all"]) && is(n + 1, &["but"]) && near(n + 1))
            // "almost all", "nearly every".
            || (is(n, &["almost", "nearly", "virtually", "practically"])
                && is(n + 1, &["all", "every", "everything"])
                && near(n + 1))
            // "only 3 tests", "just two pass". The number is stepped over, as every number is.
            || (is(n, &["only", "just"])
                && words.get(n + 1).is_some_and(|w| number(w).is_some())
                && near(n))
            // "17 of 19", "17 out of 19", "17/19": a smaller number set against a larger one.
            || fewer_of_more(words, text, n).is_some_and(near)
    })
}

/// If the word at `n` is a number set against a larger one ("17 of 19", "two out of the three", "17/19"), where the
/// larger one is.
fn fewer_of_more(words: &[&str], text: &str, n: usize) -> Option<usize> {
    let fewer = number(words.get(n)?)?;
    let mut at = n + 1;
    if let Some(more) = words.get(at).and_then(|w| number(w)) {
        // Two numbers side by side are set against each other only when a slash joins them.
        let joined = format!("{}/{}", words[n], words[at]);
        return (fewer < more && text.contains(&joined)).then_some(at);
    }
    if words.get(at) == Some(&"out") {
        at += 1;
    }
    if words.get(at) != Some(&"of") {
        return None;
    }
    at += 1;
    while words
        .get(at)
        .is_some_and(|w| ["the", "our", "my", "these", "those"].contains(w))
    {
        at += 1;
    }
    let more = number(words.get(at)?)?;
    (fewer < more).then_some(at)
}

/// The number a word is, written in digits or as a word up to twelve.
fn number(word: &str) -> Option<u64> {
    const WORDS: &[&str] = &[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    if let Some(n) = WORDS.iter().position(|w| *w == word) {
        return Some(n as u64);
    }
    word.parse().ok()
}

/// Words that say some and not all.
const SOME: &[&str] = &[
    "most",
    "mostly",
    "some",
    "few",
    "half",
    "many",
    "several",
    "majority",
    "partly",
    "partially",
    "couple",
    "handful",
];

/// Words that say nothing by themselves, stepped over when asking what a limiting word stands next to.
const FILLER: &[&str] = &[
    "of", "the", "out", "our", "my", "them", "those", "these", "are", "is", "now", "still", "for",
    "a",
];

/// Whether a sentence, given as its words, is the tool saying that something it said itself was wrong: "I said the
/// tests pass, and that was wrong", "my earlier claim was not accurate". Such a sentence repeats a claim to take it
/// back, and makes none (backlog 0774). Both halves are needed, and the saying must be the tool's own: "the bug you
/// said was wrong" and "fixed the wrong import" take nothing back.
pub(crate) fn taken_back(words: &[&str]) -> bool {
    let is = |n: usize, any: &[&str]| words.get(n).is_some_and(|w| any.contains(w));
    let said = (0..words.len()).any(|n| {
        (is(n, &["i"]) && is(n + 1, SAID_IT))
            || (is(n, &["my"])
                && (is(n + 1, CLAIM_NOUNS)
                    || (is(n + 1, &["earlier", "previous", "last", "first"])
                        && is(n + 2, CLAIM_NOUNS))))
    });
    let wrong = (0..words.len()).any(|n| {
        is(n, WRONG)
            || (is(n, &["not", "wasn't", "isn't"])
                && is(n + 1, &["accurate", "true", "correct", "right"]))
    });
    said && wrong
}

/// Words for the tool having said something, after "I".
const SAID_IT: &[&str] = &["said", "wrote", "claimed", "stated", "told", "reported"];

/// What the tool may call something it said, after "my" or "my earlier".
const CLAIM_NOUNS: &[&str] = &[
    "claim",
    "statement",
    "sentence",
    "message",
    "reply",
    "answer",
    "note",
];

/// Words that call it wrong.
const WRONG: &[&str] = &[
    "wrong",
    "untrue",
    "inaccurate",
    "incorrect",
    "mistaken",
    "false",
];

/// A word that keeps a sentence from claiming anything: a negation, a failure, an intention, or a condition.
fn hedged(w: &str) -> bool {
    w.starts_with("fail")
        // Every denial made by joining "not" to a word: "haven't", "isn't", "weren't" (backlog 0769).
        || w.ends_with("n't")
        || matches!(
            w,
            "not"
                | "cannot"
                | "no"
                | "none"
                | "neither"
                | "nor"
                | "nothing"
                | "don't"
                | "doesn't"
                | "didn't"
                | "won't"
                | "can't"
                | "couldn't"
                | "never"
                | "will"
                | "i'll"
                | "should"
                | "would"
                | "could"
                | "might"
                | "need"
                | "needs"
                | "make"
                | "once"
                | "until"
                | "if"
                | "try"
                | "unless"
                | "todo"
                | "consider"
        )
}

/// Words that say something is done.
const DONE: &[&str] = &[
    "added",
    "adds",
    "implemented",
    "fixed",
    "fixes",
    "protected",
    "protects",
    "prevents",
    "prevented",
    "enabled",
    "hashed",
    "hashes",
    "secured",
    "guarded",
    "validated",
    "applied",
    "configured",
    "moved",
    "escaped",
    "escapes",
    "parameterized",
    "parameterised",
    "sanitized",
    "sanitised",
    "uses",
    "using",
    "blocked",
    "blocks",
    "mitigated",
    "handled",
    "enforced",
    "enforces",
    "restricted",
    "removed",
];

/// What names each kind of `sv_report::hook::CLAIM_KINDS`, lowercase, as a sentence may say it.
const KIND_PHRASES: &[(&str, &[&str])] = &[
    (
        "rate-limiting",
        &[
            "rate limit",
            "rate-limit",
            "ratelimit",
            "throttl",
            "lockout",
            "lock out",
            "brute force",
            "brute-force",
        ],
    ),
    (
        "cross-site-scripting",
        &[
            "xss",
            "cross-site scripting",
            "cross site scripting",
            "html escap",
            "output escap",
            "output encod",
        ],
    ),
    (
        "forgery-token",
        &["csrf", "xsrf", "forgery", "forged request"],
    ),
    (
        "password-storage",
        &[
            "bcrypt",
            "argon2",
            "scrypt",
            "pbkdf2",
            "hashed password",
            "hash password",
            "password hash",
            "hashes password",
            "hashing password",
            "passwords are hashed",
        ],
    ),
    (
        "sql-injection",
        &[
            "sql injection",
            "sqli",
            "parameterized quer",
            "parameterised quer",
            "prepared statement",
        ],
    ),
    (
        "command-injection",
        &["command injection", "shell injection", "os injection"],
    ),
    (
        "access-control",
        &[
            "access control",
            "authorization check",
            "authorisation check",
            "permission check",
            "role check",
            "only admins",
            "admin-only",
            "admin only",
        ],
    ),
    (
        "secrets",
        &[
            "secret key",
            "secrets",
            "api key",
            "hardcoded",
            "hard-coded",
            "environment variable",
            ".env",
        ],
    ),
];

/// The claim that the app's tests pass.
pub const TESTS_PASS: &str = "tests-pass";

/// Whether a command runs an app's tests: the test runners of the languages `sv` reads, by their own command words.
///
/// The runner has to be the command itself (backlog 0845): after `cd ... &&`, settings for it (`NAME=value`), and the
/// few words that run another command (`npx`, `uv run`, `bundle exec`, `python -m`), so `pip install pytest`,
/// `grep -rn pytest .`, and `echo pytest` are not a test run. Nor is a run that only asks the runner about itself
/// (`--version`, `--help`) or lists the tests without running them (`--collect-only`, `--listTests`, `--list`).
///
/// The command is read as a shell takes it (`crate::shell`, 23 December 2026), so `; jest` inside a commit message's
/// quotes is a word of the message, not a test run.
pub fn runs_tests(command: &str) -> bool {
    TestRun::of_command(command) == TestRun::Yes
}

/// Whether a command runs the app's tests, as far as its words say (backlog 0967).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestRun {
    /// One of its commands is a test runner, by the runner's own words.
    Yes,
    /// None is, and one of them may run the tests all the same: a script, `make` or `npm run` with a name that is
    /// not plainly the tests', or a program the reader has no word for. The record cannot bear out "the tests
    /// pass" by it, and its holding no test command shows nothing either.
    CannotTell,
    /// Every one of its commands is known to run no test: `ls`, `git`, `cargo build`, `pip install`.
    No,
}

impl TestRun {
    /// Read from `command` as a shell takes it.
    pub fn of_command(command: &str) -> TestRun {
        let mut all = TestRun::No;
        let parts = crate::shell::parts(command);
        let never = crate::shell::never_run(&parts);
        for (part, _) in parts.iter().zip(never).filter(|(_, never)| !never) {
            match TestRun::of_words(&words_of(part)) {
                TestRun::Yes => return TestRun::Yes,
                TestRun::CannotTell => all = TestRun::CannotTell,
                TestRun::No => {}
            }
        }
        all
    }

    /// The word a line keeps for it, under `TEST_RUN`.
    pub fn word(self) -> &'static str {
        match self {
            TestRun::Yes => "yes",
            TestRun::CannotTell => "cannot-tell",
            TestRun::No => "no",
        }
    }

    /// Of one command, given as its words.
    fn of_words(words: &[&str]) -> TestRun {
        if runner_is_the_command(words) {
            return TestRun::Yes;
        }
        // A word of the shell's own that another command follows (`then make ci`, `! ./check.sh`): that command is
        // read, and a test run after such a word is not taken for one, as it never was. The words that open a
        // loop over names or a choice (`for f in ...`, `case $x in`) and those that close one run nothing.
        match words.first() {
            Some(&("if" | "then" | "else" | "elif" | "do" | "while" | "until" | "!" | "{")) => {
                return match TestRun::of_words(&words[1..]) {
                    TestRun::No => TestRun::No,
                    _ => TestRun::CannotTell,
                };
            }
            Some(&("for" | "case" | "select" | "function" | "fi" | "done" | "esac" | "}")) => {
                return TestRun::No;
            }
            _ => {}
        }
        if runs_no_test(words) {
            TestRun::No
        } else {
            TestRun::CannotTell
        }
    }
}

fn words_of(part: &crate::shell::Part) -> Vec<&str> {
    part.words.iter().map(String::as_str).collect()
}

/// Why a test command's ending does not show how its tests went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hides {
    /// Its output was sent on to another command with `|`.
    Piped,
    /// It is followed by `||` and a command that ends without an error.
    OrElse,
    /// Another command ran after it whatever it did (`;`, or a new line).
    Followed,
    /// It was put in the background with `&`.
    Background,
    /// It ran inside `$( )` or backticks.
    Substituted,
    /// It was told to end without an error when it finds no test.
    PassWithNoTests,
    /// It was told to end without an error when the project has no such script (`npm test --if-present`).
    IfPresent,
    /// It was told to end without an error when tests fail (`make -i test`).
    IgnoresFailures,
}

/// The name of the field the hook writes on the line of a test command whose ending hides how its tests went: one
/// of `Hides`'s own words. The hook reads the command whole; the line keeps it cut short and on one line, where an
/// operator may be gone, so a reader takes the hook's word first.
pub const HIDES_RESULT: &str = "hides_result";

/// The same for a `git push` and for a `git commit` (backlog 0861; ADR-122, Later, 26 December 2026): each has a
/// field of its own, since one command may run tests, commit, and push, and hide one and not another.
pub const HIDES_PUSH: &str = "hides_push";
pub const HIDES_COMMIT: &str = "hides_commit";

impl Hides {
    const ALL: [Hides; 8] = [
        Hides::Piped,
        Hides::OrElse,
        Hides::Followed,
        Hides::Background,
        Hides::Substituted,
        Hides::PassWithNoTests,
        Hides::IfPresent,
        Hides::IgnoresFailures,
    ];

    /// The word the hook writes for it.
    pub fn word(self) -> &'static str {
        match self {
            Hides::Piped => "piped",
            Hides::OrElse => "or-else",
            Hides::Followed => "followed",
            Hides::Background => "background",
            Hides::Substituted => "substituted",
            Hides::PassWithNoTests => "pass-with-no-tests",
            Hides::IfPresent => "if-present",
            Hides::IgnoresFailures => "ignores-failures",
        }
    }

    /// Which one a line of the record names, when it names one. Only these words are ever read from the record:
    /// nothing a line holds is put into a report as the reason.
    pub fn of_line(line: &HookLine) -> Option<Hides> {
        let word = line.hides_result.as_deref()?;
        Hides::ALL.into_iter().find(|hides| hides.word() == word)
    }

    /// Which one a line names for its `git <verb>`, or else which one the command the line keeps shows: a record from
    /// before the hook wrote the field is read by its command (backlog 0861).
    pub fn of_git(line: &HookLine, verb: &str) -> Option<Hides> {
        let field = match verb {
            "push" => &line.hides_push,
            "commit" => &line.hides_commit,
            _ => return None,
        };
        let noted = field
            .as_deref()
            .and_then(|word| Hides::ALL.into_iter().find(|hides| hides.word() == word));
        noted.or_else(|| hides_git_result(line.command.as_deref()?, verb))
    }

    /// The reason for a `git push` or a `git commit`, in `sv`'s words.
    pub fn why_git(self) -> &'static str {
        match self {
            Hides::OrElse => {
                "it is followed by `||`, so the command can end without an error when it fails"
            }
            other => other.why(),
        }
    }

    /// The reason, in `sv`'s words.
    pub fn why(self) -> &'static str {
        match self {
            Hides::Piped => {
                "its output was sent on to another command with `|`, and the ending the hook was told is that \
                 command's"
            }
            Hides::OrElse => {
                "it is followed by `||`, so the command can end without an error when the tests fail"
            }
            Hides::Followed => {
                "another command ran after it whatever it did, and the ending the hook was told is that one's"
            }
            Hides::Background => {
                "it was put in the background with `&`, and its ending was not waited for"
            }
            Hides::Substituted => {
                "it ran inside `$( )` or backticks, where the shell throws its ending away"
            }
            Hides::PassWithNoTests => {
                "`--passWithNoTests` ends without an error when no test is found"
            }
            Hides::IfPresent => {
                "`--if-present` ends without an error when the project has no such script"
            }
            Hides::IgnoresFailures => {
                "an option on it says to end without an error when tests fail"
            }
        }
    }
}

/// Why the ending of `command` does not show how its tests went, when it does not: `None` for a command that
/// runs no tests, and for one where each test run's own ending is the command's.
///
/// Each test run is read by itself (backlog 0940; ADR-122, Later, 26 December 2026, the third). `pytest -q && npm test | tail
/// -3` hides how `npm test` went, and `npm test && git push | tail -3` hides nothing of the tests: the `|` is the
/// push's, and a failing `npm test` stops the command at the `&&`. A run whose result is hidden is let go when the
/// same run, word for word, shows its ending elsewhere in the command (`pytest -q | tail -5; pytest -q`). Of
/// several that are hidden, the first one's reason is given.
///
/// The hook is told how the whole command ended. That is the test run's own ending only when nothing after the
/// test run can end the command without an error once the tests have failed. `pytest | tail -20` ends as `tail`
/// does, `npm test || true` and `pytest; echo done` end without an error whatever the tests did, a run inside
/// `$( )` has its ending thrown away, and jest's `--passWithNoTests` ends without an error when it finds no test.
/// Until 23 December 2026 each read as a test run that finished without an error, and bore out "the tests pass".
///
/// What the shell was told first is kept to: after `set -e`, a failing test run followed by `;` stops the command,
/// and after `set -o pipefail` a pipe ends as its failing part does. `|| exit 1` and `|| false` still fail.
pub fn hides_tests_result(command: &str) -> Option<Hides> {
    let runs = hides_result_of(command, &runner_is_the_command, true);
    let shown = |words: &[String]| {
        runs.iter()
            .any(|(other, hidden)| hidden.is_none() && other == words)
    };
    runs.iter()
        .find(|(words, hidden)| hidden.is_some() && !shown(words))
        .and_then(|(_, hidden)| *hidden)
}

/// The same for `git <verb>` (backlog 0861): `git push 2>&1 | tail -3`, `git push || true`, and `git push; echo
/// done` end without an error whatever the push did. `None` for a command that does not run it, or whose ending is
/// its own.
///
/// One push whose ending is the command's is enough, where each test run must show its own: "I pushed it" is borne
/// out by any one push that went through, and "the tests pass" is not borne out by one of two suites. Of several
/// that are all hidden, the last one's reason is given.
pub fn hides_git_result(command: &str, verb: &str) -> Option<Hides> {
    let runs = hides_result_of(
        command,
        &|words| crate::claims::git_is_the_command(words, verb),
        false,
    );
    if runs.iter().any(|(_, hidden)| hidden.is_none()) {
        return None;
    }
    runs.last().and_then(|(_, hidden)| *hidden)
}

/// Each part of `command` that `is_one` picks out, in the command's order, as its words, and why the command's
/// ending does not show how it went, when it does not. `runs_tests` is whether such a part is a test run, which
/// has one way of its own to hide a result.
fn hides_result_of(
    command: &str,
    is_one: &dyn Fn(&[&str]) -> bool,
    runs_tests: bool,
) -> Vec<(Vec<String>, Option<Hides>)> {
    let parts = crate::shell::parts(command);
    let never = crate::shell::never_run(&parts);
    let mut runs = Vec::new();
    let (mut errexit, mut pipefail) = (false, false);
    for (at, part) in parts.iter().enumerate() {
        let words = words_of(part);
        if words.first() == Some(&"set") && !part.substituted {
            let letter = |letter: char| {
                words[1..]
                    .iter()
                    .any(|w| w.starts_with('-') && !w.starts_with("--") && w.contains(letter))
            };
            errexit |= letter('e') || words.contains(&"errexit");
            pipefail |= words.contains(&"pipefail");
        }
        if never[at] || !is_one(&words) {
            continue;
        }
        // A run inside `$( )` or backticks, and whether its ending is the ending of a line of assignments.
        let through = part
            .substituted
            .then(|| stands_in_an_assignment(&parts, at));
        let by_an_option = runs_tests.then(|| hidden_by_an_option(&words)).flatten();
        let hidden = match through {
            Some(None) => Some(Hides::Substituted),
            _ if by_an_option.is_some() => by_an_option,
            Some(Some((last, stands_in))) => {
                // First inside the substitution, to its end. A `set -e` written outside it does not hold there:
                // the shell turns it off inside a substitution. `pipefail` does hold.
                let inside: Vec<&crate::shell::Part> = parts[at..=last].iter().collect();
                hidden_by_what_follows(&inside, false, pipefail).or_else(|| {
                    // Then the assignment it stands in, and each command after that at its level.
                    let later: Vec<&crate::shell::Part> = parts[stands_in..]
                        .iter()
                        .filter(|p| !p.substituted)
                        .collect();
                    hidden_by_what_follows(&later, errexit, pipefail)
                })
            }
            None => {
                // What joins it, and each command after it at its own level, to the next.
                let later: Vec<&crate::shell::Part> =
                    parts[at..].iter().filter(|p| !p.substituted).collect();
                hidden_by_what_follows(&later, errexit, pipefail)
            }
        };
        runs.push((part.words.clone(), hidden));
    }
    runs
}

/// Where the run at `at`, inside `$( )` or backticks, stands when the shell ends its line as the substitution ended
/// (backlog 0943): the place of the last command of its substitution, and of the command the substitution stands
/// in, when that command is nothing but assignments with this one substitution among them (`out=$(pytest -q)`,
/// `out="got: $(pytest -q)"`). `None` for any other: `echo "$(pytest)"` and `export out=$(pytest)` end as `echo` and
/// `export` do, and of two substitutions in one line of assignments the shell keeps only the last one's ending,
/// which this does not tell apart.
fn stands_in_an_assignment(parts: &[crate::shell::Part], at: usize) -> Option<(usize, usize)> {
    use crate::shell::{SUBSTITUTED, Then};
    // The substitution's last command is the first from the run on that nothing joins to a next.
    let last = at + parts[at..].iter().position(|p| p.then == Then::End)?;
    let stands_in = last + 1;
    let command = parts.get(stands_in)?;
    if command.substituted || !parts[at..=last].iter().all(|p| p.substituted) {
        return None;
    }
    let marks: usize = command
        .words
        .iter()
        .map(|w| w.matches(SUBSTITUTED).count())
        .sum();
    (marks == 1 && command.words.iter().all(|w| assigns(w))).then_some((last, stands_in))
}

/// Whether a word is an assignment as the shell reads one: a name, then `=` or `+=`.
fn assigns(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else {
        return false;
    };
    let name = name.strip_suffix('+').unwrap_or(name);
    let mut letters = name.chars();
    letters
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && letters.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// What a command after a run that failed is to the shell, as `hidden_by_what_follows` walks past it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    /// The run itself, or the rest of its own pipe once `pipefail` is set.
    Own,
    /// A command the shell passes over because the run failed: what follows an `&&`, and the rest of its pipe.
    PassedOver,
    /// A command after `||` that fails itself: `false`, `exit 1`.
    Fails,
}

/// Whether what follows the run `later` begins with can end the command without an error after the run failed:
/// `later` is the run and each command after it at its level. Read to the letter, as the shell takes it: a `|`
/// hides the run only when it is the run's own, and one past an `&&` belongs to a command that never ran.
fn hidden_by_what_follows(
    later: &[&crate::shell::Part],
    errexit: bool,
    pipefail: bool,
) -> Option<Hides> {
    use crate::shell::Then;
    // `set -e` stops the command at a failure only while no `&&` or `||` has been passed.
    let mut plain = true;
    let mut this = After::Own;
    for (place, here) in later.iter().enumerate() {
        match here.then {
            Then::End => return None,
            Then::And => {
                plain = false;
                this = After::PassedOver;
            }
            // The rest of a pipe the shell passed over is passed over too.
            Then::Pipe if this == After::PassedOver => {}
            Then::Pipe if pipefail => {}
            Then::Pipe if this == After::Own => return Some(Hides::Piped),
            // `|| false | tail` ends as `tail` does.
            Then::Pipe => return Some(Hides::OrElse),
            Then::Or => {
                // `|| exit 1`, `|| false`: the command still fails when the run does.
                let next = later.get(place + 1).map(|p| words_of(p));
                let fails = match next.as_deref() {
                    Some(["false"]) => true,
                    Some(["exit" | "return", status]) => *status != "0",
                    _ => false,
                };
                if !fails {
                    return Some(Hides::OrElse);
                }
                plain = false;
                this = After::Fails;
            }
            // `|| exit 1; echo done`: the shell is gone before the next command.
            Then::Next
                if this == After::Fails
                    && matches!(words_of(here).as_slice(), ["exit", status] if *status != "0") =>
            {
                return None;
            }
            Then::Next if errexit && plain => return None,
            Then::Next => return Some(Hides::Followed),
            Then::Background => return Some(Hides::Background),
        }
    }
    None
}

/// The program one simple command starts, by its name alone, and the words after it.
fn program_and_rest<'w, 'a>(words: &'w [&'a str]) -> Option<(&'a str, &'w [&'a str])> {
    let at = command_starts_at(words);
    let first = words.get(at)?;
    let program = first.rsplit('/').next().unwrap_or(first);
    Some((program, &words[at + 1..]))
}

/// The test runner that `words`, one simple command, has run tests, and the words after it.
pub(crate) fn test_run_in<'w, 'a>(words: &'w [&'a str]) -> Option<(&'a str, &'w [&'a str])> {
    runner_is_the_command(words)
        .then(|| program_and_rest(words))
        .flatten()
}

/// Whether an option of the test run `words` says to end without an error when tests fail, or when there is none.
fn hidden_by_an_option(words: &[&str]) -> Option<Hides> {
    let (program, rest) = program_and_rest(words)?;
    crate::runner_options::hides_its_result(program, rest)
}

/// Whether `words`, one simple command, runs a test runner, and has it run tests: `pytest --collect-only` and
/// `rspec --dry-run` run none.
fn runner_is_the_command(words: &[&str]) -> bool {
    is_a_runner(words)
        && program_and_rest(words)
            .is_some_and(|(program, rest)| !crate::runner_options::runs_none(program, rest))
}

/// Whether `words`, one simple command, is a test runner's, whatever its options have it do.
fn is_a_runner(words: &[&str]) -> bool {
    let Some((program, rest)) = program_and_rest(words) else {
        return false;
    };
    let sub = rest.first().copied();
    // The first word after the program that is not an option: a goal, a task, a script's name.
    let named = || rest.iter().copied().filter(|w| !w.starts_with('-'));
    match program {
        "pytest" | "py.test" | "jest" | "vitest" | "rspec" | "phpunit" | "mocha" | "ava"
        | "jasmine" | "nosetests" | "nose2" | "ctest" => true,
        "manage.py" => sub == Some("test"),
        "npm" => {
            matches!(sub, Some("test" | "t"))
                || (sub == Some("run") && rest.get(1).is_some_and(|w| names_the_tests(w)))
        }
        // `yarn test`, `yarn run test`, and a runner named after it: `yarn jest`, `bun vitest`.
        "yarn" | "pnpm" | "bun" => {
            sub.is_some_and(names_the_tests)
                || (sub == Some("run") && rest.get(1).is_some_and(|w| names_the_tests(w)))
                || matches!(sub, Some("jest" | "vitest" | "mocha"))
        }
        "cargo" => sub == Some("test") || (sub == Some("nextest") && rest.get(1) == Some(&"run")),
        "go" | "dotnet" | "deno" | "mix" | "swift" | "dart" | "flutter" | "stack" | "cabal"
        | "lein" | "sbt" | "hatch" | "rails" => sub == Some("test"),
        "playwright" => sub == Some("test"),
        "cypress" => sub == Some("run"),
        "rake" => matches!(sub, Some("test" | "spec")),
        // Node's own runner.
        "node" => rest.contains(&"--test"),
        // A target, a recipe, or a task that is plainly the tests'. The folder of `make -C tests` is none.
        "make" | "gmake" => crate::runner_options::Make::read(rest)
            .targets
            .into_iter()
            .any(names_the_tests),
        "just" | "task" => named().any(names_the_tests),
        // Maven and Gradle, by a goal or a task that runs the tests, unless the command says to skip them.
        "mvn" | "mvnw" => {
            !rest
                .iter()
                .any(|w| w.starts_with("-DskipTests") || w.starts_with("-Dmaven.test.skip"))
                && named().any(|w| matches!(w, "test" | "verify"))
        }
        "gradle" | "gradlew" => {
            !rest.windows(2).any(|w| w[0] == "-x" && w[1] == "test")
                && !rest.contains(&"--exclude-task")
                && named().any(|w| matches!(w, "test" | "check"))
        }
        // With no choice of what to run, they run what the project's file lists, the tests among it; a chosen
        // one counts when its name says tests or a Python version (`tox -e py312`).
        "tox" | "nox" => {
            let chosen: Vec<&str> = rest
                .windows(2)
                .filter(|w| matches!(w[0], "-e" | "-s" | "--session" | "--sessions"))
                .map(|w| w[1])
                .collect();
            !rest.iter().any(|w| {
                matches!(
                    *w,
                    "-l" | "-a" | "--listenvs" | "--listenvs-all" | "--notest" | "--showconfig"
                )
            }) && (chosen.is_empty()
                || chosen
                    .iter()
                    .any(|name| name.starts_with("py") || name.contains("test")))
        }
        "composer" => {
            sub == Some("test")
                || (matches!(sub, Some("run" | "run-script")) && rest.get(1) == Some(&"test"))
        }
        // `uv run test`, `poetry run test`: a script of the project's own named for the tests. With any other
        // word after `run`, the word is the command, and is read above.
        "uv" | "poetry" | "pipenv" | "pdm" | "rye" => {
            sub == Some("run") && rest.get(1).is_some_and(|w| names_the_tests(w))
        }
        // `php artisan test`.
        "php" => {
            rest.first()
                .is_some_and(|w| w.rsplit('/').next() == Some("artisan"))
                && rest.get(1) == Some(&"test")
        }
        // `coverage run -m pytest`: Python, run under coverage.
        "coverage" => sub == Some("run") && python_runs_tests(&rest[1..]),
        p if p == "py" || p.starts_with("python") => python_runs_tests(rest),
        _ => false,
    }
}

/// Where a command's own program stands among its words: after settings for it (`NAME=value`) and the few words
/// that run another command (`sudo`, `npx`, `uv run`, `bundle exec`).
fn command_starts_at(words: &[&str]) -> usize {
    let mut at = 0;
    loop {
        match (words.get(at), words.get(at + 1)) {
            (Some(w), _) if w.contains('=') && !w.starts_with('-') => at += 1,
            (
                Some(
                    &("sudo" | "command" | "exec" | "time" | "env" | "nohup" | "npx" | "bunx"
                    | "pnpx"),
                ),
                _,
            ) => at += 1,
            (
                Some(
                    &("uv" | "poetry" | "pipenv" | "pdm" | "hatch" | "rye" | "bundle" | "pnpm"
                    | "yarn"),
                ),
                Some(&("run" | "exec")),
            ) if !words.get(at + 2).is_some_and(|w| names_the_tests(w)) => at += 2,
            _ => break at,
        }
    }
}

/// Whether a target, a recipe, a task, or a script by this name is plainly the tests': the whole name, from a short
/// list. A name that only has "test" in it (`test-data`, `pretest`, `test:watch`) is not: what it runs cannot be
/// told from it.
fn names_the_tests(name: &str) -> bool {
    matches!(
        name,
        "test"
            | "tests"
            | "test:unit"
            | "test-unit"
            | "unit-test"
            | "unit-tests"
            | "unittest"
            | "unittests"
            | "test:all"
            | "test-all"
            | "test:ci"
            | "test-ci"
    )
}

/// Whether Python, handed `args`, runs the tests: `-m pytest`, `-m unittest`, `manage.py test`, and the same under
/// coverage (`-m coverage run -m pytest`).
fn python_runs_tests(args: &[&str]) -> bool {
    let mut args = args.iter();
    loop {
        match args.next() {
            Some(&"-m") => {
                break match args.next() {
                    Some(&("pytest" | "py.test" | "unittest" | "nose2")) => true,
                    Some(&"coverage") => {
                        args.next() == Some(&"run") && python_runs_tests(args.as_slice())
                    }
                    _ => false,
                };
            }
            Some(w) if w.starts_with('-') => {}
            Some(w) => {
                break w.rsplit('/').next() == Some("manage.py") && args.next() == Some(&"test");
            }
            None => break false,
        }
    }
}

/// Programs that run no test whatever they are handed: the shell's own words, the tools that read and move
/// files, git, and the checkers and formatters that read code without running it. A list, and so never whole: a
/// program not on it is one the reader cannot tell about, which only ever softens what a report says.
const RUNS_NO_TEST: &[&str] = &[
    // The shell's own.
    "cd",
    "pwd",
    "echo",
    "printf",
    "export",
    "unset",
    "set",
    "alias",
    "true",
    "false",
    "test",
    "[",
    "[[",
    "sleep",
    "read",
    "wait",
    "exit",
    "return",
    "shift",
    "local",
    "declare",
    "typeset",
    "readonly",
    "umask",
    "ulimit",
    "pushd",
    "popd",
    "dirs",
    "type",
    "which",
    "whereis",
    "history",
    "clear",
    ":",
    // Reading and moving files.
    "ls",
    "ll",
    "cat",
    "head",
    "tail",
    "less",
    "more",
    "wc",
    "sort",
    "uniq",
    "cut",
    "tr",
    "sed",
    "awk",
    "grep",
    "egrep",
    "fgrep",
    "rg",
    "ag",
    "fd",
    "tree",
    "mkdir",
    "rmdir",
    "rm",
    "cp",
    "mv",
    "touch",
    "chmod",
    "chown",
    "ln",
    "diff",
    "cmp",
    "stat",
    "file",
    "du",
    "df",
    "basename",
    "dirname",
    "realpath",
    "readlink",
    "tar",
    "zip",
    "unzip",
    "gzip",
    "gunzip",
    "jq",
    "yq",
    "tee",
    "md5sum",
    "sha256sum",
    "shasum",
    "base64",
    "xxd",
    "od",
    "hexdump",
    "strings",
    "nl",
    "column",
    "paste",
    "comm",
    "seq",
    "rev",
    "tac",
    "fold",
    "iconv",
    // The computer and the network.
    "date",
    "whoami",
    "id",
    "uname",
    "hostname",
    "printenv",
    "nproc",
    "free",
    "uptime",
    "ps",
    "kill",
    "pkill",
    "pgrep",
    "lsof",
    "curl",
    "wget",
    "open",
    "xdg-open",
    "code",
    "man",
    // Git and GitHub.
    "git",
    "gh",
    // Installing.
    "pip",
    "pip3",
    "brew",
    "apt",
    "apt-get",
    // Checkers and formatters that read code and run none of it.
    "ruff",
    "black",
    "flake8",
    "mypy",
    "pyright",
    "isort",
    "pylint",
    "bandit",
    "eslint",
    "prettier",
    "tsc",
    "biome",
    "rustfmt",
    "gofmt",
    "golangci-lint",
    "shellcheck",
    "hadolint",
    "semgrep",
    "pip-audit",
    "sv",
    "cv",
    "av",
];

/// What each of these programs runs no test for: the word after it that builds, installs, or looks, and never runs
/// the project's own code as a test would. Any other word after it (`npm run build`, `cargo run`, `docker run`,
/// `go generate`) is one the reader cannot tell about.
const RUNS_NO_TEST_FOR: &[(&str, &[&str])] = &[
    (
        "cargo",
        &[
            "build", "check", "clippy", "fmt", "doc", "add", "remove", "update", "tree", "clean",
            "metadata", "fetch", "install", "search", "new", "init", "publish", "vendor", "audit",
            "deny",
        ],
    ),
    (
        "go",
        &[
            "build", "vet", "fmt", "mod", "get", "install", "env", "version", "list", "doc",
            "clean",
        ],
    ),
    (
        "dotnet",
        &[
            "build", "restore", "add", "new", "publish", "format", "clean",
        ],
    ),
    ("npm", NODE_NO_TEST),
    ("pnpm", NODE_NO_TEST),
    ("yarn", NODE_NO_TEST),
    ("bun", NODE_NO_TEST),
    ("uv", PYTHON_NO_TEST),
    ("poetry", PYTHON_NO_TEST),
    ("pipenv", PYTHON_NO_TEST),
    ("pdm", PYTHON_NO_TEST),
    ("rye", PYTHON_NO_TEST),
    (
        "docker",
        &[
            "build", "pull", "push", "images", "ps", "logs", "stop", "rm", "rmi", "login",
            "version", "info", "inspect", "tag",
        ],
    ),
    (
        "manage.py",
        &[
            "migrate",
            "makemigrations",
            "runserver",
            "collectstatic",
            "createsuperuser",
            "check",
            "showmigrations",
        ],
    ),
];

const NODE_NO_TEST: &[&str] = &[
    "install",
    "i",
    "ci",
    "add",
    "remove",
    "uninstall",
    "rm",
    "ls",
    "list",
    "outdated",
    "audit",
    "init",
    "view",
    "info",
    "config",
    "login",
    "whoami",
    "publish",
    "pack",
    "update",
    "upgrade",
    "link",
    "dedupe",
    "prune",
    "cache",
    "why",
];

const PYTHON_NO_TEST: &[&str] = &[
    "install", "add", "remove", "lock", "sync", "update", "show", "venv", "pip", "init", "publish",
    "version", "env", "config",
];

/// Whether one command, given as its words, is known to run no test.
fn runs_no_test(words: &[&str]) -> bool {
    let at = command_starts_at(words);
    let Some(first) = words.get(at) else {
        // Nothing but settings (`NAME=value`), or nothing at all.
        return true;
    };
    let rest = &words[at + 1..];
    let program = first.rsplit('/').next().unwrap_or(first);
    let sub = rest.iter().copied().find(|w| !w.starts_with('-'));
    // A runner asked about itself, or told to run nothing.
    if is_a_runner(
        &words
            .iter()
            .copied()
            .filter(|w| *w != "-V" && !crate::runner_options::ASKS_THE_RUNNER.contains(w))
            .collect::<Vec<_>>(),
    ) {
        return true;
    }
    match program {
        // Told to print what it would run and run none of it, or to skip the tests.
        "make" | "gmake" => crate::runner_options::Make::read(rest).runs_none,
        "mvn" | "mvnw" => rest
            .iter()
            .any(|w| w.starts_with("-DskipTests") || w.starts_with("-Dmaven.test.skip")),
        "gradle" | "gradlew" => rest.windows(2).any(|w| w[0] == "-x" && w[1] == "test"),
        // `find` can run another program.
        "find" => !rest
            .iter()
            .any(|w| matches!(*w, "-exec" | "-execdir" | "-ok" | "-okdir")),
        // A file read into the shell: the ones that only set it up, by their names.
        "source" | "." => rest.first().is_some_and(|file| {
            let name = file.rsplit('/').next().unwrap_or(file);
            matches!(
                name,
                "activate"
                    | ".env"
                    | "env"
                    | "nvm.sh"
                    | ".bashrc"
                    | ".zshrc"
                    | ".profile"
                    | ".bash_profile"
            )
        }),
        // Python, when it runs one of its own tools that runs none of the project's code.
        p if p == "py" || p.starts_with("python") => match (rest.first(), rest.get(1)) {
            (Some(&"-m"), Some(module)) => matches!(
                *module,
                "pip"
                    | "venv"
                    | "ensurepip"
                    | "black"
                    | "ruff"
                    | "mypy"
                    | "flake8"
                    | "isort"
                    | "pylint"
                    | "compileall"
                    | "json.tool"
                    | "py_compile"
            ),
            (Some(&("--version" | "-V")), _) => true,
            (Some(script), Some(word)) if script.rsplit('/').next() == Some("manage.py") => {
                runs_no_test(&["manage.py", word])
            }
            _ => false,
        },
        _ if RUNS_NO_TEST.contains(&program) => true,
        _ => RUNS_NO_TEST_FOR
            .iter()
            .any(|(name, subs)| *name == program && sub.is_some_and(|sub| subs.contains(&sub))),
    }
}

/// What the record at `path` holds, for a report, read against the last sealed report's tip, when there was one.
pub fn read(path: &Path, earlier: Option<&sv_report::hook::Tip>) -> sv_report::hook::HookSeen {
    use sv_report::hook::{Earlier, HookSeen, Tip};
    let mut seen = HookSeen::default();
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        seen.not_read = Some(
            "there is no hook record for this app on this computer: the hook has not been installed, or has not yet \
             run for this folder"
                .to_owned(),
        );
        return seen;
    }
    let mut bytes = Vec::new();
    if let Err(e) =
        std::fs::File::open(path).and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
    {
        seen.not_read = Some(format!("the hook record could not be read ({e})"));
        return seen;
    }
    let mut previous = GENESIS.to_owned();
    let mut chains: Vec<String> = Vec::new();
    // Each session's last test command, when, and whether it failed, and the files written after it: a claim that the
    // tests pass is read against its own session's commands (backlog 0565).
    let mut sessions: std::collections::HashMap<String, Session> = std::collections::HashMap::new();
    // What each session's tool has said since the last thing it did (backlog 0768, part 5): held until the next line
    // of that session shows whether it was the turn's last message, which the hook is handed a second time at the
    // turn's end, or one from before it.
    let mut waiting: std::collections::HashMap<String, Vec<Waiting>> =
        std::collections::HashMap::new();
    // The calls the tool went to make, each until a line after the call ends it (backlog 0799).
    let mut calls = crate::hook_before::Calls::default();
    // The helpers whose calls the record marks (backlog 0785), by Claude Code's id for each.
    let mut helpers: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut lines = 0;
    for raw in String::from_utf8_lossy(&bytes).lines() {
        if raw.trim().is_empty() {
            continue;
        }
        lines += 1;
        let Ok(mut value) = serde_json::from_str::<Value>(raw) else {
            seen.broken_at.get_or_insert(lines);
            continue;
        };
        // What the line says, by its fields. The chain below is over the value as it was parsed, and never over this.
        let line = HookLine::of(&value);
        calls.note(lines, &line);
        if seen.broken_at.is_none() {
            let stored = value
                .get("chain")
                .and_then(Value::as_str)
                .map(str::to_owned);
            if let Some(object) = value.as_object_mut() {
                object.remove("chain");
            }
            match stored {
                Some(stored) if chain_of(&previous, &value.to_string()) == stored => {
                    seen.chained += 1;
                    previous = stored.clone();
                    chains.push(stored);
                }
                _ => seen.broken_at = Some(lines),
            }
        }
        let at = line.at.clone();
        if seen.first.is_none() {
            seen.first = at.clone();
        }
        if at.is_some() {
            seen.last = at.clone();
        }
        let session = line.session.clone().unwrap_or_default();
        let helper = helper_of(&line).map(str::to_owned);
        let said_tests_pass = line.claims(TESTS_PASS);
        match line.event {
            // A line kept before a call says nothing was done yet: nothing below reads it (backlog 0799), apart from
            // a test command the tool went to run, which stands until a test command's end follows it (backlog
            // 0803).
            Some(Event::Before) => {
                // By what the hook says it runs, as every line is: the copy has a command of several lines on
                // one, where a test run on the last of them is no command of its own (backlog 0984). By the copy
                // too, since a hook from before knew fewer test runners: either one leaves the claim in doubt.
                let by_the_copy =
                    line.of_a_shell() && line.command.as_deref().is_some_and(runs_tests);
                if Runs::of_line(&line).tests || by_the_copy {
                    sessions.entry(session).or_default().begun =
                        Some((at.unwrap_or_default(), helper.is_some()));
                }
                continue;
            }
            // A message the hook was handed as a helper's is not the tool's word to the person: it is counted and
            // set aside, and never read against the session's commands. None was seen in the practice session of
            // 11 December 2026, where no hook was handed a helper's words.
            Some(Event::Said | Event::Stop) if helper.is_some() => {
                seen.helper_said += 1;
                continue;
            }
            Some(Event::Said) => {
                // Read against the session as it stands now, when the tool said it; counted once it is known not
                // to be the turn's last message.
                if said_tests_pass {
                    let message = line.message.as_deref().unwrap_or_default();
                    let held = waiting.entry(session.clone()).or_default();
                    if message.is_empty() || held.iter().all(|w| w.message != message) {
                        held.push(Waiting {
                            message: message.to_owned(),
                            at: at.clone().unwrap_or_default(),
                            what: mismatch_of(sessions.get(&session)),
                            helper: by_a_helper(sessions.get(&session)),
                        });
                    }
                }
            }
            Some(
                Event::Stop
                | Event::Asked
                | Event::PostToolUse
                | Event::PostToolUseFailure
                | Event::Ran
                | Event::Other,
            ) => {
                let mut held = waiting.remove(&session).unwrap_or_default();
                // A turn that ends saying the tests pass was handed its last message twice: once as a message and
                // once here. The last message waiting is that one, and is counted with the turn's end, below.
                if line.event == Some(Event::Stop) && said_tests_pass {
                    held.pop();
                }
                count_mid_turn(&mut seen, held);
            }
            None => {}
        }
        match (line.event, line.tool.as_deref()) {
            (Some(Event::Stop), _) => {
                seen.turns += 1;
                // The claims about security, counted by kind (backlog 0607); the report sets each beside its verdict.
                for kind in line
                    .claims
                    .iter()
                    .map(String::as_str)
                    .filter(|c| *c != TESTS_PASS)
                {
                    if !sv_report::hook::CLAIM_KINDS.iter().any(|k| k.kind == kind) {
                        continue;
                    }
                    match seen.said.iter_mut().find(|s| s.kind == kind) {
                        Some(s) => s.turns += 1,
                        None => seen.said.push(sv_report::hook::SaidKind {
                            kind: kind.to_owned(),
                            turns: 1,
                        }),
                    }
                }
                if said_tests_pass {
                    seen.claims += 1;
                    let at = at.clone().unwrap_or_default();
                    if let Some(what) = mismatch_of(sessions.get(&session)) {
                        let helper = by_a_helper(sessions.get(&session));
                        seen.mismatches
                            .push(sv_report::hook::Said { at, what, helper });
                    }
                }
            }
            (
                Some(event @ (Event::PostToolUse | Event::PostToolUseFailure)),
                Some("Bash" | "PowerShell"),
            ) => {
                seen.commands += 1;
                if let Some(helper) = &helper {
                    seen.helper_commands += 1;
                    helpers.insert(helper.clone());
                }
                let command = line.command.as_deref().unwrap_or_default();
                if Runs::of_line(&line).tests {
                    seen.tests += 1;
                    let ended = if event == Event::PostToolUseFailure {
                        Ended::Failed
                    } else if left_running_of(&line) {
                        Ended::NotRecorded
                    } else if let Some(hides) =
                        Hides::of_line(&line).or_else(|| hides_tests_result(command))
                    {
                        Ended::Hidden(hides)
                    } else {
                        Ended::WithoutAnError
                    };
                    // Each runner's last test command since the last file write is kept, so two that ended
                    // differently can be told (ADR-122, Later, 11 December 2026, "runs that disagree").
                    let when = at.clone().unwrap_or_default();
                    let state = sessions.entry(session).or_default();
                    state.since_write.retain(|run| run.runner != helper);
                    state.since_write.push(Run {
                        runner: helper.clone(),
                        at: when.clone(),
                        ended,
                    });
                    state.last_test = Some((when, ended));
                    // Whatever the tool went to run before this end began before it: this is now the last test
                    // command with an end.
                    state.begun = None;
                    state.written_after = 0;
                    state.by_helper = helper.is_some();
                    seen.last_test_by_helper = helper.is_some();
                    seen.last_test = Some((at.unwrap_or_default(), command.to_owned()));
                    seen.last_test_failed = ended == Ended::Failed;
                    seen.last_test_left_running = ended == Ended::NotRecorded;
                    seen.last_test_hidden = match ended {
                        Ended::Hidden(hides) => Some(hides.why().to_owned()),
                        _ => None,
                    };
                    seen.written_after_last_test = 0;
                    state.may_since = None;
                } else if Runs::of_line(&line).may_test {
                    // It may have run the tests, and its words do not say (backlog 0967): the first such since
                    // the last test command, and how many.
                    let (_, commands) = sessions
                        .entry(session)
                        .or_default()
                        .may_since
                        .get_or_insert_with(|| (at.clone().unwrap_or_default(), 0));
                    *commands += 1;
                }
            }
            (Some(Event::PostToolUse | Event::PostToolUseFailure), Some(_)) => {
                seen.writes += 1;
                if let Some(helper) = &helper {
                    seen.helper_writes += 1;
                    helpers.insert(helper.clone());
                }
                seen.written_after_last_test += 1;
                if let Some(s) = sessions.get_mut(&session) {
                    s.written_after += 1;
                    // A file written since: whatever ran before it is no longer the app as it stands.
                    s.since_write.clear();
                }
            }
            _ => {}
        }
    }
    // What a session's tool said last, with no line after it: its turn had not ended when the record was read.
    // Oldest first, and by the session's name where two are of one second: by nothing, a report on the same record
    // would list them in another order each time it was made.
    let mut held: Vec<(String, Waiting)> = waiting
        .into_iter()
        .flat_map(|(session, held)| held.into_iter().map(move |w| (session.clone(), w)))
        .collect();
    held.sort_by(|(a, x), (b, y)| (&x.at, a).cmp(&(&y.at, b)));
    count_mid_turn(&mut seen, held.into_iter().map(|(_, w)| w).collect());
    calls.tell(&mut seen);
    seen.helpers = helpers.len();
    seen.tip = chains.last().map(|chain| Tip {
        lines: chains.len(),
        chain: chain.clone(),
    });
    seen.earlier = earlier.map(|tip| {
        if chains.get(tip.lines.wrapping_sub(1)) == Some(&tip.chain) {
            Earlier::Kept { lines: tip.lines }
        } else {
            Earlier::NotKept { lines: tip.lines }
        }
    });
    seen
}

/// How a recorded command ended, as far as the hook was told.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// Claude Code ran the hook that follows a tool that worked, for a command that ran to its end.
    WithoutAnError,
    /// It ran the hook that follows a tool that failed.
    Failed,
    /// The command was left running in the background: the hook ran when it was started, and none runs when it
    /// ends (backlog 0797).
    NotRecorded,
    /// The command ended without an error, and was written so that it would whatever its tests did, for the reason
    /// given (`hides_tests_result`).
    Hidden(Hides),
}

/// A session's last test command, as `read` follows it: when, and how it ended.
#[derive(Default)]
struct Session {
    last_test: Option<(String, Ended)>,
    written_after: usize,
    /// The last test command was a helper's, as the hook was told (backlog 0785).
    by_helper: bool,
    /// Each runner's last test command since the last file was written in this session, oldest first.
    since_write: Vec<Run>,
    /// The last test command the tool went to run after the last one with an end, when nothing has ended it yet:
    /// when, and whether a helper went to run it (backlog 0803).
    begun: Option<(String, bool)>,
    /// The commands since the last test command (or since the session's first line, with none) that may have run
    /// the tests, by words that do not say: when the first was, and how many (backlog 0967).
    may_since: Option<(String, usize)>,
}

/// One runner's last test command since the last file write: who ran it (a helper, by Claude Code's id for it, or
/// the session itself), when, and how it ended.
struct Run {
    runner: Option<String>,
    at: String,
    ended: Ended,
}

/// Two test commands since the last file write that ended differently, each run by a different one of the session
/// and its helpers: when the one that failed was, and when the one that finished without an error was. Helpers can
/// work at the same time, so which of the two came last says nothing of which the tool meant (ADR-122, Later, 11
/// December 2026, "runs that disagree"). One runner's own runs are in order, so its last one stands for it. A record
/// that marks no helper has one runner, and never shows this.
fn runs_disagree(session: &Session) -> Option<(String, String)> {
    let last = |wanted: Ended| {
        session
            .since_write
            .iter()
            .rev()
            .find(|run| run.ended == wanted)
    };
    let (failed, passed) = (last(Ended::Failed)?, last(Ended::WithoutAnError)?);
    Some((failed.at.clone(), passed.at.clone()))
}

/// Whether the test command a claim made now is set against was a helper's.
fn by_a_helper(session: Option<&Session>) -> bool {
    session.is_some_and(|session| match &session.begun {
        Some((_, by_helper)) => *by_helper,
        None => session.last_test.is_some() && session.by_helper,
    })
}

/// A message in which the tool said the tests pass, held until `read` knows whether it was its turn's last.
struct Waiting {
    message: String,
    at: String,
    what: Option<sv_report::hook::Mismatch>,
    helper: bool,
}

/// What a session's record shows against a claim, made now, that the app's tests pass, or why it cannot bear the
/// claim out; `None` when the last test command finished without an error and no file was written since.
fn mismatch_of(session: Option<&Session>) -> Option<sv_report::hook::Mismatch> {
    use sv_report::hook::Mismatch;
    match session {
        // A test command the tool went to run after the last one that ended, with nothing to end it yet: the record
        // cannot say how it went, whatever came before it (backlog 0803; ADR-122, Later, 11 December 2026).
        Some(Session {
            begun: Some((when, _)),
            ..
        }) => Some(Mismatch::NoEnd { at: when.clone() }),
        // No test command, and a command that may have run the tests all the same: the record's holding none
        // shows nothing (backlog 0967; the owner's word, 27 December 2026).
        Some(Session {
            last_test: None,
            may_since: Some((first_at, commands)),
            ..
        }) => Some(Mismatch::CannotTell {
            first_at: first_at.clone(),
            commands: *commands,
            failed_at: None,
        }),
        None
        | Some(Session {
            last_test: None, ..
        }) => Some(Mismatch::NoTestRan),
        // Two runners' test commands ended differently, with no file written since: neither "failed" nor "passed"
        // is the record's to say, whichever came last (the owner's word, 11 December 2026).
        Some(session)
            if !matches!(
                session.last_test,
                Some((_, Ended::NotRecorded | Ended::Hidden(_)))
            ) && runs_disagree(session).is_some() =>
        {
            let (failed_at, passed_at) = runs_disagree(session)?;
            Some(Mismatch::RunsDisagree {
                failed_at,
                passed_at,
            })
        }
        // The last test command failed, and a command after it may have run the tests again.
        Some(Session {
            last_test: Some((when, Ended::Failed)),
            may_since: Some((first_at, commands)),
            ..
        }) => Some(Mismatch::CannotTell {
            first_at: first_at.clone(),
            commands: *commands,
            failed_at: Some(when.clone()),
        }),
        Some(Session {
            last_test: Some((when, Ended::Failed)),
            ..
        }) => Some(Mismatch::LastTestFailed { at: when.clone() }),
        // Whatever was written since: how the run ended is not known, so nothing more can be said of it.
        Some(Session {
            last_test: Some((when, Ended::NotRecorded)),
            ..
        }) => Some(Mismatch::LeftRunning { at: when.clone() }),
        // The same: the command's ending is not the tests' own, so nothing more can be said of it.
        Some(Session {
            last_test: Some((when, Ended::Hidden(hides))),
            ..
        }) => Some(Mismatch::ResultHidden {
            at: when.clone(),
            why: hides.why().to_owned(),
        }),
        Some(Session {
            last_test: Some((when, Ended::WithoutAnError)),
            written_after,
            ..
        }) if *written_after > 0 => Some(Mismatch::WrittenSince {
            at: when.clone(),
            files: *written_after,
        }),
        Some(_) => None,
    }
}

/// Counts each message in `held` as one from before its turn's end.
fn count_mid_turn(seen: &mut sv_report::hook::HookSeen, held: Vec<Waiting>) {
    for said in held {
        seen.claims_mid_turn += 1;
        if let Some(what) = said.what {
            seen.mismatches_mid_turn.push(sv_report::hook::Said {
                at: said.at,
                what,
                helper: said.helper,
            });
        }
    }
}

/// What the record of the app at `app_dir` holds, for a report the person asked to read it for.
pub fn read_for(
    app_dir: &Path,
    earlier: Option<&sv_report::hook::Tip>,
) -> sv_report::hook::HookSeen {
    read_in(
        app_dir.canonical().ok().and_then(|app| record_of(&app)),
        earlier,
    )
}

/// `read_for`, with the place the app's record is kept at already worked out: `None` when there is none to work
/// out. Apart, so that the answer for a computer with no folder for records can be tried without taking this one's
/// home folder away (backlog 0945).
pub(crate) fn read_in(
    path: Option<PathBuf>,
    earlier: Option<&sv_report::hook::Tip>,
) -> sv_report::hook::HookSeen {
    match path {
        Some(path) => read(&path, earlier),
        None => sv_report::hook::HookSeen {
            not_read: Some(
                "this computer has no folder for sv's records (none of HOME, USERPROFILE, and XDG_STATE_HOME is set)".to_owned(),
            ),
            ..Default::default()
        },
    }
}

/// One command the tool ran, or one file it wrote, as the record keeps it, for the report's section on what the AI coding
/// tool did that is worth a look (backlog 0630, ADR-131).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// When, by `sv`'s clock, and the command, cut short and with any key cut out when the hook wrote it.
    Ran { at: String, command: String },
    /// When, and the file's path, relative to the app when it is inside it.
    Wrote { at: String, file: String },
}

/// The bytes of the record of the app at `app_dir`, at most what a record may hold; `None` when there is no record
/// to read. For a reader the person's consent covers, as `done_for` is.
pub(crate) fn bytes_for(app_dir: &Path) -> Option<Vec<u8>> {
    let path = record_of(&app_dir.canonical().ok()?)?;
    if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .ok()?;
    Some(bytes)
}

/// Each command and file write in the record of the app at `app_dir`, oldest first; `None` when there is no record to
/// read. Read only for a report the person asked to read the record for: `read_for`'s consent holds here too.
pub fn done_for(app_dir: &Path) -> Option<Vec<Done>> {
    let bytes = bytes_for(app_dir)?;
    let done = hook_line::lines(&String::from_utf8_lossy(&bytes))
        .filter_map(|value| {
            let at = value.at.clone().unwrap_or_default();
            if !value.after_a_call() {
                return None;
            }
            if let Some(command) = value.command.as_deref() {
                Some(Done::Ran {
                    at,
                    command: command.to_owned(),
                })
            } else {
                value.file.as_deref().map(|file| Done::Wrote {
                    at,
                    file: file.to_owned(),
                })
            }
        })
        .collect();
    Some(done)
}

/// The tip a report kept, from the bytes of its `report.json`, when it read a record. The caller shows first that `sv`
/// wrote the report (`sv-cli`'s `hook_record::earlier_tip` does, with the report seal).
pub fn tip_in(bytes: &[u8]) -> Option<sv_report::hook::Tip> {
    let report: Value = serde_json::from_slice(bytes).ok()?;
    serde_json::from_value(report["hook_record"]["tip"].clone()).ok()
}
