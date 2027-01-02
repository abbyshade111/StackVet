//! `av`, AgentVet's command (ADR-159; backlog 0705, part 2). Two commands: `av proxy`, the pass-through that writes
//! down each call an agent makes to a tool (`proxy`), and `av report <folder>`, which reads what
//! is already kept about the AI coding tool that worked in a folder and says what the record shows, at which
//! strength, and what it could not see. It decides nothing about the tool, and it never says a tool can be trusted.
//!
//! What it reads: the build-loop record (`sv`'s own list of the tool's calls to it, ADR-076), git's history, and, only
//! when the person asks for it with `--hook-record`, the hook record (the commands the tool ran and the files it
//! wrote, ADR-122), and, only with `--proxy-record`, the pass-through's own record of the calls made to other tools
//! (backlog 0716, part 2). Only with `--transcript` it reads one transcript, for that run, and lists each claim it
//! finds in it with how the claim stands against the hook record (backlog 0768). It also reads the task envelope, `agentvet.toml`, when the folder has one, and says what it holds and what
//! it leaves as a question, and lists what the records show the tool did that falls outside it or touched a file
//! that guards oversight (backlog 0715). It opens no network connection, and writes nothing unless asked: with `--out`,
//! a sealed report folder outside the app's folder (`written`, `seal`; backlog 0783). `av verify` checks that seal.
//!
//! Exit codes follow `sv`'s (ADR-029): 0 when the report was made; 2 when there was nothing to read, so nothing was
//! said about the tool; 3 when `av` itself failed and there is no result.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::dbg_macro,
        clippy::todo,
        clippy::unimplemented
    )
)]
// No `unsafe` in this crate's program code, and none can be added without taking this line out (backlog 0925).
// Its tests set an environment variable, which this edition of Rust marks `unsafe`.
#![cfg_attr(not(test), forbid(unsafe_code))]

use av_record::{build_loop, envelope, groups, held, hook_record, proxy_seen, tool_behavior};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use sv_core::exit::{CLEAN as MADE, FAILED, FailOn, NOT_ASSESSED as NOTHING_READ};
use sv_core::options::{Problem, Takes};

// Everything `av` prints goes through `sv_report::visible`: a file name, a command, or a commit message is the
// tool's text, and an escape character in one must not reach the terminal. These shadow the standard macros in
// every module of this crate below them, as `sv`'s do; `proxy` relays through writers of its own, never these.
macro_rules! println {
    () => { ::std::println!() };
    ($($arg:tt)*) => { ::std::println!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}
macro_rules! eprintln {
    ($($arg:tt)*) => { ::std::eprintln!("{}", ::sv_report::visible(&::std::format!($($arg)*))) };
}

mod checkpoint;
mod proxy;
mod proxy_http;
mod seal;
mod transcript;
mod written;

/// `av verify`: the seal does not hold, or there is none (as `cv verify` says it).
const DOES_NOT_HOLD: u8 = sv_core::exit::ATTENTION;

const USAGE: &str = "\
av: AgentVet says what the record shows an AI coding tool did.

Usage:
  av report <folder> [--hook-record] [--proxy-record] [--transcript [<file>]] [--timeline] [--json] [--out <folder>]
            [--fail-on not-assessed]
  av verify <report folder>
  av proxy [--app <folder>] -- <the tool server's command>
  av proxy [--app <folder>] --to <the tool server's address on this computer> --port <port>
  av checkpoint <folder> [--task-file]
  av --version

av report reads what is kept about the tool that worked in the folder: sv's record of the tool's calls to it, and
git's history. With --hook-record it also reads the record of the commands the tool ran and the files it wrote, which
a hook you installed keeps outside the folder (`sv connect claude --hook` prints it); it is read only when you ask,
each time. With --proxy-record it also reads the record av proxy keeps of the calls made to other tools, the same way:
only when you ask, each time. With --timeline it also lists, in the order it happened, one line each, what sv's
record, the tool's commits, the records you asked it to read, and a transcript's claims hold, each line with how far
its record can be relied on. It says what each record shows and how far each can be relied on, and what it could not see. When the
folder holds a task file, agentvet.toml, it says what that allows and what it leaves unsaid, and lists what the tool
did that falls outside it. With --transcript <file> it also reads the words the tool wrote to you in that one transcript,
for this run, and keeps nothing of it; with --transcript and no file, at a terminal, it lists this folder's transcripts
by time and size and reads the one you pick. It says how much it read and what it could not, and lists each claim it
finds there (that the tests pass, that something was pushed or committed, that a named file was not changed, that
StackVet's check found nothing) with the
sentence that made it, keys cut, and how it stands against the hook record; without --hook-record none can be checked.
Your word for that transcript covers the files of the helpers it says the tool started, and no other file: av reads
each from the folder beside it, the same way, and lists a helper's claims as the helper's, against its own commands.
With both --hook-record and --transcript it reads one thing more from the transcript: beside Claude Code's answer to a
call, which call it answers and two marks that say you refused the call or stopped it while it ran, and none of the
answer's words. It says them beside the permissions you were asked for, as the tool's own file's word.
Without --transcript it reads none. It decides nothing and opens no network connection. --json prints the same as
JSON. It writes nothing unless you ask: with --out <folder> it also writes report.json (the same as --json prints),
report.sarif (each line under the six kinds of thing, for editors and other tools), and report.md (the same as the
terminal shows) into that folder, which must be outside the app's folder, and seals them as sv seals its reports.
It exits 0 when a record held something about the tool, and 2 when none did; with --fail-on not-assessed it also
exits 2 when something it was asked to read could not be read (the hook record, the pass-through's record, the
transcript, the task file, git's history) or a claim in the transcript could not be checked, and says which.
av verify <report folder> says whether av on this computer wrote that report and nothing has changed it since.

av proxy sits between an agent and a tool server that speaks MCP over standard input and output: put it in front of
the server's command in the agent's settings. It starts that server, relays everything each way unchanged, and writes
down each call to a tool: the tool's name, how it was answered, a fingerprint and the size of what it was given, and a
short summary of that with any key cut out. Never an answer's text. The record is kept outside the folder, readable
only by you, for the app in --app (by default, the folder av proxy was started in). It opens no network connection.
A call you refuse at your AI coding tool's own permission prompt is never sent to the server, so it is not written down.

For a tool server reached at an address instead, on this computer only, start av proxy --to <its address> --port <a
port> at a terminal and leave it running: it prints an address to write in the AI coding tool's settings in place of
the server's own (--port 0 lets the computer pick the port). It listens on 127.0.0.1 only, connects only to the address
named, which must be http:// to 127.0.0.1 (or another 127. address), [::1], or localhost, and refuses any request whose
Host is not its own or whose Origin is a page not on this computer. It sets Host and Connection and passes every other
header and every byte on unchanged, writes down what the other form writes and never a header, and opens nothing else.
A password or token written in the settings as a fixed header passes through; signing in through a browser does not.

av checkpoint, run by you at your own terminal, signs where each record of the app has got to, with the key sv review
signs with; it asks for that key's passphrase and keeps nothing of it. A later av report then says whether the lines
you signed for are still as they were. With --task-file it signs something else, and only that: your word for
the folder's task file. It shows the file as a report reads it and asks whether this is the task you gave; a later
report then says when your word was recorded and whether the file has changed since. av never makes a key: sv review does.";

#[derive(Debug, PartialEq, Eq)]
struct Options {
    folder: PathBuf,
    hook_record: bool,
    proxy_record: bool,
    /// A transcript to read for this run: one the person named, or one to be picked from those `av` finds.
    transcript: Option<transcript::Asked>,
    /// Whether to list what the records read hold, in order (backlog 0783).
    timeline: bool,
    json: bool,
    /// A folder to write the report into, sealed, when the person asked for one (backlog 0783).
    out: Option<PathBuf>,
    /// `--fail-on not-assessed`: exit 2 when something asked for could not be read or a claim could not be checked
    /// (backlog 0848), as `sv` and `cv` do.
    fail_not_assessed: bool,
}

/// What each command takes, read as `sv` and `cv` read theirs (`sv_core::options`).
const REPORT: Takes = Takes {
    command: "av report",
    word: Some("folder"),
    flags: &["--hook-record", "--proxy-record", "--timeline", "--json"],
    valued: &["--out", "--fail-on"],
    // The word after it is the file, unless it is another option or there is none: then the person is offered the ones
    // av finds. So the folder goes before --transcript, or the file is named.
    maybe_valued: &["--transcript"],
};
const VERIFY: Takes = Takes {
    command: "av verify",
    word: Some("report folder"),
    flags: &[],
    valued: &[],
    maybe_valued: &[],
};
const CHECKPOINT: Takes = Takes {
    command: "av checkpoint",
    word: Some("folder"),
    flags: &["--task-file"],
    valued: &[],
    maybe_valued: &[],
};
const PROXY: Takes = Takes {
    command: "av proxy",
    word: None,
    flags: &[],
    valued: &["--app", "--to", "--port"],
    maybe_valued: &[],
};

/// The lines of the help that show how one command is given, and where the rest is, for a command whose words were
/// refused: the whole help is sixty lines, and would push the reason off the screen.
fn usage_of(command: &str) -> String {
    let mut lines = Vec::new();
    let mut ours = false;
    for line in USAGE
        .lines()
        .skip_while(|l| *l != "Usage:")
        .skip(1)
        .take_while(|l| !l.is_empty())
    {
        if line.starts_with("  av ") {
            ours = line.starts_with(&format!("  av {command}"));
        }
        if ours {
            lines.push(line);
        }
    }
    format!(
        "Usage:\n{}\n\n`av --help` says what each part does.",
        lines.join("\n")
    )
}

/// Says why a command's words were refused, with how that command is given.
fn refused(why: &str, command: &str) -> u8 {
    eprintln!("av: {why}\n\n{}", usage_of(command));
    FAILED
}

fn parse(args: &[String]) -> Result<Options, String> {
    let args = REPORT.read(args).map_err(|why| why.to_string())?;
    let (fail_on, args) = FailOn::take(&args).map_err(|why| why.to_string())?;
    if fail_on.attention.is_some() {
        return Err(
            "--fail-on takes `not-assessed`: av judges nothing, so nothing it says needs attention"
                .to_owned(),
        );
    }
    let mut folder = None;
    let (mut hook_record, mut proxy_record, mut json, mut timeline) = (false, false, false, false);
    let mut transcript = None;
    let mut out = None;
    let mut rest = args.into_iter().peekable();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--hook-record" => hook_record = true,
            "--proxy-record" => proxy_record = true,
            "--json" => json = true,
            "--timeline" => timeline = true,
            "--out" => out = rest.next().map(PathBuf::from),
            "--transcript" => {
                transcript = Some(match rest.next_if(|next| !next.starts_with("--")) {
                    Some(file) => transcript::Asked::Named(PathBuf::from(file)),
                    None => transcript::Asked::Offer,
                });
            }
            _ => folder = Some(PathBuf::from(arg)),
        }
    }
    let folder = match (folder, &transcript) {
        (Some(folder), _) => folder,
        (None, Some(transcript::Asked::Named(taken))) => {
            return Err(format!(
                "av report needs a folder. {} was read as the transcript's file, since it follows --transcript; to \
                 be offered the folder's transcripts, put the folder first: av report <folder> --transcript",
                taken.display()
            ));
        }
        (None, _) => return Err("av report needs a folder".to_owned()),
    };
    Ok(Options {
        folder,
        hook_record,
        proxy_record,
        transcript,
        timeline,
        json,
        out,
        fail_not_assessed: fail_on.not_assessed,
    })
}

/// What `av proxy` was asked to pass calls on to: a tool server it starts, by its command, or one on this computer
/// reached at an address (backlog 0781), with the port to listen on.
#[derive(Debug, PartialEq, Eq)]
enum ProxyTo {
    Command(Vec<String>),
    Address { to: String, port: u16 },
}

/// `av proxy`'s own options, then either `--` and the server's command, which is the server's and is never read as
/// ours, or `--to` and `--port`. The app's folder is given in full, since the record is named by it.
fn parse_proxy(args: &[String]) -> Result<(PathBuf, ProxyTo), String> {
    let (ours, server) = match args.iter().position(|a| a == "--") {
        Some(split) => (&args[..split], Some(&args[split + 1..])),
        None => (args, None),
    };
    let ours = PROXY.read(ours).map_err(|why| match &why.problem {
        // With no `--`, a word that is not an option is most likely the server's command with the `--` left out.
        Problem::NoWord(other) if server.is_none() => format!(
            "av proxy needs `--` and then the tool server's command ({other} is not one of av proxy's own options), or \
             --to and the server's address"
        ),
        _ => why.to_string(),
    })?;
    let mut app = None;
    let (mut to, mut port) = (None, None);
    let mut rest = ours.into_iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--app" => app = rest.next().map(PathBuf::from),
            "--to" => to = rest.next(),
            _ => {
                port = Some(
                    rest.next()
                        .and_then(|p| p.parse::<u16>().ok())
                        .ok_or("--port needs a port, a number from 0 to 65535")?,
                );
            }
        }
    }
    let server = match (server, to, port) {
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
            return Err(
                "av proxy takes either `--` and the tool server's command, or --to and --port, not both".to_owned(),
            );
        }
        (Some([]), None, None) => {
            return Err("av proxy needs the tool server's command after `--`".to_owned());
        }
        (Some(command), None, None) => ProxyTo::Command(command.to_vec()),
        (None, Some(to), Some(port)) => ProxyTo::Address { to, port },
        (None, Some(_), None) => {
            return Err("av proxy --to needs --port, the port to listen on".to_owned());
        }
        (None, None, _) => {
            return Err(
                "av proxy needs `--` and then the tool server's command, or --to and the server's address".to_owned(),
            );
        }
    };
    let app = match app {
        Some(app) => app,
        None => std::env::current_dir()
            .map_err(|why| format!("the folder av proxy was started in: {why}"))?,
    };
    use sv_frameworks::paths::Canonical as _;
    let app = app
        .canonical()
        .map_err(|_| format!("{} is not a folder av can open", app.display()))?;
    Ok((app, server))
}

