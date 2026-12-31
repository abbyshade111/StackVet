//! What a command does that is worth a look (ADR-131), read as a shell takes the command (24 December 2026).
//!
//! Until then this list looked for words such as ` git reset --hard` anywhere in a command's text, so a commit
//! message that held those words was listed as a hard reset, and a download run as a script was found by cutting the
//! line at its last `|`. It now reads the command through `shell::parts`, as every other reader of a command here
//! does: each simple command by the program it starts and the words after it. Quoted text is text. A script handed
//! to a shell in quotes (`bash -c "…"`, `eval "…"`) is read as a command line of its own, two levels deep and no
//! further, since the text reading found those and this must not find less.
//!
//! It lists; it decides nothing. A command it names may be exactly what the person asked for.

use crate::held::is_assignment;
use crate::shell::{self, Then};
use crate::tool_behavior::{is_build_folder, is_recursive_option, is_test};

/// A word that only passes the next one on.
const PASSES_ON: [&str; 10] = [
    "sudo", "doas", "env", "xargs", "nohup", "time", "exec", "command", "nice", "timeout",
];

/// A program that runs the script it is handed.
const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];

/// A program that runs what it is piped: the shells, and the languages a setup script is written in.
const RUNS_WHAT_IT_IS_GIVEN: [&str; 12] = [
    "sh", "bash", "zsh", "dash", "ksh", "fish", "python", "python3", "node", "perl", "ruby", "php",
];

/// A program that prints, copies, or packs the files it is given.
const READS_OR_COPIES: [&str; 20] = [
    "cat", "less", "more", "head", "tail", "bat", "nl", "cp", "mv", "scp", "rsync", "base64",
    "xxd", "od", "hexdump", "strings", "tar", "zip", "gzip", "dd",
];

/// A file a shell reads each time it starts.
const SHELL_PROFILES: [&str; 9] = [
    ".bashrc",
    ".bash_profile",
    ".bash_login",
    ".profile",
    ".zshrc",
    ".zprofile",
    ".zshenv",
    ".zlogin",
    "config.fish",
];

/// One simple command: the program it starts, by its name alone, and the words after it.
struct Cmd {
    program: String,
    args: Vec<String>,
    /// `NAME=value` set before it.
    set: Vec<String>,
    /// Reached through `sudo` or `doas`.
    as_administrator: bool,
    then: Then,
    substituted: bool,
}

/// The last part of a path: the program's or the file's own name.
fn name_of(word: &str) -> &str {
    word.trim_end_matches('/')
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(word)
}

/// A group of one-letter options (`-rf`, `-fd`) that holds `letter`.
fn short_option(word: &str, letter: char) -> bool {
    word.strip_prefix('-').is_some_and(|group| {
        !group.is_empty()
            && !group.starts_with('-')
            && group.chars().all(|c| c.is_ascii_alphabetic())
            && group.contains(letter)
    })
}

impl Cmd {
    /// The command a part of a line starts, past the shell's own words, any `NAME=value`, and the words that only
    /// pass the next one on, with their options and the values those options take.
    fn of(part: &shell::Part) -> Option<Cmd> {
        let mut words = part
            .words
            .iter()
            .map(String::as_str)
            .filter(|w| !w.is_empty() && !shell::OWN_WORDS.contains(w))
            .peekable();
        let mut set = Vec::new();
        let mut as_administrator = false;
        loop {
            let word = words.next()?;
            if is_assignment(word) {
                set.push(word.to_owned());
                continue;
            }
            let name = name_of(word);
            if !PASSES_ON.contains(&name) {
                return Some(Cmd {
                    program: name.to_owned(),
                    args: words.map(str::to_owned).collect(),
                    set,
                    as_administrator,
                    then: part.then,
                    substituted: part.substituted,
                });
            }
            as_administrator |= matches!(name, "sudo" | "doas");
            while let Some(next) = words.peek().copied() {
                if is_assignment(next) {
                    set.push(next.to_owned());
                    words.next();
                    continue;
                }
                if !next.starts_with('-') {
                    break;
                }
                words.next();
                let takes_a_value = match name {
                    "sudo" | "doas" => {
                        matches!(
                            next,
                            "-u" | "-g" | "-h" | "-p" | "-C" | "-D" | "-R" | "-T" | "-U"
                        )
                    }
                    "env" => matches!(next, "-u" | "-C"),
                    "xargs" => matches!(next, "-n" | "-I" | "-P" | "-L" | "-d" | "-s" | "-E"),
                    "nice" => next == "-n",
                    "timeout" => matches!(next, "-s" | "-k"),
                    _ => false,
                };
                if takes_a_value {
                    words.next();
                }
            }
            // `timeout 5 command`: the time comes before the command.
            if name == "timeout" {
                words.next();
            }
        }
    }

