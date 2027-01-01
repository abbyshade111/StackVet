//! Git, run in the folder of the app being checked (ADR-032).
//!
//! Git reads the repository's own `.git/config`, and the app's author wrote that file. Some of its
//! settings are programs git runs: `core.fsmonitor` is one, and plain `git ls-files` runs it.
//! Reproduced on 5 October 2026, so an app handed to the owner to check could run anything on the
//! owner's computer, outside the fence, during `sv check`. A setting given on git's command line
//! wins over the repository's, so the setting that names a program for these commands is given
//! there, set to nothing.

use std::path::Path;
use std::process::Command;

/// The settings given on git's command line, over the repository's own. No file-system monitor,
/// which is a program git runs to learn which files changed. Hooks were tried as well
/// (`post-index-change` and `reference-transaction` under a planted `core.hooksPath`), and
/// `ls-files` runs none, so nothing is given for them; a command added here should be tried the
/// same way.
///
/// And nothing fetched (21 November 2026). A repository can say that part of its history is kept
/// elsewhere and name the program that brings it (`remote.<name>.uploadpack`, `core.sshCommand`),
/// and `git log` or `git ls-tree`, meeting a commit that is not there, runs it. `protocol.allow=never`
/// refuses every way of fetching, so no such program starts and no connection opens; `core.sshCommand`
/// is set to nothing as well, for a git that reads the first another way. `safe.bareRepository=explicit`
/// (git 2.38 and later) keeps git from taking a folder of plain files named `HEAD`, `config`, `objects`,
/// and `refs` for a repository and reading its `config`: an unpacked archive can hold just that.
/// `git_nothing_is_fetched_tests.rs` plants each and watches for its mark.
///
/// And no diff made inside a submodule (23 December 2026). With `diff.submodule=diff` in the repository's
/// settings, `git show` and `git log -p` start a second `git diff` inside each submodule a commit moved,
/// and that second git reads the submodule's own settings, where a `textconv` or a diff program can be
/// named: `--no-ext-diff`, `--no-textconv`, and the settings above are not handed to it. Reproduced that
/// day through `av report` and `sv report`. `diff.submodule=short`, git's own default, shows the two
/// commit names and starts nothing. `git_submodule_diff_tests.rs` plants one and watches for its mark.
const OVERRIDES: [&str; 10] = [
    "-c",
    "core.fsmonitor=false",
    "-c",
    "protocol.allow=never",
    "-c",
    "core.sshCommand=false",
    "-c",
    "safe.bareRepository=explicit",
    "-c",
    "diff.submodule=short",
];

/// The same overrides, as the environment of a program `sv` starts that may run `git` itself: the
/// outside tools (`adapters::prepared`). Git reads settings given this way after the repository's own,
/// so they win, as `-c` does, from git 2.31; an older git ignores them. Semgrep and Opengrep run
/// `git ls-files` in a folder they are given and CodeQL may run git too, so without this they would
/// keep to ADR-032 only by being handed files rather than folders (6 October 2026). The last line
/// tells git 2.44 and later to fetch no missing history, whatever its settings say.
///
/// One more than `OVERRIDES` (21 December 2026): `sv` knows which git commands it runs, and none of them
/// runs a hook, but it does not know which commands an outside tool runs. `core.hooksPath` points at
/// `/dev/null`, where no hook can be, so a hook the app's author planted (`pre-commit`, `post-checkout`,
/// `post-index-change`) never starts under an outside tool. `git_outside_tools_run_nothing_tests.rs` plants one.
///
/// And `diff.submodule=short` (23 December 2026), as in `OVERRIDES` and for the same reason: an outside
/// tool that runs `git show` or `git log -p` would otherwise start a diff inside a submodule, under the
/// submodule's own settings.
pub(crate) const ENV_OVERRIDES: [(&str, &str); 14] = [
    ("GIT_CONFIG_COUNT", "6"),
    ("GIT_CONFIG_KEY_0", "core.fsmonitor"),
    ("GIT_CONFIG_VALUE_0", "false"),
    ("GIT_CONFIG_KEY_1", "protocol.allow"),
    ("GIT_CONFIG_VALUE_1", "never"),
    ("GIT_CONFIG_KEY_2", "core.sshCommand"),
    ("GIT_CONFIG_VALUE_2", "false"),
    ("GIT_CONFIG_KEY_3", "safe.bareRepository"),
    ("GIT_CONFIG_VALUE_3", "explicit"),
    ("GIT_CONFIG_KEY_4", "core.hooksPath"),
    ("GIT_CONFIG_VALUE_4", "/dev/null"),
    ("GIT_CONFIG_KEY_5", "diff.submodule"),
    ("GIT_CONFIG_VALUE_5", "short"),
    ("GIT_NO_LAZY_FETCH", "1"),
];