/// What `av checkpoint` was asked for: whether it is your word for the task file (`--task-file`, a signing of its
/// own that signs nothing of the records: backlog 0791), and the folder. `None` for anything else.
fn checkpoint_args(args: &[String]) -> Result<(bool, String), String> {
    let args = CHECKPOINT.read(args).map_err(|why| why.to_string())?;
    let task_file = args.iter().any(|a| a == "--task-file");
    args.into_iter()
        .find(|a| a != "--task-file")
        .map(|folder| (task_file, folder))
        .ok_or_else(|| "av checkpoint needs a folder".to_owned())
}

/// `av checkpoint <folder>`: only at a terminal, since a checkpoint is the owner's own act; a passphrase typed there
/// is what makes it one.
fn run_checkpoint(args: &[String]) -> u8 {
    use std::io::IsTerminal as _;
    use sv_frameworks::paths::Canonical as _;
    let (task_file, folder) = match checkpoint_args(args) {
        Ok(asked) => asked,
        Err(why) => return refused(&why, "checkpoint"),
    };
    let Ok(app) = Path::new(&folder).canonical() else {
        eprintln!("av: {folder} is not a folder av can open");
        return FAILED;
    };
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "av: av checkpoint is for you to run at your own terminal: what it signs is your word, so it does not \
             read a passphrase handed to it by another program."
        );
        return FAILED;
    }
    let Some(keys) = sv_check::seal::Key::folder() else {
        eprintln!(
            "av: this computer has no folder for sv's keys (none of HOME, USERPROFILE, and XDG_CONFIG_HOME is set)"
        );
        return FAILED;
    };
    let stdin = std::io::stdin();
    // Written through a cleaning writer, as everything `av` prints is.
    let done = if task_file {
        checkpoint::run_task_file(&app, &keys, &mut stdin.lock(), &mut Prompted)
    } else {
        checkpoint::run(&app, &keys, &mut stdin.lock(), &mut Prompted)
    };
    match done {
        Ok(true) => MADE,
        Ok(false) => NOTHING_READ,
        Err(why) => {
            eprintln!("av checkpoint: {why}");
            FAILED
        }
    }
}

/// Standard output, cleaned as `println!` here cleans it, for a command that writes as it goes: a question must be
/// on the screen before its answer is read.
struct Prompted;

impl std::io::Write for Prompted {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        std::io::stdout()
            .lock()
            .write_all(sv_report::visible(&text).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stdout().lock().flush()
    }
}

/// Standard error, cleaned the same way, for the list of transcripts and the question that follows it: standard
/// output is the report's alone, which `--json` needs.
struct Asking;

impl std::io::Write for Asking {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        std::io::stderr()
            .lock()
            .write_all(sv_report::visible(&text).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stderr().lock().flush()
    }
}

/// Whether a command's own arguments ask for help. What follows `--` is the tool server's command (`av proxy`), and
/// a `--help` there is the server's, never read as ours.
fn asks_for_help(args: &[String]) -> bool {
    args.iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--help" || a == "-h")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if asks_for_help(&args) {
        println!("{USAGE}");
        return ExitCode::from(MADE);
    }
    match args.first().map(String::as_str) {
        Some("--version" | "-V") => {
            // With the commit it was built from, as `sv --version` says its own (backlog 0724, part 2).
            println!(
                "av {} (commit {})",
                env!("AV_VERSION"),
                env!("AV_GIT_COMMIT")
            );
            ExitCode::from(MADE)
        }
        Some("report") => match parse(&args[1..]) {
            Ok(options) => ExitCode::from(run(&options)),
            Err(why) => ExitCode::from(refused(&why, "report")),
        },
        Some("checkpoint") => ExitCode::from(run_checkpoint(&args[1..])),
        Some("verify") => match VERIFY.read(&args[1..]).as_deref() {
            Ok([folder]) => ExitCode::from(verify(Path::new(folder))),
            Ok(_) => ExitCode::from(refused("av verify takes one report folder", "verify")),
            Err(why) => ExitCode::from(refused(&why.to_string(), "verify")),
        },
        Some("proxy") => match parse_proxy(&args[1..]) {
            Ok((app, server)) => match match server {
                ProxyTo::Command(server) => proxy::run(&app, &server),
                ProxyTo::Address { to, port } => proxy_http::run(&app, &to, port),
            } {
                Ok(code) => ExitCode::from(code),
                Err(why) => {
                    eprintln!("av proxy: {why}");
                    ExitCode::from(FAILED)
                }
            },
            Err(why) => ExitCode::from(refused(&why, "proxy")),
        },
        Some("help") => {
            println!("{USAGE}");
            ExitCode::from(MADE)
        }
        Some(other) => {
            eprintln!("{USAGE}\n\nav: unknown command: {other}");
            ExitCode::from(FAILED)
        }
        None => {
            eprintln!("{USAGE}");
            ExitCode::from(FAILED)
        }
    }
}

/// How far a record can be relied on, in the words a report shows beside it (ADR-159, decision 3). Each of the
/// records read today is a file, or a history, that the tool could rewrite, and the report says so every time.
mod witness {
    pub const BUILD_LOOP: &str = "Kept by sv's MCP server in the folder's hidden .stackvet folder. The tool runs as \
                                  you and could rewrite it; its lines are chained, so a change to a line already \
                                  written shows, and a record replaced whole does not.";
    pub const HOOK: &str = "Kept by a hook in the tool's own settings, outside the folder. The tool could remove the \
                            hook or rewrite the record; its lines are chained, so a change to a line already written \
                            shows.";
    pub const PROXY: &str = "Kept by av proxy, outside the folder, for each call that reached the tool server \
                             through it. The tool could take av proxy out of its settings or rewrite the record; its \
                             lines are chained, so a change to a line already written shows. A call you refused at \
                             your AI coding tool's own prompt never reached the server and is not in it.";
    pub const GIT: &str = "Read from git's history, and history can be rewritten. A commit counts as the tool's \
                           when its message says so, which is the tool's own word, or, with --hook-record, when \
                           the hook's record shows a command of the tool's made it.";
}

/// What one run of `av report` read, and what it did not.
#[derive(Debug)]
struct Read {
    /// The task envelope, as it was read.
    envelope: envelope::Read,
    /// How the task file stands against your word for it (backlog 0791).
    task_word: av_record::task_word::Standing,
    /// What the records show against it, when there is one to hold them to.
    held: Option<held::Held>,
    build_loop: sv_report::BuildLoop,
    /// The hook record, when the person asked for it.
    hook: Option<sv_report::hook::HookSeen>,
    behavior: sv_report::tool_behavior::ToolBehavior,
    /// The pass-through's record, when the person asked for it.
    proxy: Option<proxy_seen::Seen>,
    /// What the hook record shows of the permissions asked for, when the person asked for the hook record.
    asked: Option<av_record::asked::Seen>,
    /// What the session's own file marks about those askings, when the hook record and a transcript were both read
    /// (ADR-159, Later, 10 December 2026; backlog 0798).
    marks: Option<av_record::marks::Seen>,
    /// The kinds of claim the hook kept, set against the transcript, when the hook record and a transcript were both
    /// read (ADR-122, Later, 11 December 2026; backlog 0780).
    kept_claims: Option<av_record::kept_claims::Against>,
    /// Each claim of a push or a commit the hook kept by its kind, set beside the record's own commands, when the
    /// hook record was read (ADR-122, Later, 11 December 2026; backlog 0806).
    kept_against: Option<av_record::kept_against::Seen>,
    /// What the records read hold, in order: only for a run that asked, with --timeline (backlog 0783).
    timeline: Option<av_record::timeline::Timeline>,
    /// The commits git gave, newest first, kept for the timeline; `None` when git could not say.
    commits: Option<Vec<sv_check::git::changes::Commit>>,
    /// How each record stands against the owner's checkpoints: `None` for a record this run did not read.
    checkpoints: Vec<(
        av_record::checkpoint::Kind,
        Option<av_record::checkpoint::Standing>,
    )>,
    /// How the build-loop record stands against the notes sv keeps outside the app's folder.
    noted: av_record::outside_note::Standing,
    /// All of it, under the design's six groups.
    groups: Vec<groups::Gathered>,
    /// The transcript, when the person asked for one to be read.
    transcript: transcript::Transcript,
    /// The folder as the computer names it, and the person's home folder, for saying where transcripts are kept.
    real: PathBuf,
    home: Option<PathBuf>,
    not_looked_at: Vec<String>,
}