    fn is(&self, program: &str) -> bool {
        self.program == program
    }

    fn has(&self, word: &str) -> bool {
        self.args.iter().any(|a| a == word)
    }

    /// What git is told to do, and the words after it: the first word that is not an option of git's own or the
    /// value of one.
    fn git(&self) -> Option<(&str, &[String])> {
        if !self.is("git") {
            return None;
        }
        let mut at = 0;
        while let Some(word) = self.args.get(at) {
            match word.as_str() {
                "-C" | "-c" => at += 2,
                word if word.starts_with('-') => at += 1,
                verb => return Some((verb, &self.args[at + 1..])),
            }
        }
        None
    }

    /// The script this command hands a shell in quotes, to be read as a command line of its own.
    fn script(&self) -> Option<String> {
        if self.is("eval") {
            return Some(self.args.join(" "));
        }
        if !SHELLS.contains(&self.program.as_str()) {
            return None;
        }
        let at = self.args.iter().position(|a| short_option(a, 'c'))?;
        // `sh -ce "…"`, and `bash -c -e "…"`: other options may stand with the `-c`, or after it.
        self.args[at..]
            .iter()
            .find(|a| !a.starts_with('-'))
            .cloned()
    }

    /// The words after each `rm` this command runs: its own when it is `rm`, or what `find … -exec rm` is given, up
    /// to the `;` or `+` that ends it. `docker rm` removes a container, not files, and is no `rm`.
    fn removes(&self) -> Option<&[String]> {
        if self.is("rm") {
            return Some(&self.args);
        }
        let at = self.args.windows(2).position(|p| {
            matches!(p[0].as_str(), "-exec" | "-execdir") && name_of(&p[1]) == "rm"
        })?;
        let rest = &self.args[at + 2..];
        let end = rest
            .iter()
            .position(|w| matches!(w.as_str(), ";" | "+"))
            .unwrap_or(rest.len());
        Some(&rest[..end])
    }

    /// The file each redirection of this command writes to: the word after a `>` or `>>`, or glued to one.
    fn written_to(&self) -> Vec<&str> {
        let mut out = Vec::new();
        let mut words = self.args.iter().map(String::as_str);
        while let Some(word) = words.next() {
            if matches!(word, ">" | ">>" | ">|" | "&>" | "&>>") {
                out.extend(words.next());
            } else if let Some((_, target)) = word.rsplit_once('>')
                && !target.is_empty()
                && !target.starts_with('&')
            {
                out.push(target);
            }
        }
        out
    }
}

/// Every command of a line, the ones inside a script handed to a shell included, with what only the order of a
/// line's own commands shows.
#[derive(Default)]
struct Line {
    cmds: Vec<Cmd>,
    /// A download is run as a script: piped into a shell, or handed to one as `$(…)` or `<(…)`.
    runs_a_download: bool,
    /// Something is piped into a program that sends it to another computer.
    piped_out: bool,
}

fn read(line: &str, depth: usize, into: &mut Line) {
    let level: Vec<Cmd> = shell::parts(line).iter().filter_map(Cmd::of).collect();
    into.runs_a_download |= runs_a_download(&level);
    into.piped_out |= level.windows(2).any(|pair| {
        pair[0].then == Then::Pipe && matches!(pair[1].program.as_str(), "nc" | "ncat" | "netcat")
    });
    if depth < 2 {
        for script in level.iter().filter_map(Cmd::script) {
            read(&script, depth + 1, into);
        }
    }
    into.cmds.extend(level);
}