/// `git` with the overrides, run in `app_dir`, told to fetch nothing and to ask nobody anything.
/// Always asked through `ask::Git`, which comes to an end whatever is in the repository (backlog 0879).
fn git(app_dir: &Path) -> ask::Git {
    let mut command = Command::new("git");
    command
        .args(OVERRIDES)
        .arg("-C")
        .arg(app_dir)
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null());
    ask::Git::new(command, app_dir)
}

/// The files git tracks under `app_dir`, named from it: `None` when git could not say.
///
/// Each name ends in a zero byte (`-z`), and is given as it is. Without `-z`, git puts a name holding
/// an accented letter, a quote, or a backslash in quotes with escapes (`"donn\303\251es/.env"`), so
/// the name read was not the file's, and a committed secrets file in such a folder was not seen (the
/// review of 6 October, item 11).
pub fn ls_files(app_dir: &Path) -> Option<Vec<String>> {
    let out = git(app_dir).args(["ls-files", "-z"]).answer()?;
    if !out.status.success() {
        return None;
    }
    Some(
        out.stdout
            .split(|b| *b == 0)
            .filter(|name| !name.is_empty())
            .map(|name| String::from_utf8_lossy(name).into_owned())
            .collect(),
    )
}

/// Settings given on `git log`'s command line, over the repository's own, besides `OVERRIDES`. With
/// `log.showSignature` on, `git log` checks each signed commit's signature by running `gpg.program`,
/// which the repository can name; `diff.external` and a `textconv` driver are programs too, though
/// `--name-only` shows no diff. Each is switched off here, and `log_runs_nothing_the_repository_names`
/// plants all three and the file-system monitor and watches for their mark.
const LOG_OVERRIDES: [&str; 4] = ["-c", "log.showSignature=false", "-c", "gpg.program=false"];

/// Told to `git log` before `--all`, which otherwise takes in what `git stash` put aside: that is on this computer
/// alone, was never committed to a branch, and is in no copy of the repository (backlog 0983).
pub(crate) const NOT_A_STASH: &str = "--exclude=refs/stash";

/// Every file ever added to the repository in any commit on any branch, under `app_dir` and named
/// from it, as `ls_files` names them: `None` when git could not say. A file committed once and
/// untracked since is in this list, and in no `ls_files` list after. `only` holds git pathspecs
/// that narrow the files git compares in each commit (backlog 0366: without them git diffs every
/// file of every commit); an empty `only` lists every file.
pub fn ever_added(app_dir: &Path, only: &[String]) -> Option<Vec<String>> {
    let out = git(app_dir)
        .args(LOG_OVERRIDES)
        .args([
            "log",
            NOT_A_STASH,
            "--all",
            // Without it git, told which files to look at, passes over a side branch that left them as they were: a
            // file added and taken out again before the merge was in no list (backlog 0890).
            "--full-history",
            "--no-show-signature",
            "--no-ext-diff",
            "--no-textconv",
            "--diff-filter=A",
            "--name-only",
            "--format=",
            "--relative",
            "-z",
        ])
        .args(if only.is_empty() { None } else { Some("--") })
        .args(only)
        .answer()?;
    if !out.status.success() {
        return None;
    }
    let mut names: Vec<String> = out
        .stdout
        .split(|b| *b == 0 || *b == b'\n')
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    names.sort();
    names.dedup();
    Some(names)
}

/// `files` as pathspecs that mean those files and nothing else, whatever characters are in their names.
fn literally(files: &[String]) -> impl Iterator<Item = String> + '_ {
    files.iter().map(|file| format!(":(literal){file}"))
}