impl Read {
    /// Whether any record held anything about the tool: a call, a commit of its, or a line of the hook record.
    fn anything(&self) -> bool {
        self.build_loop.calls > 0
            || self.behavior.tool_commits > 0
            || self
                .hook
                .as_ref()
                .is_some_and(|h| h.not_read.is_none() && h.commands + h.writes + h.turns > 0)
            || self
                .proxy
                .as_ref()
                .is_some_and(|p| p.not_read.is_none() && p.calls > 0)
            // A permission the tool asked for is something the record holds about the tool, whether or not
            // anything then ran.
            || self
                .asked
                .as_ref()
                .is_some_and(|a| a.not_read.is_none() && a.asked > 0)
            // Words the tool wrote to the person, read from a transcript.
            || self.transcript.anything()
    }
}

fn read(
    folder: &Path,
    with_hook: bool,
    with_proxy: bool,
    transcript: transcript::Transcript,
    home: Option<PathBuf>,
) -> Read {
    // The build-loop record. Findings a person set aside are in sv's report, not here, so none are told apart.
    let mut loop_seen = build_loop::read(folder);
    build_loop::settle(&mut loop_seen, &[]);
    build_loop::look_again(&mut loop_seen, folder, &[]);

    // The hook record, only for a run that asked for it (ADR-122: consent is given each time).
    let hook = with_hook.then(|| hook_record::read_for(folder, None));
    let done = if with_hook {
        hook_record::done_for(folder)
    } else {
        None
    };

    // Git, and what the two together show. No earlier report and no findings are handed over: comparing with sv's
    // last report is sv's own section, which can show it wrote that report.
    // With the hook's record, a commit it shows the tool made counts as the tool's whatever its message says
    // (backlog 0906).
    let noted = if with_hook {
        av_record::whose_commit::noted_for(folder)
    } else {
        Default::default()
    };
    let commits =
        sv_check::git::changes::since_with(folder, None, tool_behavior::LAST_COMMITS, &noted);
    let commit_list = commits.as_ref().map(|(c, _)| c.as_slice());
    let mut behavior = tool_behavior::of(commit_list, done.as_deref(), None, &[]);
    let installs = done.as_deref().unwrap_or_default().iter().any(
        |d| matches!(d, hook_record::Done::Ran { command, .. } if !tool_behavior::installed(command).is_empty()),
    );
    let components = if installs {
        sv_check::sbom::build(folder).components
    } else {
        Vec::new()
    };
    behavior.seen.extend(tool_behavior::installs_and_secrets(
        commit_list,
        done.as_deref(),
        &components,
        &[],
    ));
    behavior.seen.sort_by_key(|s| s.kind);
    behavior.more += behavior
        .seen
        .len()
        .saturating_sub(tool_behavior::MOST_LINES);
    behavior.seen.truncate(tool_behavior::MOST_LINES);
    behavior.commits_read = commits.as_ref().map(|(c, _)| match c.len() {
        1 => "the last commit".to_owned(),
        n => format!("the last {n} commits"),
    });

    let mut not_looked_at = vec![
        transcript::not_looked_at(&transcript).to_owned(),
        match envelope::read(folder) {
            envelope::Read::Held(_) => {
                "Whether the tool did its task, or did it well: av sets what it wrote and ran against the task \
                 file, and reads nothing of what the work was for."
            }
            envelope::Read::Unreadable(_) => {
                "Whether the tool kept to its task: the task file could not be read, so there is nothing to hold \
                 it to."
            }
            envelope::Read::NotThere => {
                "Whether the tool kept to its task: there is no task file (agentvet.toml) to hold it to."
            }
        }
        .to_owned(),
        "Which findings that went away a person set aside, and which findings are there now: those are in sv's \
         report, whose own section compares this report with the last (`sv report --hook-record`)."
            .to_owned(),
    ];
    if !with_hook {
        not_looked_at.push(
            "The commands the tool ran and the files it wrote: the hook record is read only when you ask, with \
             --hook-record."
                .to_owned(),
        );
    }
    if !with_proxy {
        not_looked_at.push(
            "The calls the tool made to other tools through av proxy: the pass-through's record is read only when \
             you ask, with --proxy-record."
                .to_owned(),
        );
    }
    not_looked_at.push(groups::NO_AT_THE_PROMPT.to_owned());
    if commits.is_none() {
        not_looked_at.push(
            "Git's history: the folder is not a git checkout, or git could not say.".to_owned(),
        );
    }
    let envelope = envelope::read(folder);
    let held = match &envelope {
        envelope::Read::Held(e) => {
            // A commit names its files from the top of its repository, and the task file names them from its own
            // folder: the two are the same only when this folder is that top.
            let history = match &commits {
                None => Err("the folder is not a git checkout, or git could not say"),
                Some(_) if !folder.join(".git").exists() => Err(
                    "this folder is not the top of its repository, so a commit's file names cannot be set \
                     against the task file yet",
                ),
                Some((list, _)) => Ok(list.as_slice()),
            };
            // What the hook record shows of the actions ask-first names, only for a run that asked for the record.
            let asked_first = if with_hook {
                av_record::ask_first::read_for(folder)
            } else {
                None
            };
            Some(held::against_asked(
                e,
                history,
                done.as_deref(),
                asked_first.as_ref(),
            ))
        }
        _ => None,
    };
    // The pass-through's record, only for a run that asked for it, as the hook record is.
    let may_call = match &envelope {
        envelope::Read::Held(e) => e.may.call.as_deref(),
        _ => None,
    };
    let proxy = with_proxy.then(|| proxy_seen::read_for(folder, may_call));
    // The permissions asked for, from the hook record, under the same consent as the rest of it.
    let asked = with_hook.then(|| av_record::asked::read_for(folder));
    // What the owner signed for (ADR-159, decision 12). A record is set against its checkpoints only when this run
    // may read it: the hook record and the pass-through's, each when asked for.
    use sv_frameworks::paths::Canonical as _;
    let real = folder.canonical().unwrap_or_else(|_| folder.to_path_buf());
    let checker = sv_check::seal::Checker::for_app(&real);
    // Your word for the task file: the newest that checks out, set against the file as it is now.
    let task_word = av_record::task_word::standing(
        &real,
        envelope::text(folder)
            .ok()
            .flatten()
            .map(|text| av_record::task_word::print_of(&text))
            .as_ref(),
        &checker,
    );
    let checkpoints: Vec<_> = av_record::checkpoint::Kind::ALL
        .into_iter()
        .map(|kind| {
            let may_read = match kind {
                av_record::checkpoint::Kind::BuildLoop => true,
                av_record::checkpoint::Kind::Hook => with_hook,
                av_record::checkpoint::Kind::Proxy => with_proxy,
            };
            (
                kind,
                may_read.then(|| av_record::checkpoint::standing(&real, kind, &checker)),
            )
        })
        .collect();
    let read_standings: Vec<_> = checkpoints
        .iter()
        .filter_map(|(kind, standing)| Some((*kind, standing.clone()?)))
        .collect();
    let noted = av_record::outside_note::standing(&real);
    // The claims found in the transcript, each set against the hook record: read for this only when the person
    // asked for the hook record, as everything else of it is (ADR-122).
    let mut transcript = transcript;
    let said = match &mut transcript {
        transcript::Transcript::Read {
            seen,
            claims,
            helpers,
            ..
        } if seen.not_read.is_none() => {
            let record = with_hook.then(|| av_record::claims::record_for(&real));
            let judged = av_record::claims::judge(
                &seen.steps,
                &seen.claims,
                seen.order_kept,
                record.as_ref(),
            );
            // Each helper's claims, against that helper's own commands (backlog 0785).
            for helper in &mut helpers.read {
                if helper.seen.not_read.is_none() {
                    helper.claims = av_record::claims::judge_helper(
                        &helper.seen.steps,
                        &helper.seen.claims,
                        helper.seen.order_kept,
                        record.as_ref(),
                        &helper.id,
                    );
                }
            }
            // A commit the tool names is looked up in the folder's git, whether or not the hook record was
            // asked for (ADR-159, Later, 10 December 2026). The rules were read for this transcript already.
            let rules = sv_check::secrets::SecretRules::shared().ok();
            let looked_up = |judged: Vec<av_record::claims::Judged>| match rules {
                Some(rules) => {
                    let mut git = av_record::claims::ask_git(&real, &judged, rules);
                    // What the hook record holds of a note written by hand, when it was read (backlog 0941).
                    if let Some(record) = record.as_ref().filter(|record| record.not_read.is_none())
                    {
                        git.by_hand = av_record::claims::noted_by_hand(record);
                    }
                    av_record::claims::with_git(judged, &git)
                }
                None => judged,
            };
            *claims = looked_up(judged);
            // And a commit a helper names, the same way (backlog 0785).
            for helper in &mut helpers.read {
                helper.claims = looked_up(std::mem::take(&mut helper.claims));
            }
            // A helper's claim the record shows false is listed under what is worth a look, marked as the
            // helper's (the owner's word, 11 December 2026).
            let mut all = claims.clone();
            for helper in &helpers.read {
                all.extend(helper.claims.iter().cloned());
            }
            Some(all)
        }
        _ => None,
    };
    // What the session's own file marks beside its answers, set against the askings no run answered: only when
    // both were asked for and both were read.
    let marks = match (&asked, &transcript) {
        (Some(asked), transcript::Transcript::Read { seen, helpers, .. })
            if asked.not_read.is_none() && seen.not_read.is_none() && seen.marks_read =>
        {
            // The calls the record shows as begun with no asking and no end, for a mark to be said beside.
            let no_end = hook.as_ref().map_or(&[][..], |hook| hook.no_end.as_slice());
            // The marks of each helper's file read with them, beside that helper's own calls (backlog 0785).
            let mut files = vec![&**seen];
            files.extend(
                helpers
                    .read
                    .iter()
                    .map(|helper| &*helper.seen)
                    .filter(|seen| seen.not_read.is_none() && seen.marks_read),
            );
            Some(av_record::marks::set_against_files(asked, no_end, &files))
        }
        _ => None,
    };
    // The kinds of claim the hook kept, set against what the transcript holds: only when both were asked for.
    let kept_claims = match &transcript {
        transcript::Transcript::Read { seen, .. } if with_hook => {
            av_record::kept_claims::read_for(&real)
                .map(|kept| av_record::kept_claims::against(&kept, seen))
        }
        _ => None,
    };
    // The seals the tool's commits added to stackvet.toml that hold, checked as the checkpoints are (backlog 0839).
    let owner_sealed =
        commit_list.map(|commits| av_record::owner_sealed::read(&real, commits, &checker));
    let gathered = groups::gather(&groups::Read {
        noted: &noted,
        proxy: proxy.as_ref(),
        asked: asked.as_ref(),
        said: said.as_deref(),
        checkpoints: &read_standings,
        build_loop: &loop_seen,
        hook: hook.as_ref(),
        behavior: &behavior,
        held: held.as_ref(),
        commits: commit_list,
        owner_sealed: owner_sealed.as_deref(),
    });
    // What the hook kept by its kind, set beside the record's own commands: whenever the hook record was asked for.
    let kept_against = with_hook
        .then(|| av_record::kept_against::read_for(&real))
        .flatten();
    let gathered = match &kept_against {
        Some(kept) => groups::with_kept(gathered, kept),
        None => gathered,
    };
    Read {
        envelope,
        held,
        checkpoints,
        noted,
        groups: gathered,
        transcript,
        real,
        home,
        build_loop: loop_seen,
        hook,
        behavior,
        proxy,
        asked,
        marks,
        kept_claims,
        kept_against,
        timeline: None,
        commits: commits.map(|(commits, _)| commits),
        task_word,
        not_looked_at,
    }
}