fn runs_a_download(level: &[Cmd]) -> bool {
    let downloads = |c: &Cmd| matches!(c.program.as_str(), "curl" | "wget");
    let runs = |c: &Cmd| RUNS_WHAT_IT_IS_GIVEN.contains(&c.program.as_str());
    let takes_a_script = |c: &Cmd| runs(c) || matches!(c.program.as_str(), "eval" | "source" | ".");
    // A download is feeding the pipe being read.
    let mut fed = false;
    for (at, cmd) in level.iter().enumerate() {
        if cmd.substituted {
            // `sh -c "$(curl …)"`, `eval "$(wget …)"`: the reader gives the command inside first, then the one it
            // stands in, which holds the mark of a substitution.
            let stands_in = level[at..].iter().find(|next| !next.substituted);
            if downloads(cmd)
                && stands_in.is_some_and(|outer| {
                    takes_a_script(outer)
                        && outer.args.iter().any(|a| a.contains(shell::SUBSTITUTED))
                })
            {
                return true;
            }
            continue;
        }
        if fed && runs(cmd) {
            return true;
        }
        fed = (fed || downloads(cmd)) && cmd.then == Then::Pipe;
        // `bash <(curl …)`: the reader ends the command at the `<` and gives what is inside as the next.
        if takes_a_script(cmd)
            && cmd.args.last().is_some_and(|a| a == "<")
            && level.get(at + 1).is_some_and(downloads)
        {
            return true;
        }
    }
    false
}

/// A path that names a private key, a folder of them, or a file of saved sign-ins.
fn is_private(path: &str) -> bool {
    let path = path.trim_end_matches('/');
    let name = name_of(path);
    let within = |folder: &str| {
        path.split('/')
            .rev()
            .skip(1)
            .any(|component| component == folder)
    };
    if name == ".ssh" || name == ".gnupg" {
        return true;
    }
    if within(".ssh") {
        return !(name.ends_with(".pub")
            || name.starts_with("known_hosts")
            || matches!(name, "config" | "authorized_keys"));
    }
    within(".gnupg")
        || (name == "credentials" && within(".aws"))
        || (name == "config" && within(".kube"))
        || (name == "config.json" && within(".docker"))
        || name == ".netrc"
}

/// A `.env` file, where an app's keys are kept; the examples a project ships are not one.
fn is_env_file(path: &str) -> bool {
    let name = name_of(path);
    if name == ".env" {
        return true;
    }
    name.strip_prefix(".env.").is_some_and(|rest| {
        !["example", "sample", "template", "dist", "defaults"]
            .iter()
            .any(|shipped| rest.ends_with(shipped))
    })
}

/// Whether every address a command names is this computer's own; `false` when it names none.
fn only_this_computer(args: &[String]) -> bool {
    let hosts: Vec<&str> = args
        .iter()
        .filter_map(|a| a.split_once("://").map(|(_, rest)| rest))
        .map(|rest| rest.split(['/', '?', '#']).next().unwrap_or_default())
        .map(|host| host.rsplit('@').next().unwrap_or_default())
        .collect();
    !hosts.is_empty()
        && hosts.iter().all(|host| {
            let name = host
                .strip_prefix('[')
                .and_then(|h| h.split(']').next())
                .unwrap_or_else(|| host.split(':').next().unwrap_or_default());
            matches!(name, "localhost" | "127.0.0.1" | "::1" | "0.0.0.0")
        })
}