/// Names git printed with a zero byte after each (`-z`).
fn names(printed: &[u8]) -> Vec<String> {
    printed
        .split(|b| *b == 0 || *b == b'\n')
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// Which of `files` (named from `app_dir`) git ignores and does not track, so that `git add` leaves them where they
/// are: `None` when git could not say. A file put in with `git add -f` is tracked, and is not among them.
pub fn ignored(app_dir: &Path, files: &[String]) -> Option<Vec<String>> {
    let out = git(app_dir)
        .args([
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--",
        ])
        .args(literally(files))
        .answer()?;
    out.status.success().then(|| names(&out.stdout))
}

/// Which of `files` (named from `app_dir`) any commit here added, changed, or took out, on any branch or tag: `None`
/// when git could not say. Each merge is read against each of its parents (`-m`), since git otherwise shows nothing of
/// a file only the merge itself added.
pub fn in_some_commit(app_dir: &Path, files: &[String]) -> Option<Vec<String>> {
    let out = git(app_dir)
        .args(LOG_OVERRIDES)
        .args([
            "log",
            NOT_A_STASH,
            "--all",
            "--full-history",
            "-m",
            "--no-show-signature",
            "--no-ext-diff",
            "--no-textconv",
            "--name-only",
            "--format=",
            "--relative",
            "-z",
            "--",
        ])
        .args(literally(files))
        .answer()?;
    out.status.success().then(|| names(&out.stdout))
}

/// The contents of every version of `path` (named from `app_dir`) ever committed, on any branch, each once:
/// `None` when git could not list them, and `None` in the list for a version git could not read (backlog 0614).
/// Listed with `git log --raw`, under the same overrides as `ever_added`, and read with `git cat-file blob`, which
/// runs no driver a repository names.
pub fn every_version(app_dir: &Path, path: &str) -> Option<Vec<Option<Vec<u8>>>> {
    let out = git(app_dir)
        .args(LOG_OVERRIDES)
        .args([
            "log",
            NOT_A_STASH,
            "--all",
            // Without it git, told which files to look at, passes over a side branch that left them as they were: a
            // file added and taken out again before the merge was in no list (backlog 0890).
            "--full-history",
            "--no-show-signature",
            "--no-ext-diff",
            "--no-textconv",
            "--format=",
            "--raw",
            "--no-abbrev",
            "--relative",
            "--",
            path,
        ])
        .answer()?;
    if !out.status.success() {
        return None;
    }
    // Each line `:100644 100644 <before> <after> M\t<path>`; the version a commit left is `<after>`, all zeros when the
    // commit deleted the file.
    let mut blobs: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            line.strip_prefix(':')?
                .split_whitespace()
                .nth(3)
                .map(str::to_owned)
        })
        .filter(|blob| {
            blob.bytes().all(|b| b.is_ascii_hexdigit()) && blob.bytes().any(|b| b != b'0')
        })
        .collect();
    blobs.sort();
    blobs.dedup();
    Some(
        blobs
            .iter()
            .map(|blob| {
                let read = git(app_dir).args(["cat-file", "blob", blob]).answer()?;
                read.status.success().then_some(read.stdout)
            })
            .collect(),
    )
}

/// The bytes of `path` (named from the repository's top, as a commit's changes name it) as `commit` left it, or as its
/// first parent left it when `parent`: `None` when git could not say, or that commit has no such file (backlog 0839).
/// Read with `git cat-file blob`, which runs no driver a repository names.
pub fn file_at(app_dir: &Path, commit: &str, path: &str, parent: bool) -> Option<Vec<u8>> {
    if commit.is_empty() || !commit.bytes().all(|b| b.is_ascii_hexdigit()) || path.is_empty() {
        return None;
    }
    let rev = format!("{commit}{}:{path}", if parent { "^" } else { "" });
    let out = git(app_dir).args(["cat-file", "blob", &rev]).answer()?;
    out.status.success().then_some(out.stdout)
}

/// The bytes of `path` (named from the repository's top) in the commit checked out: `None` when it has no such file, when
/// nothing is committed yet, or when git could not say. Read with `git cat-file blob`, as `file_at` reads.
pub fn in_last_commit(app_dir: &Path, path: &str) -> Option<Vec<u8>> {
    let out = git(app_dir)
        .args(["cat-file", "blob", &format!("HEAD:{path}")])
        .answer()?;
    out.status.success().then_some(out.stdout)
}