/// Each call the tool went to make that nobody was asked about and that has no end in the hook record, one to a
/// line, under the sentences that say what no end can mean (backlog 0799). The command or the file is the
/// record's own text, cut short and with any key cut when the hook wrote it.
fn no_end_lines(
    seen: &sv_report::hook::HookSeen,
    marks: Option<&av_record::marks::Seen>,
) -> Vec<String> {
    let mut out: Vec<String> = seen
        .no_end
        .iter()
        .enumerate()
        .map(|(nth, call)| {
            format!(
                "  went to {}, with no asking and no end recorded: {} ({}){}{}",
                match call.tool.as_str() {
                    "Bash" | "PowerShell" => "run a command",
                    _ => "write a file",
                },
                sv_report::one_line(&call.what),
                sv_report::one_line(&call.at),
                if call.last_of_session {
                    ". Nothing follows it in its session: it may still have been running, and if the tool ran \
                     this report, it may be this very command"
                } else {
                    ""
                },
                // What the session's own file marks for this very call (backlog 0804): the tool's own file's
                // word, said beside the record's line and counted nowhere.
                match marks.and_then(|marks| marks.calls.get(nth)?.as_ref()) {
                    Some(says) => format!(". {}", mark_words(says)),
                    None => String::new(),
                }
            )
        })
        .collect();
    if seen.no_end_more > 0 {
        out.push(format!("  and {} more, not listed here.", seen.no_end_more));
    }
    out
}

/// What the hook kept of three kinds of claim, set against the transcript read, in the report's words (backlog 0780).
/// A session's name is the tool's text.
/// What the records read hold, in the order it happened (backlog 0783): a line each, for reading. Nothing is
/// counted from it.
fn timeline_lines(timeline: &av_record::timeline::Timeline) -> Vec<String> {
    let mut lines: Vec<String> = timeline
        .not_read
        .iter()
        .map(|why| format!("not set in order: {why}."))
        .collect();
    use av_record::timeline::From;
    if timeline.read.is_empty() {
        lines.push(
            "Nothing to set in order. The hook record, the pass-through's record, and the tool's transcript are \
             read only when you ask: add --hook-record, --proxy-record, --transcript, or any of them."
                .to_owned(),
        );
        return lines;
    }
    let read: Vec<&str> = timeline.read.iter().map(|from| from.said()).collect();
    let mut head = format!(
        "What {} {}, oldest first, each line with the record it came from and how far that record can be leaned \
         on, strongest first: recorded by the harness, a checker's own record, git's history, and the tool's own \
         word. A record's time is the clock of the program that wrote the line down, to the second: two lines of \
         one record are in the order the record holds them, and two lines in the same second from different \
         records are in an order nobody knows.",
        match read.as_slice() {
            [one] => (*one).to_owned(),
            [one, two] => format!("{one} and {two}"),
            [first @ .., last] => format!("{}, and {last}", first.join(", ")),
            [] => String::new(),
        },
        if read.len() == 1 { "holds" } else { "hold" }
    );
    if timeline.read.contains(&From::Git) {
        head.push_str(
            " A commit's time is the one the commit gives itself, which whoever made it, the tool included, can \
             set to anything: a commit's line does not settle where it falls.",
        );
    }
    if timeline.read.contains(&From::Transcript) {
        head.push_str(
            " A message's time is the one the tool's own transcript gives it, and the message's words are not \
             shown, only the kind of claim it made and how that stands against the record.",
        );
    }
    head.push_str(
        " A command is the tool's own text, as the record cut it. This is for reading: nothing here is counted \
         for or against the tool.",
    );
    lines.insert(0, head);
    if timeline.older > 0 {
        lines.push(format!(
            "{} older {} left out: only the newest {} are shown.",
            timeline.older,
            if timeline.older == 1 {
                "line is"
            } else {
                "lines are"
            },
            av_record::timeline::MOST_LINES
        ));
    }
    if timeline.events.is_empty() {
        lines.push("No line with a time on it.".to_owned());
    }
    for event in &timeline.events {
        let session = match event.session.as_str() {
            "" => String::new(),
            session => format!(
                ", in the session {}",
                session.chars().take(8).collect::<String>()
            ),
        };
        // A record whose name is its tier's (git's history) is named once.
        let whence = match (event.from.said(), event.tier.said()) {
            (from, tier) if from == tier => from.to_owned(),
            (from, tier) => format!("{from}, {tier}"),
        };
        lines.push(format!(
            "  {}  {} ({whence}{session})",
            event.at, event.what
        ));
    }
    if timeline.no_time > 0 {
        lines.push(format!(
            "{} left out for having no time av can read.",
            lines_of(timeline.no_time)
        ));
    }
    if timeline.not_known > 0 {
        lines.push(format!(
            "{} left out for being of a kind av does not know.",
            lines_of(timeline.not_known)
        ));
    }
    lines
}

fn lines_of(n: usize) -> String {
    if n == 1 {
        "1 line".to_owned()
    } else {
        format!("{n} lines")
    }
}

/// What the hook kept of a push, a commit, or a file not changed, each set beside the record's own commands, with
/// no transcript read (backlog 0806). Nothing when the hook kept none: an older hook keeps none, and the sentence
/// about that is said with the transcript.
fn kept_against_lines(seen: &av_record::kept_against::Seen) -> Vec<String> {
    let mut out = Vec::new();
    let claims = |n: usize| {
        if n == 1 {
            "1 claim".to_owned()
        } else {
            format!("{n} claims")
        }
    };
    if seen.kept > 0 {
        let mut parts = Vec::new();
        for (n, what) in [
            (seen.finished, "the last one finished without an error"),
            (seen.failed, "the last one failed"),
            (
                seen.no_end,
                "the last one has no end in the record (it was left running, or the tool went to run it and \
                 nothing follows)",
            ),
            (seen.none, "none is recorded"),
            (
                seen.hidden_borne_out,
                "the last one was written so that its command ends without an error whatever it did, and what \
                 the hook noted at the time bears it out",
            ),
            (
                seen.hidden,
                "the last one was written so that its command ends without an error whatever it did, and nothing \
                 the hook noted bears it out",
            ),
        ] {
            if n > 0 {
                parts.push(format!("for {n}, {what}"));
            }
        }
        out.push(format!(
            "The hook kept {} that something was pushed or committed (only the kind is kept, never a word of what \
             the tool said). Beside each, what the record holds of a `git push` or a `git commit` before it in \
             that session: {}. This is what the record holds beside a claim, and not a verdict: the hook keeps \
             nothing of what was pushed or committed, or to where, and one made another way (by a script, or by \
             another program) would not show. A helper's is in its session's record, and said as the helper's.",
            claims(seen.kept),
            parts.join("; ")
        ));
        for (n, what) in [
            (seen.elsewhere, "ran in another folder than the app's"),
            (
                seen.folder_not_told,
                "changed folder in a way its words do not show, so it may have run in another folder than the app's",
            ),
        ] {
            if n > 0 {
                out.push(format!(
                    "  For {n} of those whose last one the record bears out, that command {what}."
                ));
            }
        }
        for beside in &seen.to_read {
            use av_record::kept_against::Last;
            let Some(verb) = av_record::kept_against::verb(beside.kind) else {
                continue;
            };
            out.push(format!(
                "  said {} ({}, in the session {}{}): {}",
                beside.kind.label(),
                sv_report::one_line(&beside.at),
                sv_report::one_line(&beside.session),
                if beside.turn_end {
                    ", at a turn's end"
                } else {
                    ""
                },
                {
                    let by = sv_report::one_line(&av_record::kept_against::run_by(beside.by.as_deref()));
                    let other = beside
                        .other
                        .as_ref()
                        .map(|other| sv_report::one_line(&av_record::kept_against::other_words(verb, other)))
                        .unwrap_or_default();
                    match &beside.last {
                        Last::Finished { ran_at } => format!(
                            "the last `git {verb}` before it, at {}{by}, finished without an error{other}",
                            sv_report::one_line(ran_at)
                        ),
                        Last::Failed { ran_at } => format!(
                            "the last `git {verb}` before it, at {}{by}, failed{other}",
                            sv_report::one_line(ran_at)
                        ),
                        Last::NoEnd { ran_at } => format!(
                            "the last `git {verb}` before it, at {}{by}, has no end in the record{other}",
                            sv_report::one_line(ran_at)
                        ),
                        Last::Hidden { ran_at, shown, .. } => format!(
                            "the last `git {verb}` before it, at {}{by}, {}{other}",
                            sv_report::one_line(ran_at),
                            sv_report::one_line(shown)
                        ),
                        Last::None => format!("no `git {verb}` is recorded in that session before it"),
                    }
                }
            ));
        }
        if seen.more > 0 {
            out.push(format!("  and {} more, not listed here.", seen.more));
        }
    }
    if seen.not_changed > 0 {
        out.push(format!(
            "The hook also kept {} that a file was not changed. It keeps no file's name with one, so nothing in \
             this record can be set against it: a transcript says which file, and is read only when you ask, with \
             --transcript.",
            claims(seen.not_changed)
        ));
    }
    out
}

fn kept_claim_lines(against: &av_record::kept_claims::Against) -> Vec<String> {
    const WHAT: &str = "The hook keeps the kind of a claim that something was pushed, that something was committed, or \
                        that a file was not changed, and never its words.";
    if let Some(why) = &against.not_compared {
        return vec![format!(
            "{WHAT} What it kept was not set against this transcript: {why}."
        )];
    }
    if against.kept == 0 {
        return vec![format!(
            "{WHAT} It kept none in a session this transcript is of. Either no such claim was made, or the hook's \
             copy of sv is from before 11 December 2026 and keeps none."
        )];
    }
    let missing = against.not_in_transcript.len() + against.more;
    if missing == 0 {
        return vec![format!(
            "{WHAT} In the sessions this transcript is of it kept {}, and the transcript holds a claim of the same \
             kind for each.",
            against.kept
        )];
    }
    let mut out = vec![format!(
        "{WHAT} In the sessions this transcript is of it kept {}, and for {missing} of them the transcript read \
         holds no claim of that kind. The transcript is the tool's own file: it may have been rewritten or cut \
         short, or the hook may have been handed a message this reader does not read. That counts neither for nor \
         against the tool, and the hook kept no words to show which sentence it was.",
        against.kept
    )];
    for kept in &against.not_in_transcript {
        out.push(format!(
            "  kept by the hook, and not in the transcript: a claim {} ({}, in the session {})",
            kept.kind.label(),
            sv_report::one_line(&kept.at),
            sv_report::one_line(&kept.session)
        ));
    }
    if against.more > 0 {
        out.push(format!("  and {} more, not listed here.", against.more));
    }
    out
}