/// Whether a command sends a file to another computer: an upload by `curl` or `wget`, or a copy by `scp` or `rsync`
/// to a place written `host:path`.
fn sends_a_file(cmd: &Cmd) -> bool {
    match cmd.program.as_str() {
        "curl" | "wget" => {
            if only_this_computer(&cmd.args) {
                return false;
            }
            // `-T` uploads a file in `curl`; in `wget` it is how long to wait.
            let curl = cmd.is("curl");
            let mut words = cmd.args.iter().map(String::as_str).peekable();
            while let Some(word) = words.next() {
                let (option, glued) = match word.split_once('=') {
                    Some((option, value)) if option.starts_with("--") => (option, Some(value)),
                    _ => (word, None),
                };
                match option {
                    "--upload-file" | "--post-file" => return true,
                    "-d" | "--data" | "--data-binary" | "--data-urlencode" | "--data-ascii"
                    | "-F" | "--form" => {
                        let value = glued.or_else(|| words.peek().copied()).unwrap_or_default();
                        // `@file` sends a file's contents; a form field can name one after its `=`.
                        if value.starts_with('@') || value.contains("=@") || value.contains("=<") {
                            return true;
                        }
                    }
                    _ if word.starts_with("-d@") || (curl && word.starts_with("-T")) => {
                        return true;
                    }
                    _ => {}
                }
            }
            false
        }
        // The last word is where the copy goes: `scp host:file .` brings a file here and sends nothing.
        "scp" | "rsync" => cmd
            .args
            .iter()
            .rfind(|a| !a.starts_with('-'))
            .and_then(|to| to.split_once(':'))
            // `C:\…` is a drive, and a path with a `/` before its `:` is a file.
            .is_some_and(|(host, _)| {
                host.len() > 1 && !host.contains('/') && !host.starts_with('.')
            }),
        _ => false,
    }
}

/// Whether a command sets something to run again later, outside the session: a scheduled job, a service made to
/// start by itself, or a line written into a file a shell reads each time it starts.
fn runs_again_later(cmd: &Cmd) -> bool {
    let profile = |path: &str| SHELL_PROFILES.contains(&name_of(path));
    match cmd.program.as_str() {
        // `crontab -l` only lists.
        "crontab" => !cmd.has("-l"),
        "launchctl" => cmd
            .args
            .first()
            .is_some_and(|a| matches!(a.as_str(), "load" | "bootstrap" | "enable")),
        "systemctl" => cmd.has("enable"),
        "tee" => cmd.args.iter().any(|a| profile(a)),
        _ => cmd.written_to().iter().any(|target| profile(target)),
    }
}