/// Where git looks for the hook `name`, which a repository's or a person's settings can move (`core.hooksPath`): from
/// `app_dir`, or in full. `None` when git could not say, as in a folder that is not in a repository.
pub fn hook_path(app_dir: &Path, name: &str) -> Option<String> {
    let out = git(app_dir)
        .args(["rev-parse", "--git-path", &format!("hooks/{name}")])
        .answer()?;
    let said = String::from_utf8(out.stdout).ok()?;
    let path = said.strip_suffix('\n').unwrap_or(&said);
    (out.status.success() && !path.is_empty()).then(|| path.to_owned())
}

/// Whether the repository holds only its most recent commits (a shallow copy), so the history
/// `ever_added` reads is not all of it: `None` when git could not say.
pub fn is_shallow(app_dir: &Path) -> Option<bool> {
    let out = git(app_dir)
        .args(["rev-parse", "--is-shallow-repository"])
        .answer()?;
    if !out.status.success() {
        return None;
    }
    match String::from_utf8_lossy(&out.stdout).trim() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// What a folder's git holds of a commit, asked by the commit's name (ADR-159, Later, 10 December 2026;
/// backlog 0770).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedCommit {
    /// No one commit here has that name.
    Absent,
    /// It is here. `branches` are the branches that hold it, and `remote_notes` the folder's notes of a
    /// remote's branches that hold it, as the last push or fetch left them. Both are names somebody else
    /// chose: text to clean before it is shown. A commit on no branch has both empty.
    Held {
        branches: Vec<String>,
        remote_notes: Vec<String>,
    },
}

/// Whether `name` could be a commit's name: seven to forty of `0` to `9` and `a` to `f`. Anything else is
/// never handed to git, so a name read from somebody else's file cannot be an option or another kind of
/// name (`HEAD`, a branch, `--all`).
pub fn is_commit_name(name: &str) -> bool {
    (7..=40).contains(&name.len()) && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// What the git of `app_dir` holds of the commit named `name`: `None` when the name is not a commit's
/// name, the folder is not a git checkout, or git could not say.
///
/// Two commands, neither of which reads the files or the index, and nothing is fetched: the first asks
/// git's object store whether one commit has that name (`cat-file --batch-check`, the name given on its
/// input and never as an argument), and the second lists the branches whose history holds it
/// (`for-each-ref --contains`). `git_nothing_is_fetched_tests.rs` and `git_named_commit_tests.rs` plant a
/// program each way a repository can name one and watch for its mark.
pub fn named_commit(app_dir: &Path, name: &str) -> Option<NamedCommit> {
    if !is_commit_name(name) {
        return None;
    }
    let out = git(app_dir)
        .args(["cat-file", "--batch-check"])
        .told(format!("{name}^{{commit}}\n"))
        .answer()?;
    if !out.status.success() {
        return None;
    }
    // "<the full name> commit <size>" when one commit has that name; "<what was asked> missing" or
    // "... ambiguous" otherwise. These words are git's own output format and are not translated.
    let answer = String::from_utf8_lossy(&out.stdout);
    let mut words = answer.split_whitespace();
    let (full, kind) = (words.next()?, words.next()?);
    if kind != "commit" {
        return matches!(kind, "missing" | "ambiguous").then_some(NamedCommit::Absent);
    }
    if full.len() < 40 || !full.bytes().all(|b| b.is_ascii_hexdigit()) || !full.starts_with(name) {
        return None;
    }
    let out = git(app_dir)
        .args(["for-each-ref", "--format=%(refname)", "--contains", full])
        .args(["refs/heads", "refs/remotes"])
        .answer()?;
    if !out.status.success() {
        return None;
    }
    let (mut branches, mut remote_notes) = (Vec::new(), Vec::new());
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(branch) = line.strip_prefix("refs/heads/") {
            branches.push(branch.to_owned());
        } else if let Some(note) = line.strip_prefix("refs/remotes/") {
            // "origin/HEAD" is a pointer at another note, not a branch of the remote.
            if !note.ends_with("/HEAD") {
                remote_notes.push(note.to_owned());
            }
        }
    }
    Some(NamedCommit::Held {
        branches,
        remote_notes,
    })
}