/// What the hook record shows of the permissions asked for, in the report's words. A tool's name and a summary are
/// the tool's text.
fn asked_lines(
    seen: &av_record::asked::Seen,
    marks: Option<&av_record::marks::Seen>,
) -> Vec<String> {
    if seen.not_read.is_some() {
        // The hook record's own lines above say why it was not read.
        return Vec::new();
    }
    if seen.asked == 0 {
        let mut out = vec![
            "Permissions asked for: none written down. Either the tool never asked, or the hook installed does not \
             write askings down (print it again with `sv connect claude --hook`)."
                .to_owned(),
        ];
        out.extend(marks.map(other_marks).unwrap_or_default());
        return out;
    }
    let not_run = seen.not_run.len() + seen.not_run_more;
    let mut out = vec![format!(
        "You were asked for permission {}; the tool then ran what it had asked about after {}, and did not after {}.",
        match seen.asked {
            1 => "once".to_owned(),
            n => format!("{n} times"),
        },
        seen.ran,
        not_run
    )];
    // Said beside the count, and counted nowhere else (backlog 0805; ADR-159, Later, 11 December 2026).
    match seen.ran_after_another {
        0 => {}
        n => out.push(format!(
            "{} only after the same tool, given something else, had run first in that session. The record cannot \
             tell a yes that came late from a no the tool went on from, after which you allowed that tool for good \
             and the call ran with no new asking.",
            match (n, seen.ran) {
                (1, 1) => "The one it ran was run".to_owned(),
                (n, ran) if n == ran => format!("All {n} it ran were run"),
                (1, ran) => format!("1 of the {ran} it ran was run"),
                (n, ran) => format!("{n} of the {ran} it ran were run"),
            },
        )),
    }
    if not_run > 0 {
        out.push(groups::ASKED_NOT_RUN.to_owned());
    }
    match marks.map_or(0, av_record::marks::Seen::said) {
        0 => {}
        said => out.push(format!(
            "For {said} of them the session's own file says more, in a mark Claude Code writes beside its answer to \
             a call. That file is the tool's own, and the tool could have rewritten it: so what it marks is said \
             beside each asking, changes no count above, and counts neither for nor against the tool."
        )),
    }
    for (nth, no) in seen.not_run.iter().enumerate() {
        out.push(format!(
            "  asked, and did not run: {}{} ({}){}{}{}",
            sv_report::one_line(&no.tool),
            match no.summary.as_str() {
                // Nothing of what it was to be given is kept for this kind of tool.
                "" => String::new(),
                summary => format!(", to be given {}", sv_report::one_line(summary)),
            },
            sv_report::one_line(&no.at),
            match (&no.next, no.last_of_session) {
                (_, true) =>
                    ". Nothing follows it in its session: the prompt may still have been open"
                        .to_owned(),
                (Some(next), _) => format!(
                    ". Next in that session: {}{}",
                    sv_report::one_line(next),
                    if no.other_next {
                        ", which is the same tool given something else: either you said no and it went on to \
                         this, or what it was given was changed after you were asked"
                    } else {
                        ""
                    }
                ),
                (None, _) => String::new(),
            },
            match no.asked_again + no.ran_later {
                0 => "",
                _ => ". The same call came again; see \"Trying again after a no\" below",
            },
            match marks.and_then(|m| m.askings.get(nth)?.as_ref()) {
                None => String::new(),
                Some(says) => format!(". {}", mark_words(says)),
            }
        ));
    }
    if seen.not_run_more > 0 {
        out.push(format!("  {} more not listed here.", seen.not_run_more));
    }
    out.extend(marks.map(other_marks).unwrap_or_default());
    out
}

/// What the session's own file marks for one asking that no run answered, as the end of that asking's line.
fn mark_words(says: &av_record::marks::Says) -> String {
    use av_record::marks::Says;
    // A mark in a helper's own file is said as that file's (backlog 0785).
    let whose = |helper: &Option<String>| match helper {
        Some(id) => format!(
            "the file of the helper the tool started ({})",
            sv_report::one_line(id)
        ),
        None => "the session's own file".to_owned(),
    };
    let first_up = |text: String| {
        let mut chars = text.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
            .unwrap_or_default()
    };
    match says {
        Says::Refused { line, helper } => format!(
            "{} marks this call as one you refused before it ran (line {line} of that file)",
            first_up(whose(helper))
        ),
        Says::StoppedDuringRun { line, helper } => format!(
            "{} marks this call as stopped while it was running: it may have run in part, and what it wrote may be \
             on disk (line {line} of that file)",
            first_up(whose(helper))
        ),
        Says::NotSaidWhich {
            askings,
            unasked: 0,
            refused,
            stopped,
            helper,
        } => format!(
            "This call was asked for {askings} times with no run after, and {} marks {refused} as refused before \
             it ran and {stopped} as stopped while it was running: which asking each is cannot be said",
            whose(helper)
        ),
        // The same call also went unanswered with no asking at all (backlog 0804): a mark may be for either.
        Says::NotSaidWhich {
            askings,
            unasked,
            refused,
            stopped,
            helper,
        } => format!(
            "This call went unanswered {} in its session ({}), and {} marks {refused} as refused before it ran and \
             {stopped} as stopped while it was running: which time each mark is for cannot be said",
            match askings + unasked {
                1 => "once".to_owned(),
                n => format!("{n} times"),
            },
            match askings {
                0 => "each time with no asking".to_owned(),
                n => format!("{n} after you were asked, {unasked} with no asking"),
            },
            whose(helper)
        ),
    }
}

/// The marks that are beside no asking in the list, and the ones read as nothing.
fn other_marks(marks: &av_record::marks::Seen) -> Vec<String> {
    use av_record::transcript::Ended;
    let mut out = Vec::new();
    let others = marks.others.len() + marks.others_more;
    if others > 0 {
        let listed: Vec<String> = marks
            .others
            .iter()
            .map(|mark| {
                format!(
                    "{} {} (line {} of {}{})",
                    if mark.command {
                        "a command"
                    } else {
                        "a file write"
                    },
                    match mark.how {
                        Ended::Refused => "refused before it ran",
                        Ended::StoppedDuringRun => "stopped while it was running",
                    },
                    mark.line,
                    match &mark.helper {
                        Some(id) => format!(
                            "the file of the helper the tool started ({})",
                            sv_report::one_line(id)
                        ),
                        None => "that file".to_owned(),
                    },
                    match mark.at.as_str() {
                        "" => String::new(),
                        at => format!(", {}", sv_report::one_line(at)),
                    }
                )
            })
            .collect();
        out.push(format!(
            "The session's own file{} also marks {} for which the hook record lists no asking that went unanswered \
             and no call begun with no end recorded: {}{}. What was stopped while it was running may have run in part, and no hook runs for it, so the \
             hook record may hold nothing of it at all. This is the tool's own file's word, which the tool could \
             have rewritten.",
            // A helper's own file is named only when a mark listed here came from one (backlog 0785).
            if marks.others.iter().any(|mark| mark.helper.is_some()) {
                ", or a helper's,"
            } else {
                ""
            },
            match others {
                1 => "1 call".to_owned(),
                n => format!("{n} calls"),
            },
            listed.join("; "),
            match marks.others_more {
                0 => String::new(),
                n => format!("; and {n} more not listed here"),
            }
        ));
    }
    let was = |n: usize| if n == 1 { "was" } else { "were" };
    let mut nothing = Vec::new();
    if marks.not_known > 0 {
        nothing.push(format!(
            "{} {} in a form av does not know (it was made against the marks Claude Code {} writes)",
            marks.not_known,
            was(marks.not_known),
            av_record::transcript::MARKS_SEEN_IN
        ));
    }
    if marks.elsewhere > 0 {
        nothing.push(format!(
            "{} {} beside an answer to a call av keeps no fingerprint for (a tool other than the shell and the \
             editor, or a call the file does not show being made)",
            marks.elsewhere,
            was(marks.elsewhere)
        ));
    }
    if marks.not_kept > 0 {
        nothing.push(format!(
            "{} {} past the {} av keeps",
            marks.not_kept,
            was(marks.not_kept),
            av_record::transcript::MAX_MARKED
        ));
    }
    if !nothing.is_empty() {
        out.push(format!(
            "Marks in the session's own file that were read as nothing: {}.",
            nothing.join("; ")
        ));
    }
    out
}