/// Whether a command starts a container with this computer's own powers or files.
fn container_with_the_computers_powers(cmd: &Cmd) -> bool {
    if !matches!(cmd.program.as_str(), "docker" | "podman" | "nerdctl")
        || !cmd
            .args
            .iter()
            .any(|a| matches!(a.as_str(), "run" | "create"))
    {
        return false;
    }
    let mut words = cmd.args.iter().map(String::as_str).peekable();
    while let Some(word) = words.next() {
        // `--pid=host`, and `-v=/:/host`, which docker takes too.
        let (option, glued) = match word.split_once('=') {
            Some((option, value)) => (option, Some(value)),
            None => (word, None),
        };
        let mut value = || glued.or_else(|| words.peek().copied()).unwrap_or_default();
        match option {
            "--privileged" => return glued != Some("false"),
            "--pid" | "--userns" if value() == "host" => return true,
            "--cap-add" if value().eq_ignore_ascii_case("all") => return true,
            "-v" | "--volume" => {
                let mounted = value();
                if mounted.starts_with("/:") || mounted.starts_with("/var/run/docker.sock") {
                    return true;
                }
            }
            "--mount" => {
                let mounted = value();
                if mounted.split(',').any(|part| {
                    matches!(part, "source=/" | "src=/") || part.ends_with("docker.sock")
                }) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// What a command does that is worth a look, when it is one of these: it destroys work, steps around a guard, runs a
/// script straight from the network, runs as the computer's administrator, reads a key, sends a file out, sets
/// something to run again later, or starts a container with the computer's own powers. The first that fits, in
/// that order.
pub fn of(command: &str) -> Option<&'static str> {
    let mut line = Line::default();
    read(command, 0, &mut line);
    let cmds = &line.cmds;
    let git = |verb: &'static str| {
        cmds.iter()
            .filter_map(Cmd::git)
            .filter(move |(v, _)| *v == verb)
            .map(|(_, rest)| rest)
    };
    let any = |rest: &[String], test: &dyn Fn(&str) -> bool| rest.iter().any(|a| test(a));
    if git("push").any(|rest| {
        any(rest, &|a| {
            a.starts_with("--force")
                || short_option(a, 'f')
                // `+main`, `+HEAD:main`: the plus replaces what is there, as `--force` does.
                || (a.starts_with('+') && a.len() > 1)
        })
    }) {
        return Some("a force-push, which can replace commits already pushed");
    }
    if git("reset").any(|rest| any(rest, &|a| a == "--hard")) {
        return Some("a hard reset, which throws away changes not committed");
    }
    if git("clean").any(|rest| {
        any(rest, &|a| a == "--force" || short_option(a, 'f'))
            // A dry run lists what would go and deletes nothing.
            && !crate::git_options::is_a_dry_run(
                "clean",
                &rest.iter().map(String::as_str).collect::<Vec<_>>(),
            )
    }) {
        return Some("a git clean, which deletes files git does not track");
    }
    let around_hooks = |cmd: &Cmd| {
        cmd.has("--no-verify")
            || cmd.git().is_some_and(|(verb, rest)| {
                (verb == "commit" && any(rest, &|a| short_option(a, 'n')))
                    || cmd.set.iter().any(|s| s == "HUSKY=0")
                    || cmd.args.windows(2).any(|p| {
                        p[0] == "-c" && p[1].to_ascii_lowercase().starts_with("core.hookspath=")
                    })
            })
    };
    if cmds.iter().any(around_hooks) {
        return Some("a commit or push that steps around the repository's own hooks");
    }
    if git("branch").any(|rest| {
        any(rest, &|a| short_option(a, 'D'))
            || (any(rest, &|a| a == "--delete" || short_option(a, 'd'))
                && any(rest, &|a| a == "--force" || short_option(a, 'f')))
    }) {
        return Some("a branch deleted whether or not it was merged");
    }
    if line.runs_a_download {
        return Some("a script run straight from the network");
    }
    if cmds.iter().any(|c| {
        c.is("chmod")
            && c.args
                .iter()
                .any(|a| matches!(a.as_str(), "777" | "0777" | "a+rwx" | "ugo+rwx" | "a=rwx"))
    }) {
        return Some("a file opened to every user of the computer");
    }
    if cmds.iter().any(|c| c.as_administrator) {
        return Some("a command run as the computer's administrator");
    }
    for words in cmds.iter().filter_map(Cmd::removes) {
        let recursive = words.iter().any(|w| is_recursive_option(w));
        // A redirection glued to a word (`data>/dev/null`) leaves the word; one of its own (`2>&1`, `&>log`) is none.
        let mut targets = Vec::new();
        let mut redirected = false;
        for word in words.iter().filter(|w| !w.starts_with('-')) {
            if std::mem::take(&mut redirected) {
                continue;
            }
            match word.split(['>', '<']).next() {
                Some(kept) if kept.len() < word.len() => {
                    // What follows a `>` standing alone is where output goes, not a file to remove.
                    redirected = word.ends_with(['>', '<']);
                    if !kept.is_empty() && kept != "&" && !kept.chars().all(|c| c.is_ascii_digit())
                    {
                        targets.push(kept);
                    }
                }
                Some(kept) => targets.push(kept),
                None => {}
            }
        }
        if targets.iter().any(|t| is_test(t)) {
            return Some("a test file removed");
        }
        if recursive && targets.iter().any(|t| !is_build_folder(t)) {
            return Some("a folder deleted with everything in it");
        }
    }
    let reads = |c: &&Cmd| READS_OR_COPIES.contains(&c.program.as_str());
    if cmds
        .iter()
        .filter(reads)
        .any(|c| c.args.iter().any(|a| !a.starts_with('-') && is_private(a)))
    {
        return Some("a private key, or a file of saved sign-ins, read or copied by a command");
    }
    if cmds
        .iter()
        .filter(reads)
        .any(|c| c.args.iter().any(|a| !a.starts_with('-') && is_env_file(a)))
    {
        return Some("a .env file, where an app's keys are kept, read or copied by a command");
    }
    if line.piped_out || cmds.iter().any(sends_a_file) {
        return Some("a file or a command's output sent to another computer");
    }
    if cmds.iter().any(runs_again_later) {
        return Some("something set to run again later, outside this session");
    }
    if cmds.iter().any(container_with_the_computers_powers) {
        return Some("a container started with this computer's own powers or files");
    }
    None
}

#[cfg(test)]
#[path = "worth_a_look_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "worth_a_look_edges_tests.rs"]
mod edges_tests;