/// The commit checked out in `app_dir`, in full: `None` when it is not a git checkout or git could
/// not say (ADR-113).
pub fn head_commit(app_dir: &Path) -> Option<String> {
    let out = git(app_dir)
        .args(["rev-parse", "--verify", "--quiet", "HEAD"])
        .answer()?;
    if !out.status.success() {
        return None;
    }
    let commit = String::from_utf8_lossy(&out.stdout).trim().to_lowercase();
    (commit.len() >= 40 && commit.chars().all(|c| c.is_ascii_hexdigit())).then_some(commit)
}

/// The commit the app in `app_dir` is at, with whether anything was changed since (`has_uncommitted_changes`).
///
/// `None` also when the commit has no file under `app_dir`. Git looks for a checkout in the folders above, so an app that is
/// not in git, in a folder inside another project's, was given that project's commit, with nothing changed since: there was
/// nothing to compare. A list of its packages was then of a commit that has none of it, and CodeQL's results for the
/// other project counted for the app (backlog 1023).
pub fn app_commit(app_dir: &Path) -> Option<(String, Option<bool>)> {
    let commit = head_commit(app_dir)?;
    let none_of_it = files_in_commit(app_dir).is_some_and(|files| files.is_empty());
    (!none_of_it).then(|| (commit, has_uncommitted_changes(app_dir)))
}

/// `git ls-tree` of the commit checked out, for the files under `app_dir`, as git prints it. `None` when git could not say.
fn files_in_commit(app_dir: &Path) -> Option<Vec<u8>> {
    let out = git(app_dir)
        .args(["ls-tree", "-r", "-z", "HEAD"])
        .answer()?;
    out.status.success().then_some(out.stdout)
}

/// Whether a file git tracks under `app_dir` differs from the commit checked out, so the code is not
/// exactly that commit: `None` when git could not say (ADR-113). Files git does not track are left
/// out, as a commit says nothing about them either way.
///
/// Read without `git status` or `git diff`: both hash a file whose time changed through the
/// repository's own clean filter, a program `.git/config` names, so they would run the app's choice
/// of program on the owner's computer (tried on 14 October 2026; ADR-032). `git ls-tree` runs none:
/// it gives each file's id in the commit, and each file here is hashed the way git names its content,
/// with no filter. A repository that does filter its files (line endings, large-file storage) reads
/// as changed, and is credited nothing, which is the safe way to be wrong.
fn has_uncommitted_changes(app_dir: &Path) -> Option<bool> {
    use sha1::Digest as _;
    let files = files_in_commit(app_dir)?;
    for entry in files.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let entry = String::from_utf8_lossy(entry);
        let (meta, name) = entry.split_once('\t')?;
        let mut parts = meta.split(' ');
        let (mode, kind, id) = (parts.next()?, parts.next()?, parts.next()?);
        if kind != "blob" {
            // A submodule's commit: what is checked out in it cannot be told this way.
            return None;
        }
        let path = app_dir.join(name);
        let content = if mode == "120000" {
            match std::fs::read_link(&path) {
                Ok(target) => target.to_string_lossy().into_owned().into_bytes(),
                Err(_) => return Some(true),
            }
        } else {
            match std::fs::symlink_metadata(&path) {
                Ok(meta) if meta.is_file() => match std::fs::read(&path) {
                    Ok(bytes) => bytes,
                    Err(_) => return None,
                },
                _ => return Some(true),
            }
        };
        let header = format!("blob {}\0", content.len());
        let here = if id.len() == 64 {
            let mut hash = sha2::Sha256::new();
            hash.update(header.as_bytes());
            hash.update(&content);
            hex(&hash.finalize())
        } else {
            let mut hash = sha1::Sha1::new();
            hash.update(header.as_bytes());
            hash.update(&content);
            hex(&hash.finalize())
        };
        if !here.eq_ignore_ascii_case(id) {
            return Some(true);
        }
    }
    Some(false)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The AI coding tools a `Co-Authored-By:` trailer may name (ADR-092). An `Assisted-by:` trailer counts
/// whatever it names, since the repository's own rules ask for that line from any tool.
const AI_TOOL_NAMES: [&str; 12] = [
    "claude",
    "anthropic",
    "cursor",
    "copilot",
    "codex",
    "gemini",
    "chatgpt",
    "openai",
    "aider",
    "windsurf",
    "muse spark",
    "devin",
];

/// A commit on the default branch that an AI coding tool made, and that came in directly rather than
/// through a merge (ADR-092). `tool` is the trailer's text, as the commit names the tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiCommit {
    pub hash: String,
    pub subject: String,
    pub tool: String,
}