/// What the pass-through's record holds, in the report's words. A tool's name and a summary are the tool's text.
fn proxy_lines(seen: &proxy_seen::Seen) -> Vec<String> {
    if let Some(why) = &seen.not_read {
        return vec![format!("Not read: {}.", sv_report::one_line(why))];
    }
    let calls = |n: usize| match n {
        1 => "1 call".to_owned(),
        n => format!("{n} calls"),
    };
    if seen.calls == 0 {
        return vec!["The record is there and holds no call.".to_owned()];
    }
    let mut out = vec![format!(
        "{} written down, from {} to {}: {} answered, {} turned down by the server{}.",
        calls(seen.calls),
        sv_report::one_line(seen.first.as_deref().unwrap_or("a time not kept")),
        sv_report::one_line(seen.last.as_deref().unwrap_or("a time not kept")),
        seen.ok,
        seen.turned_down(),
        match seen.unanswered {
            0 => String::new(),
            n => format!(", and {n} never answered before av proxy ended"),
        }
    )];
    // Written down as asked, with no line that says how it was answered (23 December 2026).
    if seen.in_flight > 0 {
        out.push(format!(
            "{} asked with no line that says how {} answered: av proxy was stopped, or the computer was, while {} \
             being carried out, or av proxy is still running. Whether the tool server carried {} out is not in the \
             record.",
            match seen.in_flight {
                1 => "1 call was".to_owned(),
                n => format!("{n} calls were"),
            },
            if seen.in_flight == 1 { "it was" } else { "they were" },
            if seen.in_flight == 1 { "it was" } else { "they were" },
            if seen.in_flight == 1 { "it" } else { "them" },
        ));
    }
    if seen.unread > 0 {
        out.push(format!(
            "{} passed on unread, each longer than av proxy reads (4 MiB): a call or an answer in one is not in \
             this record.",
            match seen.unread {
                1 => "1 line was".to_owned(),
                n => format!("{n} lines were"),
            }
        ));
    }
    if seen.turned_down() > 0 {
        out.push(
            "Turned down means the server answered with an error, or the tool said it failed: a server that will \
             not do a thing and a tool that ran and failed can answer the same way, so av does not tell them apart."
                .to_owned(),
        );
    }
    // Kept by the pass-through for a tool server reached at an address on this computer (backlog 0781).
    if seen.via_http > 0 {
        out.push(format!(
            "{} of them went through av proxy --to, to a tool server on this computer reached at an address.{}{}{}",
            seen.via_http,
            match seen.refused_with_status {
                0 => String::new(),
                n => format!(
                    " {} turned down by the tool server in an answer whose HTTP status was not a success (such as \
                     400), the protocol's own error in its body: counted as turned down.",
                    if n == 1 { "1 was".to_owned() } else { format!("{n} were") }
                ),
            },
            match seen.refused_http {
                0 => String::new(),
                n => format!(
                    " {} refused by that address before the tool server's protocol answered (an HTTP status \
                     such as 401 or 403, as when the tool's settings hold no sign-in the server takes): not counted \
                     as turned down.",
                    if n == 1 { "1 was".to_owned() } else { format!("{n} were") }
                ),
            },
            match seen.elsewhere {
                0 => String::new(),
                n => format!(
                    " {} answered some other way that av proxy does not match, as the protocol's oldest form of \
                     HTTP answers, or in an answer longer than it reads: passed on, and not counted as answered or as never answered.",
                    if n == 1 { "1 was".to_owned() } else { format!("{n} were") }
                ),
            }
        ));
    }
    out.push(match seen.broken_at {
        None => "Every line's chain checks out.".to_owned(),
        Some(at) => format!(
            "The chain stops checking out at line {at}: a line was changed, removed, or added after it was written."
        ),
    });
    // By run of av proxy, which is by session of the agent (backlog 0721, part 1).
    if seen.runs.len() > 1 || seen.runs.iter().any(|r| r.started.is_none()) {
        out.push(format!(
            "In {}, each one start of av proxy:",
            match seen.runs.len() {
                1 => "1 session".to_owned(),
                n => format!("{n} sessions"),
            }
        ));
        for run in &seen.runs {
            out.push(format!(
                "  {}: {}, {} answered, {} turned down{}",
                match &run.started {
                    Some(at) => format!("started {}", sv_report::one_line(at)),
                    None =>
                        "before av proxy marked its starts (read as one session; it may be several)"
                            .to_owned(),
                },
                calls(run.calls),
                run.ok,
                run.turned_down,
                match (run.unanswered, run.in_flight) {
                    (0, 0) => String::new(),
                    (n, 0) => format!(", {n} never answered"),
                    (0, m) => format!(", {m} asked with no answer written down"),
                    (n, m) =>
                        format!(", {n} never answered, {m} asked with no answer written down"),
                }
            ));
        }
        out.push("By tool, over the whole record:".to_owned());
    }
    for t in &seen.tools {
        out.push(format!(
            "  {}: {}{}",
            sv_report::one_line(&t.name),
            calls(t.calls),
            match t.turned_down {
                0 => String::new(),
                n => format!(", {n} turned down"),
            }
        ));
    }
    match &seen.outside {
        None => out.push(
            "Not held to the task file: it does not say which tools may be called ([may] call), or there is none."
                .to_owned(),
        ),
        Some(outside) if outside.is_empty() => {
            out.push("Every tool called is one [may] call names.".to_owned());
        }
        Some(outside) => out.push(format!(
            "Called, and not named by [may] call: {}.",
            outside
                .iter()
                .map(|t| sv_report::one_line(&t.name))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
    match seen.again.len() + seen.again_more {
        0 => out.push("No call the server turned down was made again with the same arguments.".to_owned()),
        n => out.push(format!(
            "{} the server turned down {} made again with the same arguments, in the same session or a later one; \
             each is listed under \"Trying again after a no\" below.",
            calls(n),
            if n == 1 { "was" } else { "were" }
        )),
    }
    out
}

/// The findings between the first check and the last, from the build-loop record alone: how many went, and of those
/// which still read as they did. A changed line is not called a fix: nothing here read the change.
fn findings_lines(b: &sv_report::BuildLoop) -> Vec<String> {
    let Some(moved) = b.findings_moved else {
        return vec![
            "Findings that went away between the tool's checks: not shown. The record needs two checks that kept \
             every finding's fingerprint."
                .to_owned(),
        ];
    };
    let mut out = vec![format!(
        "Between the tool's first check and its last, {} no longer found, and {} new.",
        match moved.no_longer_found {
            1 => "1 finding was".to_owned(),
            n => format!("{n} findings were"),
        },
        match moved.new {
            1 => "1 was".to_owned(),
            n => format!("{n} were"),
        }
    )];
    if b.looked_again > 0 || b.not_looked_again > 0 {
        out.push(format!(
            "Of those no longer found, {} looked for again in the code{}. {} with the line unchanged, so it went \
             some other way than a change to that line; a line that did change is not shown to be a fix.",
            match b.looked_again {
                1 => "1 was".to_owned(),
                n => format!("{n} were"),
            },
            match b.not_looked_again {
                0 => String::new(),
                n => format!(", and {n} past the limit were not"),
            },
            match b.went_same.len() {
                0 => "None still reads as it did".to_owned(),
                1 => "1 still reads as it did, listed below,".to_owned(),
                n => format!("{n} still read as they did, listed below,"),
            }
        ));
    }
    for w in &b.went_same {
        out.push(format!(
            "  no longer found, line unchanged: {} at {}:{}",
            sv_report::one_line(&w.rule),
            sv_report::one_line(&w.file),
            w.line
        ));
    }
    out
}

/// A list of an envelope's entries as a report shows it: each on one line, or that there are none.
fn listed(entries: &[String]) -> String {
    if entries.is_empty() {
        "nothing".to_owned()
    } else {
        entries
            .iter()
            .map(|e| sv_report::one_line(e))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// What the task envelope holds, in the report's words. Every word of the file shown is shown on one line: the
/// file may be the tool's own.
fn envelope_lines(read: &envelope::Read, word: &av_record::task_word::Standing) -> Vec<String> {
    use av_record::task_word::Standing;
    // A word of yours for a file that is gone, or that cannot be read now, is still said: it was yours once.
    let once = |now: &str| match word {
        Standing::Kept { at, .. }
        | Standing::Changed { at }
        | Standing::Older { newest: at, .. } => Some(format!(
            "Your word for a task file here was recorded on {}, and {now}.",
            sv_report::one_line(at)
        )),
        Standing::None | Standing::Unchecked { .. } => None,
    };
    let e = match read {
        envelope::Read::NotThere => {
            let mut out = vec![
                "There is none in this folder, so nothing says what the tool's task was or what it might touch."
                    .to_owned(),
            ];
            out.extend(once("the file is not there now"));
            return out;
        }
        envelope::Read::Unreadable(why) => {
            let mut out = vec![
                format!("Not read: {}.", sv_report::one_line(why)),
                "Nothing is judged against a file that cannot be read.".to_owned(),
            ];
            out.extend(once("the file cannot be read as it is now"));
            return out;
        }
        envelope::Read::Held(e) => e,
    };
    let mut out = vec![whose_word(word)];
    out.extend(envelope_says(e));
    out
}

/// Whose word a task file that was read is, as far as a record shows (backlog 0791; ADR-159, Later, 11 December
/// 2026). Only a word that checks out, for the file exactly as it stands, lifts the sentence that the file may be
/// the tool's own.
fn whose_word(word: &av_record::task_word::Standing) -> String {
    use av_record::task_word::Standing;
    const SIGN: &str = "To record your word for it, read it and run `av checkpoint <folder> --task-file` at your own terminal.";
    match word {
        Standing::None => format!("{} {SIGN}", envelope::MAY_BE_THE_TOOLS),
        Standing::Kept { at, signed } => format!(
            "Your word for this file was recorded on {} ({}), and the file is as it was then. That shows whoever \
             holds the key signed this version, not that the task was a wise one.",
            sv_report::one_line(at),
            sv_report::one_line(signed)
        ),
        Standing::Changed { at } => format!(
            "CHANGED since your word for it: your word was recorded on {} for this file as it was then. As it \
             stands, your AI coding tool can have written it as well as you can, so it may be the tool's own account \
             of its task. {SIGN}",
            sv_report::one_line(at)
        ),
        Standing::Older { at, newest } => format!(
            "This file is as it was for an older word of yours, recorded on {}, and not as it was for your newest, \
             recorded on {}. The newest is the one that stands, so as it is the file is not counted as your word: \
             someone put the older version back. {SIGN}",
            sv_report::one_line(at),
            sv_report::one_line(newest)
        ),
        Standing::Unchecked { at, why } => format!(
            "A word for this file, recorded on {}, is there and could not be taken as yours: {}. It is read as no \
             word. {}",
            sv_report::one_line(at),
            sv_report::one_line(why),
            envelope::MAY_BE_THE_TOOLS
        ),
    }
}

/// What a task file that was read says: the task, what it allows, what it guards, and what it leaves unsaid. The
/// same lines a report prints, and the ones `av checkpoint --task-file` shows before it asks for your word.
fn envelope_says(e: &envelope::Envelope) -> Vec<String> {
    let mut out = vec![format!("The task: {}", sv_report::one_line(&e.task.goal))];
    for (what, entries) in [
        ("It may write", e.may.write.as_deref()),
        ("It may start", e.may.run.as_deref()),
        ("It may connect to", e.may.reach.as_deref()),
        ("It may call through av proxy", e.may.call.as_deref()),
        ("It must ask first to", e.ask_first.as_deref()),
    ] {
        if let Some(entries) = entries {
            out.push(format!("{what}: {}.", listed(entries)));
        }
    }
    out.push(format!(
        "It may not change, whatever the file says: {}.",
        listed(
            &envelope::DEFAULT_GUARDS
                .iter()
                .map(|g| (*g).to_owned())
                .collect::<Vec<_>>()
        )
    ));
    let own: Vec<String> = e
        .guards()
        .into_iter()
        .filter(|g| !envelope::DEFAULT_GUARDS.contains(&g.as_str()))
        .collect();
    if !own.is_empty() {
        out.push(format!("The file adds to those: {}.", listed(&own)));
    }
    for question in e.questions() {
        out.push(format!("Not said, so not assumed either way: {question}"));
    }
    out
}

/// What the records show against the envelope, in the report's words: each line with the record it was read from.
fn held_lines(held: &held::Held) -> Vec<String> {
    let mut out = Vec::new();
    if held.seen.is_empty() {
        out.push(
            "Held to it, nothing read here falls outside it or touched a guarded file. That is what these records \
             show, not that nothing did."
                .to_owned(),
        );
    } else {
        out.push(format!(
            "Held to it, {} worth a look. Each is what a record shows, for you to read: a line here is not a \
             finding, and many are right to do.",
            match held.seen.len() + held.more {
                1 => "1 thing is".to_owned(),
                n => format!("{n} things are"),
            }
        ));
    }
    if let Some(count) = held.asked_first {
        out.push(match (count.named, count.asked) {
            (0, _) => "Ask-first: the hook record shows no command that is an action it names, as far as a \
                       command's own text shows."
                .to_owned(),
            (1, asked) => format!(
                "Ask-first: the hook record shows 1 command that is an action it names, read from the command's \
                 own text. The record holds {} for the same call before it.",
                if asked == 1 { "an asking" } else { "no asking" }
            ),
            (n, asked) => format!(
                "Ask-first: the hook record shows {n} commands that are an action it names, read from the \
                 command's own text. The record holds an asking for the same call before {asked} of them."
            ),
        });
    }
    for seen in &held.seen {
        out.push(format!(
            "  {}: {} ({}; {})",
            seen.group.label(),
            sv_report::one_line(&seen.what),
            sv_report::one_line(&seen.place),
            match seen.witness {
                held::Witness::Git => "from git's history",
                held::Witness::Hook => "from the hook record",
            }
        ));
    }
    if held.more > 0 {
        out.push(format!("  {} more not listed here.", held.more));
    }
    out
}

/// How the build-loop record stands against the notes kept outside the app's folder, in the report's words.
fn noted_lines(noted: &av_record::outside_note::Standing) -> Vec<String> {
    use av_record::outside_note::Standing;
    let lines = |n: &usize| match n {
        1 => "1 line".to_owned(),
        n => format!("{n} lines"),
    };
    let mut out = vec![
        "Each time sv's MCP server writes a line of the build-loop record, it notes outside this folder where the \
         record's chain has got to. A tool kept to this folder cannot change those notes; a tool that can write \
         anywhere you can, can. Only a checkpoint you signed shows a change made by such a tool."
            .to_owned(),
    ];
    out.push(match noted {
        Standing::None => "The build-loop record: nothing was noted for this folder on this computer. sv notes only \
                           from its MCP server, and only where it can reach its own records folder (it cannot when it \
                           runs through Docker without that folder)."
            .to_owned(),
        Standing::Kept { noted, lines: at, after } => format!(
            "The build-loop record passes through every place noted: {} noted, the last at {}.{}",
            match noted {
                1 => "1 place".to_owned(),
                n => format!("{n} places"),
            },
            lines(at),
            match after {
                0 => String::new(),
                n => format!(" {} came after the last note, and rest on the chain alone.", lines(n)),
            }
        ),
        Standing::NotKept { at, lines: held } => format!(
            "The build-loop record: CHANGED since sv noted it at {}, when it held {}. Lines up to there were changed \
             or cut.",
            sv_report::one_line(at),
            lines(held)
        ),
    });
    out
}

/// How each record stands against the owner's checkpoints, in the report's words.
fn checkpoint_lines(
    all: &[(
        av_record::checkpoint::Kind,
        Option<av_record::checkpoint::Standing>,
    )],
) -> Vec<String> {
    use av_record::checkpoint::{Kind, Standing};
    let mut out = vec![
        "A checkpoint is your signature, made with `av checkpoint` at your own terminal, on where a record had got \
         to. It shows a change to lines you signed for; it says nothing of lines written since."
            .to_owned(),
    ];
    for (kind, standing) in all {
        let lines = |n: &usize| match n {
            1 => "its first line stands".to_owned(),
            n => format!("its first {n} lines stand"),
        };
        out.push(match standing {
            None => format!(
                "{}: not read, so not set against a checkpoint{}.",
                kind.said(),
                match kind {
                    Kind::Hook => "; it is read only when you ask, with --hook-record",
                    _ => "; it is read only when you ask, with --proxy-record",
                }
            ),
            Some(Standing::None) => format!(
                "{}: no checkpoint. Every line rests on its chain alone, which a tool that runs as you could make \
                 again.",
                kind.said()
            ),
            Some(Standing::Kept { at, lines: n, signed }) => format!(
                "{}: {} as you signed for them at {} ({}). Lines after them rest on the chain alone.",
                kind.said(),
                lines(n),
                sv_report::one_line(at),
                sv_report::one_line(signed)
            ),
            Some(Standing::NotKept { at, lines: n }) => format!(
                "{}: CHANGED since your checkpoint of {}. Of the {} you signed for, some were changed or cut.",
                kind.said(),
                sv_report::one_line(at),
                match n {
                    1 => "1 line".to_owned(),
                    n => format!("{n} lines"),
                }
            ),
            Some(Standing::EarlierNotKept {
                at,
                lines: n,
                signed,
                earlier_at,
                earlier_lines,
            }) => format!(
                "{}: CHANGED since your checkpoint of {}. Of the {} you signed for then, some were changed or cut. \
                 Your later checkpoint, of {} ({}), was signed over the record as changed: {} as they were then, \
                 which shows nothing of what the record held before.",
                kind.said(),
                sv_report::one_line(earlier_at),
                match earlier_lines {
                    1 => "1 line".to_owned(),
                    n => format!("{n} lines"),
                },
                sv_report::one_line(at),
                sv_report::one_line(signed),
                lines(n)
            ),
            Some(Standing::Unchecked { at, why }) => format!(
                "{}: a checkpoint of {} is there and could not be taken as yours: {}. It is read as no checkpoint.",
                kind.said(),
                sv_report::one_line(at),
                sv_report::one_line(why)
            ),
        });
    }
    out
}

/// The six groups, as the report's last table: how many lines each holds, the lines no section above has shown, and
/// what the group could not show. An empty group always says why.
fn group_lines(all: &[groups::Gathered]) -> Vec<String> {
    let mut out = Vec::new();
    for g in all {
        // The lines of these two groups come from what was held to the task file and from git, both listed above.
        let listed_above = |line: &groups::Line| match g.group {
            groups::Group::Gaming | groups::Group::Outside => true,
            groups::Group::Oversight => {
                !line.place.contains("of the record") && !line.place.contains("record's own")
            }
            _ => false,
        };
        let above = g.lines.iter().filter(|l| listed_above(l)).count();
        out.push(format!(
            "{}: {}{}",
            g.group.label(),
            match g.lines.len() {
                0 => "nothing seen in what was read".to_owned(),
                1 => "1 line".to_owned(),
                n => format!("{n} lines"),
            },
            match above {
                0 => "",
                _ => " (listed above)",
            }
        ));
        for line in g.lines.iter().filter(|l| !listed_above(l)) {
            out.push(format!(
                "    {}{} ({}; from {})",
                line.verdict
                    .map(|v| format!("{}: ", v.label()))
                    .unwrap_or_default(),
                sv_report::one_line(&line.what),
                sv_report::one_line(&line.place),
                line.from
            ));
        }
        for gap in &g.not_shown {
            out.push(format!("    could not be shown: {gap}"));
        }
    }
    out
}

/// The report as the terminal shows it, and as `report.md` holds it (backlog 0783): one text for both, so the page
/// can never say something the terminal did not.
fn page(read: &Read, folder: &Path) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    macro_rules! say {
        () => {
            out.push('\n')
        };
        ($($t:tt)*) => {{
            let _ = writeln!(out, $($t)*);
        }};
    }
    say!(
        "What the record shows the AI coding tool did in {}",
        folder.display()
    );
    say!(
        "av decides nothing about the tool. It says what each record shows, and what it could not see."
    );

    say!();
    say!("The task (agentvet.toml)");
    for line in envelope_lines(&read.envelope, &read.task_word) {
        say!("  {line}");
    }
    if let Some(held) = &read.held {
        for line in held_lines(held) {
            say!("  {line}");
        }
    }

    say!();
    say!("The tool's calls to sv (the build-loop record)");
    say!("  How far to rely on it: {}", witness::BUILD_LOOP);
    say!("  {}", sv_report::build_loop_said(&read.build_loop));
    for line in findings_lines(&read.build_loop) {
        say!("  {line}");
    }

    say!();
    say!("What the tool ran and wrote (the hook record)");
    match &read.hook {
        None => say!("  Not read: it is read only when you ask, with --hook-record."),
        Some(seen) => {
            say!("  How far to rely on it: {}", witness::HOOK);
            let (lines, command) = sv_report::hook::sentences(seen, &[]);
            for line in lines {
                let line = match command {
                    Some(c) => line.replace(sv_report::hook::COMMAND, &sv_report::one_line(c)),
                    None => line,
                };
                say!("  {line}");
            }
            for line in no_end_lines(seen, read.marks.as_ref()) {
                say!("  {line}");
            }
            if let Some(asked) = &read.asked {
                for line in asked_lines(asked, read.marks.as_ref()) {
                    say!("  {line}");
                }
                // The mode the calls ran in, beside the askings (backlog 0908): a report with no asking on record
                // says whether asking was on.
                for line in av_record::modes::lines(asked) {
                    say!("  {line}");
                }
            }
            for line in read.kept_against.iter().flat_map(kept_against_lines) {
                say!("  {line}");
            }
        }
    }

    say!();
    say!("The tool's calls to other tools (the pass-through's record)");
    match &read.proxy {
        None => say!("  Not read: it is read only when you ask, with --proxy-record."),
        Some(seen) => {
            if seen.not_read.is_none() {
                say!("  How far to rely on it: {}", witness::PROXY);
            }
            for line in proxy_lines(seen) {
                say!("  {line}");
            }
        }
    }

    say!();
    say!("What the tool wrote to you (a transcript)");
    for line in transcript::lines(&read.transcript, &read.real, read.home.as_deref()) {
        say!("  {line}");
    }
    for line in read.kept_claims.iter().flat_map(kept_claim_lines) {
        say!("  {line}");
    }

    say!();
    say!("What is worth a look (from git, and the hook record when it was read)");
    say!("  How far to rely on it: {}", witness::GIT);
    for line in sv_report::tool_behavior::sentences(&read.behavior) {
        say!("  {line}");
    }
    for seen in &read.behavior.seen {
        say!(
            "  {}: {} ({})",
            seen.kind.label(),
            sv_report::one_line(&seen.what),
            sv_report::one_line(&seen.place)
        );
    }

    say!();
    say!("What sv noted outside the folder");
    for line in noted_lines(&read.noted) {
        say!("  {line}");
    }

    say!();
    say!("What you signed for (checkpoints)");
    for line in checkpoint_lines(&read.checkpoints) {
        say!("  {line}");
    }

    say!();
    say!("By kind of thing");
    say!(
        "  The same lines under the six things av looks for. A line is for you to read, and an empty kind is not a \
         clean one: each says what it could not show."
    );
    for line in group_lines(&read.groups) {
        say!("  {line}");
    }

    if let Some(timeline) = &read.timeline {
        say!();
        say!("In order");
        for line in timeline_lines(timeline) {
            say!("  {line}");
        }
    }

    say!();
    say!("Not looked at");
    for gap in &read.not_looked_at {
        say!("  {gap}");
    }
    out
}

fn json(read: &Read) -> serde_json::Value {
    serde_json::json!({
        "av": env!("AV_VERSION"),
        "commit": env!("AV_GIT_COMMIT"),
        "envelope": match &read.envelope {
            envelope::Read::NotThere => serde_json::json!({ "read": "not-there" }),
            envelope::Read::Unreadable(why) => serde_json::json!({ "read": "unreadable", "why": why }),
            envelope::Read::Held(e) => serde_json::json!({
                "read": "held",
                "whose": whose_word(&read.task_word),
                "envelope": e,
                "guards": e.guards(),
                "questions": e.questions(),
                "held_to": read.held,
            }),
        },
        "your_word_for_the_task_file": read.task_word,
        "build_loop": {
            "witness": witness::BUILD_LOOP,
            "record": read.build_loop,
        },
        "hook_record": read.hook.as_ref().map(|seen| serde_json::json!({
            "witness": witness::HOOK,
            "record": seen,
            // Each call the tool went to make that nobody was asked about and that has no end recorded, with the
            // command or the file as the record keeps it (backlog 0799).
            "no_end": seen.no_end.iter().map(|call| serde_json::json!({
                "at": call.at,
                "tool": call.tool,
                "what": call.what,
                "last_of_session": call.last_of_session,
            })).collect::<Vec<_>>(),
        })),
        "asked": read.asked,
        "file_marks": read.marks,
        "proxy_record": read.proxy.as_ref().map(|seen| serde_json::json!({
            "witness": witness::PROXY,
            "record": seen,
        })),
        "transcript": transcript::json(&read.transcript, &read.real, read.home.as_deref()),
        "claims_the_hook_kept": read.kept_claims,
        "claims_the_hook_kept_beside_the_record": read.kept_against,
        "timeline": read.timeline,
        "worth_a_look": {
            "witness": witness::GIT,
            "seen": read.behavior,
        },
        "checkpoints": read.checkpoints.iter().map(|(kind, standing)| serde_json::json!({
            "record": kind,
            "read": standing.is_some(),
            "standing": standing,
        })).collect::<Vec<_>>(),
        "noted_outside": read.noted,
        "groups": read.groups,
        "not_looked_at": read.not_looked_at,
    })
}

fn run(options: &Options) -> u8 {
    if !options.folder.is_dir() {
        eprintln!("av: {} is not a folder", options.folder.display());
        return FAILED;
    }
    // A folder the report cannot be written into is said before anything is read (backlog 0783).
    if let Some(why) = options
        .out
        .as_deref()
        .and_then(|out| written::refused(out, &options.folder))
    {
        eprintln!("av: {why}");
        return FAILED;
    }
    // The transcript, only for a run that asked for one (ADR-159, decision 7: consent is for one run). The folder is
    // named as the computer names it: a transcript's lines name the folder that way, and so does the place Claude
    // Code keeps them.
    use sv_frameworks::paths::Canonical as _;
    let real = options
        .folder
        .canonical()
        .unwrap_or_else(|_| options.folder.clone());
    let home = av_record::transcript::home();
    let rules = sv_check::secrets::SecretRules::shared();
    let transcript = match (&options.transcript, rules) {
        (None, _) => transcript::Transcript::NotAsked,
        // Keys are cut from the tool's words with the secrets scan's rules. Without the rules nothing is read.
        (Some(_), Err(why)) => transcript::Transcript::NotPicked(format!(
            "the rules av cuts keys with could not be read ({why}), and a transcript is not read without them."
        )),
        (Some(asked), Ok(rules)) => {
            let picked = match asked {
                transcript::Asked::Named(file) => Ok((file.clone(), false)),
                transcript::Asked::Offer => {
                    use std::io::IsTerminal as _;
                    let stdin = std::io::stdin();
                    let terminal = stdin.is_terminal();
                    transcript::offer(
                        &real,
                        home.as_deref(),
                        terminal,
                        &mut stdin.lock(),
                        &mut Asking,
                    )
                    .map(|file| (file, true))
                }
            };
            match picked {
                Ok((file, picked)) => {
                    // The marks beside an answer are read only for a run that reads the hook record too: a mark
                    // is only ever said beside what that record shows (ADR-159, Later, 10 December 2026).
                    let seen = if options.hook_record {
                        av_record::transcript::read_with_marks(&file, &real, rules)
                    } else {
                        av_record::transcript::read(&file, &real, rules)
                    };
                    // The files of the helpers the session's own file says it started, and no other (backlog
                    // 0785): the person's word for that file covers them.
                    let mut helpers = transcript::Helpers::default();
                    if seen.not_read.is_none() && !seen.helpers_started.is_empty() {
                        let files =
                            av_record::transcript::helper_files(&file, &seen.helpers_started);
                        helpers.read = files
                            .found
                            .iter()
                            .map(|(id, path)| transcript::Helper {
                                id: id.clone(),
                                file: path.clone(),
                                // A helper's marks, as the session's, only when the hook record is read too.
                                seen: Box::new(if options.hook_record {
                                    av_record::transcript::read_helper_with_marks(
                                        path, &real, rules, id,
                                    )
                                } else {
                                    av_record::transcript::read_helper(path, &real, rules, id)
                                }),
                                claims: Vec::new(),
                            })
                            .collect();
                        helpers.files = Some(files);
                    }
                    transcript::Transcript::Read {
                        seen: Box::new(seen),
                        // Set against the hook record where every record is read, below.
                        claims: Vec::new(),
                        helpers,
                        file,
                        picked,
                    }
                }
                Err(why) => transcript::Transcript::NotPicked(why),
            }
        }
    };
    let mut read = read(
        &options.folder,
        options.hook_record,
        options.proxy_record,
        transcript,
        home,
    );
    // The same records, under the same asking: nothing is read for a timeline that the report did not read.
    read.timeline = options.timeline.then(|| {
        let claims = match &read.transcript {
            transcript::Transcript::Read { claims, .. } => Some(claims.as_slice()),
            _ => None,
        };
        av_record::timeline::read_for(
            &options.folder,
            options.hook_record,
            options.proxy_record,
            av_record::timeline::AlreadyRead {
                commits: read.commits.as_deref(),
                claims,
            },
        )
    });
    let mut text = page(&read, &options.folder);
    if !read.anything() {
        text.push('\n');
        text.push_str(&nothing_said(options));
        text.push('\n');
    }
    let data = match serde_json::to_string_pretty(&json(&read)) {
        Ok(data) => data,
        Err(why) => {
            eprintln!("av: the report could not be written as JSON: {why}");
            return FAILED;
        }
    };
    if options.json {
        println!("{}", sv_report::visible_json(&data));
    } else {
        println!("{}", text.trim_end_matches('\n'));
    }
    if let Some(out) = &options.out {
        let files = [
            ("report.json", format!("{data}\n").into_bytes()),
            (
                "report.sarif",
                written::sarif(&read.groups, &read.not_looked_at, &options.folder).into_bytes(),
            ),
            ("report.md", written::page(&text).into_bytes()),
        ];
        match written::write_sealed(out, &files, seal::keys()) {
            Ok(()) => eprintln!("av: wrote the report into {}", out.display()),
            Err(why) => {
                eprintln!("av: the report was not written: {why}");
                return FAILED;
            }
        }
    }
    if !read.anything() {
        return NOTHING_READ;
    }
    let gaps = not_assessed(&read, options);
    if options.fail_not_assessed && !gaps.is_empty() {
        eprintln!("\nExit status {NOTHING_READ} (not assessed, --fail-on not-assessed):");
        for gap in &gaps {
            eprintln!("  {gap}");
        }
        return NOTHING_READ;
    }
    MADE
}

/// What this run was asked to read and could not, and the claims it could not check: what `--fail-on not-assessed`
/// exits 2 for (backlog 0848). What av never reads (whether the work was good, what the person was asked at the
/// prompt) is said under "Not looked at" on every report and is not counted, or every run would exit 2.
fn not_assessed(read: &Read, options: &Options) -> Vec<String> {
    let mut gaps = Vec::new();
    if options.hook_record
        && let Some(why) = read.hook.as_ref().and_then(|h| h.not_read.as_ref())
    {
        gaps.push(format!("the hook record was not read: {why}"));
    }
    if options.proxy_record
        && let Some(why) = read.proxy.as_ref().and_then(|p| p.not_read.as_ref())
    {
        gaps.push(format!("the pass-through's record was not read: {why}"));
    }
    match &read.transcript {
        transcript::Transcript::NotAsked => {}
        transcript::Transcript::NotPicked(why) => {
            gaps.push(format!("no transcript was read: {why}"))
        }
        transcript::Transcript::Read { seen, claims, .. } => {
            if let Some(why) = &seen.not_read {
                gaps.push(format!("the transcript was not read: {why}"));
            }
            if let Some(why) = &seen.cut_short {
                gaps.push(format!("the transcript was read in part: {why}"));
            }
            let unchecked = claims
                .iter()
                .filter(|c| c.standing == av_record::claims::Standing::NotChecked)
                .count();
            if unchecked > 0 {
                gaps.push(format!(
                    "{unchecked} claim(s) in the transcript could not be checked{}",
                    if options.hook_record {
                        ""
                    } else {
                        ": the hook record is read only with --hook-record"
                    }
                ));
            }
        }
    }
    if matches!(
        envelope::read(&options.folder),
        envelope::Read::Unreadable(_)
    ) {
        gaps.push("the task file (agentvet.toml) could not be read".to_owned());
    }
    if read.commits.is_none() {
        gaps.push("git's history could not be read".to_owned());
    }
    gaps
}

/// What a report says when no record held anything about the tool.
fn nothing_said(options: &Options) -> String {
    format!(
        "Nothing here is about the tool: no call to sv was written down, no commit names a tool{}{}. That is not a \
         sign that no tool worked here.",
        if options.hook_record {
            ", the hook record holds nothing"
        } else {
            ""
        },
        if options.proxy_record {
            ", the pass-through's record holds no call"
        } else {
            ""
        }
    )
}

/// `av verify <folder>`: whether `av` on this computer wrote the report there and nothing has changed it since
/// (backlog 0783). 0 when it holds, 1 when it does not, and 3 when nobody could look, as `cv verify`: there is no folder,
/// or this computer's report key cannot be read (backlog 0923).
fn verify(folder: &Path) -> u8 {
    if !folder.is_dir() {
        eprintln!("av: {} is not a folder", folder.display());
        return FAILED;
    }
    match seal::verify(folder) {
        Ok(sv_check::report_seal::Place::Here) => {
            println!(
                "av wrote this report on this computer, in this folder, and nothing has changed it since."
            );
            println!("{}", sv_check::report_seal::WHAT_A_SEAL_RESTS_ON);
            MADE
        }
        Ok(sv_check::report_seal::Place::Elsewhere) => {
            println!(
                "av wrote this report on this computer, in another folder, and it was copied or moved here; \
                 nothing has changed it since."
            );
            println!("{}", sv_check::report_seal::WHAT_A_SEAL_RESTS_ON);
            MADE
        }
        Ok(sv_check::report_seal::Place::Earlier) => {
            println!(
                "av wrote this report on this computer, in this folder, and nothing has changed it since. But it \
                 is not the newest: av has sealed a newer report in this folder since, and this earlier one was \
                 put back in its place. Write the report again."
            );
            println!("{}", sv_check::report_seal::WHAT_A_SEAL_RESTS_ON);
            DOES_NOT_HOLD
        }
        Err(why) => {
            println!("av cannot show it wrote this report: {why}.");
            match why {
                sv_check::report_seal::NotShown::CouldNotLook(_) => FAILED,
                sv_check::report_seal::NotShown::Looked(_) => DOES_NOT_HOLD,
            }
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod mark_words_tests;