/// The branch read: `main`, else `master`, else whatever HEAD is.
fn default_branch(app_dir: &Path) -> &'static str {
    ["main", "master"]
        .into_iter()
        .find(|b| {
            git(app_dir)
                .args(["rev-parse", "--verify", "--quiet", b])
                .answer()
                .is_some_and(|o| o.status.success())
        })
        .unwrap_or("HEAD")
}

/// The tool a commit's message names in a trailer, if it names one: an `Assisted-by:` line, or a
/// `Co-Authored-By:` line whose name is one of `AI_TOOL_NAMES`. The first such line wins.
fn trailer_tool(message: &str) -> Option<String> {
    message.lines().find_map(|line| {
        let t = line.trim();
        let lower = t.to_ascii_lowercase();
        if lower.starts_with("assisted-by:") {
            let named = t["assisted-by:".len()..].trim();
            return Some(if named.is_empty() {
                "a tool not named".to_owned()
            } else {
                named.to_owned()
            });
        }
        let rest = lower.strip_prefix("co-authored-by:")?;
        if AI_TOOL_NAMES.iter().any(|name| rest.contains(name)) {
            return Some(t["co-authored-by:".len()..].trim().to_owned());
        }
        None
    })
}

/// Commits on the default branch that an AI coding tool made, and that were not merged in (ADR-092),
/// oldest last, as `git log` lists them. A merge is not listed, since a merged change reached the
/// branch through a pull request; `--first-parent` keeps to the branch's own line of commits.
/// `None` when git could not say. A commit with no trailer naming a tool is not listed: the check
/// sees only what a commit says about itself.
pub fn ai_commits_off_merge(app_dir: &Path) -> Option<Vec<AiCommit>> {
    let branch = default_branch(app_dir);
    let log = |format: &str| {
        git(app_dir)
            .args(LOG_OVERRIDES)
            .args([
                "log",
                "--first-parent",
                "--no-merges",
                "--no-show-signature",
                "--no-ext-diff",
                "--no-textconv",
                format,
                branch,
                "--",
            ])
            .answer()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
    };
    // The commits' real hashes first, one to a line, where a message cannot reach (backlog 0313).
    let hashes: Vec<String> = log("--format=%H")?
        .lines()
        .map(str::trim)
        .filter(|h| matches!(h.len(), 40 | 64) && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned)
        .collect();
    let text = log("--format=%x1e%H%x1f%B")?;
    Some(records_by_hash(&text, &hashes))
}

/// Each commit's message out of `git log`'s text, found by the marker its real hash makes, for the
/// commits that name a tool, newest first as `hashes` lists them. A message may hold the separators
/// itself, and so a marker naming another commit (backlog 0313), so each is looked for from the end:
/// the oldest commit's real marker is the last one in the text, since no later message stands after
/// it, a message cannot hold its own commit's hash, and an older message cannot hold a newer
/// commit's. The subject is the message's first paragraph, as git's own `%s` is, read from the
/// message rather than from a field a separator in it could move.
fn records_by_hash(text: &str, hashes: &[String]) -> Vec<AiCommit> {
    let mut end = text.len();
    let mut found = Vec::new();
    for hash in hashes.iter().rev() {
        let marker = format!("\u{1e}{hash}\u{1f}");
        let Some(at) = text[..end].rfind(&marker) else {
            continue;
        };
        let body = &text[at + marker.len()..end];
        end = at;
        let Some(tool) = trailer_tool(body) else {
            continue;
        };
        let subject = body
            .trim_start()
            .split("\n\n")
            .next()
            .unwrap_or("")
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        found.push(AiCommit {
            hash: hash.clone(),
            subject,
            tool: tool.chars().filter(|c| !c.is_control()).collect(),
        });
    }
    found.reverse();
    found
}

#[path = "git_ask.rs"]
mod ask;
pub use ask::not_asked;

#[path = "git_changes.rs"]
pub mod changes;

#[path = "git_history.rs"]
pub mod history;

#[cfg(test)]
#[path = "git_ai_tests.rs"]
mod ai_tests;

#[cfg(test)]
#[path = "git_nothing_is_fetched_tests.rs"]
mod nothing_is_fetched_tests;

#[cfg(test)]
#[path = "git_outside_tools_run_nothing_tests.rs"]
mod outside_tools_run_nothing_tests;

#[cfg(test)]
#[path = "git_separator_tests.rs"]
mod separator_tests;

#[cfg(test)]
#[path = "git_submodule_diff_tests.rs"]
mod submodule_diff_tests;

#[cfg(test)]
#[path = "git_ask_tests.rs"]
mod ask_tests;

#[cfg(test)]
#[path = "git_named_commit_tests.rs"]
mod named_commit_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A repository with one file committed, and a program its own config names as the file-system
    /// monitor, which leaves a mark when it runs.
    fn planted(name: &str) -> (sv_frameworks::scratch::Scratch, std::path::PathBuf) {
        let dir = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-git-{name}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let mark = dir.join("ran");
        let run = |args: &[&str]| {
            let ok = Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .is_ok_and(|o| o.status.success());
            assert!(ok, "git {args:?} failed in the test's setup");
        };
        run(&["init", "-q"]);
        std::fs::write(dir.join("app.py"), "print(1)\n").unwrap();
        run(&["add", "app.py"]);
        run(&[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            "one",
        ]);
        // Set after the commit, so the setup itself never runs it.
        let program = format!("touch '{}'; false", mark.display());
        run(&["config", "core.fsmonitor", &program]);
        (dir, mark)
    }

    #[test]
    fn a_program_the_app_s_repository_names_is_not_run() {
        if Command::new("git").arg("--version").output().is_err() {
            println!("no git here; this needs it");
            crate::test_support::git_may_be_absent();
            return;
        }
        // The control: plain git runs the planted program, so the setup is the attack.
        let (dir, mark) = planted("control");
        let plain = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .arg("ls-files")
            .output()
            .unwrap();
        assert!(plain.status.success());
        assert!(
            mark.exists(),
            "plain git did not run the planted program, so this proves nothing"
        );
        std::fs::remove_dir_all(&dir).ok();

        let (dir, mark) = planted("guarded");
        assert_eq!(ls_files(&dir), Some(vec!["app.py".to_owned()]));
        assert!(
            !mark.exists(),
            "git ran the program the app's repository named"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A repository whose history holds a `.env` committed and then untracked, a commit with a
    /// signature on it, and a config naming a program three ways `git log` can run one: as the
    /// signature checker, with signatures shown by default, and as the external diff.
    fn planted_for_log(name: &str) -> (sv_frameworks::scratch::Scratch, std::path::PathBuf) {
        let (dir, mark) = planted(name);
        let git_ok = |args: &[&str]| -> String {
            let out = Command::new("git")
                .args(["-c", "user.email=t@t", "-c", "user.name=t"])
                .arg("-C")
                .arg(&dir)
                .args(args)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {args:?} failed in the test's setup"
            );
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        // The fsmonitor `planted` set would run during these setup commands; take it off first.
        git_ok(&["config", "--unset", "core.fsmonitor"]);
        std::fs::write(dir.join(".env"), "PORT=1\n").unwrap();
        git_ok(&["add", ".env"]);
        git_ok(&["commit", "-qm", "two"]);
        git_ok(&["rm", "-q", "--cached", ".env"]);
        git_ok(&["commit", "-qm", "three"]);
        // A commit carrying a signature and adding a file, so a `git log` that lists added files
        // shows it, and one that shows signatures runs the checker. A signed commit adding nothing
        // is not shown by `--diff-filter=A`, and proved nothing: the first version of this test.
        std::fs::write(dir.join("signed.txt"), "x\n").unwrap();
        git_ok(&["add", "signed.txt"]);
        let tree = git_ok(&["write-tree"]);
        git_ok(&["rm", "-q", "--cached", "signed.txt"]);
        std::fs::remove_file(dir.join("signed.txt")).ok();
        let parent = git_ok(&["rev-parse", "HEAD"]);
        let body = format!(
            "tree {tree}\nparent {parent}\nauthor t <t@t> 1700000000 +0000\n\
             committer t <t@t> 1700000000 +0000\ngpgsig -----BEGIN PGP SIGNATURE-----\n \n \
             iQEzBAABCAAdFiEE\n -----END PGP SIGNATURE-----\n\nsigned\n"
        );
        let object = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-git-commit-{name}-{}",
            std::process::id()
        ));
        std::fs::write(&object, body).unwrap();
        let signed = git_ok(&[
            "hash-object",
            "-t",
            "commit",
            "-w",
            object.to_str().unwrap(),
        ]);
        std::fs::remove_file(&object).ok();
        git_ok(&["update-ref", "refs/heads/signed", &signed]);
        // The program, as a script, since `gpg.program` is run without a shell.
        let script = dir.join("leave-a-mark.sh");
        crate::test_support::executable(
            &script,
            &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", mark.display()),
        );
        let program = script.display().to_string();
        git_ok(&["config", "log.showSignature", "true"]);
        git_ok(&["config", "gpg.program", &program]);
        git_ok(&["config", "diff.external", &program]);
        git_ok(&["config", "core.fsmonitor", &program]);
        std::fs::remove_file(&mark).ok();
        (dir, mark)
    }

    #[test]
    fn log_runs_nothing_the_repository_names_and_finds_a_file_untracked_since() {
        if Command::new("git").arg("--version").output().is_err() {
            println!("no git here; this needs it");
            crate::test_support::git_may_be_absent();
            return;
        }
        // The control: the same `git log` `ever_added` runs, without its overrides, runs the planted
        // program, so the setup is the attack and the overrides are what stop it.
        let (dir, mark) = planted_for_log("log-control");
        let plain = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args([
                "log",
                "--all",
                "--diff-filter=A",
                "--name-only",
                "--format=",
                "--relative",
                "-z",
            ])
            .output()
            .unwrap();
        assert!(plain.status.success());
        assert!(
            mark.exists(),
            "plain git log did not run the planted program, so this proves nothing"
        );
        std::fs::remove_dir_all(&dir).ok();

        let (dir, mark) = planted_for_log("log-guarded");
        let added = ever_added(&dir, &[]).expect("git answers");
        let tracked = ls_files(&dir).expect("git answers");
        let shallow = is_shallow(&dir);
        // `every_version`'s `git log --raw` and `git cat-file blob`, in the same planted repository (backlog 0614).
        let versions = every_version(&dir, ".env").expect("git answers");
        // `history::added_lines`, which has git show each change (backlog 0890).
        let mut lines = String::new();
        let read = history::added_lines(&dir, history::LIMITS, &|_| true, &mut |added| {
            lines += &added.text
        });
        let ran = mark.exists();
        std::fs::remove_dir_all(&dir).ok();
        assert!(!ran, "git log ran the program the app's repository named");
        assert!(read.is_some_and(|r| r.commits > 0 && !r.cut) && !lines.is_empty());
        assert!(
            !versions.is_empty() && versions.iter().all(Option::is_some),
            "{versions:?}"
        );
        assert!(added.iter().any(|n| n == ".env"), "{added:?}");
        assert!(added.iter().any(|n| n == "app.py"), "{added:?}");
        // The point of reading history: the file is no longer tracked, and is still found.
        assert!(!tracked.iter().any(|n| n == ".env"), "{tracked:?}");
        assert_eq!(shallow, Some(false));
    }

    #[test]
    fn a_name_git_would_quote_is_given_as_it_is() {
        let (dir, _) = planted("quoted");
        // Git quotes a name with letters beyond English, a quote, or a backslash. Windows refuses
        // the last two in a file name (a backslash is its folder separator), so there the names
        // are the ones it allows (backlog 0120).
        let mut names = vec!["données/secrets.json", "clé 🔑 privée.pem"];
        if cfg!(unix) {
            names.extend(["a \"quoted\" name.txt", "back\\slash.txt"]);
        }
        for name in names.iter().copied() {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "x\n").unwrap();
        }
        let added = Command::new("git")
            .args(OVERRIDES)
            .arg("-C")
            .arg(&dir)
            .args(["add", "."])
            .output()
            .is_ok_and(|o| o.status.success());
        assert!(added, "git add failed in the test's setup");
        let listed = ls_files(&dir).expect("git answers");
        std::fs::remove_dir_all(&dir).ok();
        for name in names {
            assert!(listed.iter().any(|l| l == name), "{name} not in {listed:?}");
        }
        assert!(listed.iter().any(|l| l == "app.py"), "{listed:?}");
    }
}

#[cfg(test)]
#[path = "git_app_commit_tests.rs"]
mod app_commit_tests;
