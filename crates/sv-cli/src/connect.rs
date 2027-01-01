//! `sv connect TOOL`: the settings block that connects an AI coding tool to `sv`, printed with the
//! paths already right (backlog 0217, part 1).
//!
//! Setting up by hand meant typing the app folder's full path into three places of a settings file,
//! and a wrong one fails without a word: the tool simply has no `stackvet_` tools. This prints the
//! block instead, for Claude (`.mcp.json`), VS Code (`.vscode/mcp.json`), or Cursor
//! (`.cursor/mcp.json`), with the folder it was started in. It prints and never writes: the AI coding
//! tool, or the person, puts it in the file, as with every other file in the app's folder.
//!
//! With no tool named, it prints StackVet's server itself, in no tool's format: its name, that it talks over standard
//! input and output, and its command and arguments (backlog 0396). The setup prompts use that one, and the AI coding
//! tool puts it into its own app's settings in its own app's way, so `sv` keeps no list of apps for them: the owner's
//! decision of 13 October 2026, after the trial in Antigravity stopped at an app `sv connect` had no settings for.
//!
//! Two ways to run `sv`, two blocks:
//! - `--docker PATH`: through the container, as `docs/GETTING-STARTED.md` sets it up. `PATH` is where
//!   `docker` is on the person's computer (`which docker` prints it). A program inside the container
//!   cannot see that, so it is never guessed; the folder it can see, because the container is started
//!   with the folder mounted at its own path (`-v "$PWD":"$PWD" -w "$PWD"`).
//! - without it: this copy of `sv`, installed on the computer, by a path that outlasts an upgrade: the copy the
//!   `PATH` finds, or the package manager's lasting link, before its real place (`lasting`, backlog 0818). Inside the
//!   container that place means nothing outside it, so there it stops and asks for `--docker`.
//!
//! With `--docker`, `--keys DIR` names the person's key folder on their computer (`~/.config/stackvet`), and the
//! container is given its list of trusted keys, `allowed_signers`, one file, read-only, and nothing else of the
//! folder (backlog 0581, the owner's choice of 15 October 2026): the folder also holds the key that signs as them.
//! Without the list, the container could not count what they recorded with `sv review`. The file must be there before
//! the container starts, or Docker makes a folder in its place; the setup makes it empty first.
//!
//! With `--docker`, `--notes DIR` names the person's own records folder for `sv` on their computer
//! (`~/.local/state/stackvet`), and the container is given the one folder under it where `sv` notes where an app's
//! build-loop record has got to, `loop-notes`, and nothing else of it (backlog 0716, part 4; ADR-159, decision 12; the
//! owner's word of 22 November 2026). Without it, the MCP server in a container has nowhere outside the app's folder to
//! write those notes, and `av report` says nothing was noted. Off unless asked for, as `--keys` is. The folder must be
//! there before the container starts, readable by the person alone; `sv connect` prints and never writes, so it says
//! how to make it. On Windows too (backlog 0728): there the app's folder has another path inside the container, so a
//! note is named by the person's own path of it, which the container is told in `SV_HOST_FOLDER`, and `av report` on
//! the computer finds it.
//!
//! Since backlog 0831 (the owner's choice of 26 December 2026), on the person's own computer `--docker` gives the
//! container that list without `--keys` being typed, when the list is in their key folder; `--no-keys` leaves it out.
//! In the container, `sv` cannot see their folders, so there `--keys` is still how it is given, and the line beside
//! the settings says so.
//!
//! With `--docker`, the settings name the image of the release this `sv` is a version of
//! (`ghcr.io/abbyshade111/stackvet-sv:v0.5.0`), from the first release whose image has a tag of its own, so they
//! start the same `sv` until the person connects again (backlog 0826, the owner's choice of 26 December 2026).
//! `--newest` names the image with no tag, as every version before did: the newest copy on the computer, which
//! follows StackVet's newest code. `sv` opens no connection, so it cannot look whether a tag is there: the line
//! beside the settings says what to do when Docker cannot find it.
//!
//! With `--docker`, `--tools` names the image that also carries Semgrep and Bandit, gives it the person's folder of
//! Semgrep's rules read-only (`--rules DIR`, or `~/semgrep-rules`), and turns the tools on (backlog 1015, ADR-182;
//! `outside_tools`).
//!
//! # What it is worth
//!
//! Nothing, as evidence: it reads no file of the app's and credits nothing. A block that is right is
//! shown to work only when the tool lists the `stackvet_` tools afterwards, which the guide and the
//! setup prompt both ask for.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use sv_frameworks::paths::Canonical;

/// The AI coding tools `sv connect` knows the settings file of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Claude,
    VsCode,
    Cursor,
}

impl Tool {
    pub const NAMES: &'static str = "claude, vscode, or cursor";

    pub fn named(name: &str) -> Option<Tool> {
        match name {
            "claude" => Some(Tool::Claude),
            "vscode" => Some(Tool::VsCode),
            "cursor" => Some(Tool::Cursor),
            _ => None,
        }
    }

    /// Where the block goes, from the app's folder.
    pub fn settings_file(self) -> &'static str {
        match self {
            Tool::Claude => ".mcp.json",
            Tool::VsCode => ".vscode/mcp.json",
            Tool::Cursor => ".cursor/mcp.json",
        }
    }
}

/// How the tool starts `sv`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Runner {
    /// Through the container: `docker` at this path on the person's computer, and, on Linux, the
    /// person's own user and group, so the files it writes are theirs.
    Docker {
        docker: String,
        user: Option<String>,
        /// The person's key folder on their computer, whose list of trusted keys the container reads (backlog 0581).
        keys: Option<String>,
        /// The person's records folder for `sv` on their computer, whose folder of notes the container writes
        /// (backlog 0716, part 4).
        notes: Option<String>,
        /// The image the container is started from, as `image_of` names it (backlog 0826).
        image: String,
        /// The person's folder of Semgrep's rules on their computer, when the outside tools are asked for (ADR-182).
        rules: Option<String>,
    },
    /// This copy of `sv`, by the path `lasting::this_program` chose.
    Installed(PathBuf),
}

/// The settings block for `tool`, starting `sv` for `folder`.
pub fn block(tool: Tool, runner: &Runner, folder: &Path) -> Value {
    let (command, args) = command_and_args(runner, folder);
    match tool {
        Tool::Claude | Tool::Cursor => json!({
            "mcpServers": { "stackvet": { "command": command, "args": args } }
        }),
        Tool::VsCode => json!({
            "servers": { "stackvet": { "type": "stdio", "command": command, "args": args } }
        }),
    }
}

/// StackVet's server for `folder`, in no tool's format (backlog 0396): what any AI coding tool needs to put it into
/// its own settings.
pub fn server(runner: &Runner, folder: &Path) -> Value {
    let (command, args) = command_and_args(runner, folder);
    json!({ "name": SERVER_NAME, "transport": "stdio", "command": command, "args": args })
}

/// The name every block gives the server, and so the prefix of its tools' names (`stackvet_status`).
pub const SERVER_NAME: &str = "stackvet";

/// The program that starts `sv` as an MCP server for `folder`, and its arguments.
fn command_and_args(runner: &Runner, folder: &Path) -> (String, Vec<String>) {
    command_and_args_on(runner, folder, cfg!(windows))
}

/// What the container is told the app's folder is on the person's computer, when that is a Windows path (backlog 0375,
/// ADR-153): the MCP server writes the paths it hands back under it, and reads the ones it is given from it, and the
/// build-loop notes are named by it (backlog 0728).
pub use sv_frameworks::paths::HOST_FOLDER_ENV;

pub use sv_frameworks::paths::inside_path;

/// `command_and_args`, with whether this is Windows given, so the Windows settings are tested everywhere.
fn command_and_args_on(runner: &Runner, folder: &Path, windows: bool) -> (String, Vec<String>) {
    let folder = folder.display().to_string();
    // On Windows the folder is shown inside the container at a Linux-style path, and the container is told the
    // Windows one; anywhere else, at its own path, as before.
    let inside = match runner {
        Runner::Docker { .. } if windows => inside_path(&folder),
        _ => None,
    };
    let (command, args) = match runner {
        Runner::Docker {
            docker,
            user,
            keys,
            notes,
            image,
            rules,
        } => {
            let mut args = vec![
                "run".to_owned(),
                "-i".to_owned(),
                "--rm".to_owned(),
                // The MCP server needs no network, and is given none (design entry 0043, "sv in a container").
                "--network".to_owned(),
                "none".to_owned(),
                // Writable, not `:ro`, on purpose (backlog 0827): `sv` writes its report folder into the app's folder
                // (with its marker, lock, and holder files), and the MCP tools record answers in `security-notes.md`.
                // It changes nothing of the app's own code; the guide says so beside these settings.
                "-v".to_owned(),
                format!("{folder}:{}", inside.as_deref().unwrap_or(&folder)),
            ];
            if inside.is_some() {
                args.push("-e".to_owned());
                args.push(format!("{HOST_FOLDER_ENV}={folder}"));
            }
            if let Some(keys) = keys {
                // The list alone, read-only, at the place `sv` looks for it once XDG_CONFIG_HOME names the folder above.
                args.push("-v".to_owned());
                args.push(format!(
                    "{keys}/{list}:{CONTAINER_CONFIG}/{dir}/{list}:ro",
                    list = sv_check::signed::TRUSTED_FILE,
                    dir = sv_frameworks::names::CONFIG_DIR,
                ));
                args.push("-e".to_owned());
                args.push(format!("XDG_CONFIG_HOME={CONTAINER_CONFIG}"));
            }
            if let Some(notes) = notes {
                // The notes' folder alone, at the place `sv` keeps it once XDG_STATE_HOME names the folder above.
                args.push("-v".to_owned());
                // On Windows the folder is the person's Windows one (backlog 0728), and its parts are joined as theirs are.
                let sep = if windows { '\\' } else { '/' };
                args.push(format!(
                    "{notes}{sep}{NOTES_DIR}:{CONTAINER_STATE}/{dir}/{NOTES_DIR}",
                    dir = sv_frameworks::names::CONFIG_DIR,
                ));
                args.push("-e".to_owned());
                args.push(format!("XDG_STATE_HOME={CONTAINER_STATE}"));
            }
            if let Some(rules) = rules {
                args.push("-v".to_owned());
                args.push(format!("{rules}:{}:ro", outside_tools::CONTAINER_RULES));
            }
            if let Some(user) = user {
                args.push("--user".to_owned());
                args.push(user.clone());
            }
            args.push(image.clone());
            (docker.clone(), args)
        }
        Runner::Installed(program) => (program.display().to_string(), Vec::new()),
    };
    let mut args = args;
    args.extend([
        "mcp".to_owned(),
        "--root".to_owned(),
        inside.unwrap_or(folder),
    ]);
    if matches!(runner, Runner::Docker { rules: Some(_), .. }) {
        args.push("--tools".to_owned());
    }
    (command, args)
}

/// The first release whose image has a tag of its own (ADR-081, Later, 25 December 2026; backlog 0917): no earlier
/// release's image was given one, and none will be, so a tag for an earlier version names nothing Docker can fetch.
const FIRST_TAGGED_RELEASE: (u64, u64, u64) = (0, 5, 0);

/// The tag of the release's image a version names (`v0.5.0` for `0.5.0`): only for three plain numbers, the one
/// form a release's image is tagged by, and only from the first release that was. `None` for anything else.
pub fn release_tag(version: &str) -> Option<String> {
    let mut parts = version.split('.');
    let mut number = || {
        let part = parts.next()?;
        // A plain number as a version writes one: digits, and no zero in front of another digit.
        let plain =
            part.bytes().all(|b| b.is_ascii_digit()) && (part == "0" || !part.starts_with('0'));
        (plain && !part.is_empty() && part.len() <= 9)
            .then(|| part.parse::<u64>().ok())
            .flatten()
    };
    let numbers = (number()?, number()?, number()?);
    (parts.next().is_none() && numbers >= FIRST_TAGGED_RELEASE).then(|| format!("v{version}"))
}

/// The image the settings name, printed by an `sv` of `version` (backlog 0826): its release's image, by the release's
/// tag, when that release has one; and the image with no tag when it has none, or when `newest` is asked for.
pub fn image_for(version: &str, newest: bool) -> String {
    image_of(sv_frameworks::names::IMAGE, version, newest)
}

/// `image_for`, for either image: a release tags both (`.github/workflows/release.yml`).
pub fn image_of(package: &str, version: &str, newest: bool) -> String {
    match release_tag(version) {
        Some(tag) if !newest => format!("{package}:{tag}"),
        _ => package.to_owned(),
    }
}

/// The image the settings start: the one that carries the outside tools when they are asked for.
fn package(tools: bool) -> &'static str {
    if tools {
        sv_frameworks::names::TOOLS_IMAGE
    } else {
        sv_frameworks::names::IMAGE
    }
}

/// Whether a word of the settings is one of StackVet's images: with no tag, or with a tag or a digest of its own.
pub fn is_image(word: &str) -> bool {
    [package(false), package(true)].iter().any(|package| {
        word.strip_prefix(package)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with([':', '@']))
    })
}

/// This `sv`'s own version, as its releases are numbered.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What the line beside the settings says of the image they start (backlog 0826), for an `sv` of `version` whose
/// `--version` line is `built`.
fn image_said(image: &str, version: &str, newest: bool, built: &str) -> String {
    match release_tag(version) {
        Some(tag) if !newest => format!(
            " These settings start {image}:{tag}, the image of StackVet's release {version}, and go on starting that \
             one until you run `sv connect` again and put the new settings in their place: a `docker pull` of the \
             image with no tag changes nothing for them. Run `docker pull {image}:{tag}` first, or the first start \
             waits while Docker fetches it. The sv that printed this is {built}; if it was built from code newer \
             than that release, the image is the release's and not that build's. If Docker cannot find \
             {image}:{tag}, the release's image has no tag yet (it gets one a little after the release is made): \
             try again later, or run `sv connect` with --newest for settings that start the newest image, which \
             follows StackVet's newest code. After you update sv to a later release, run `sv connect` again to move \
             to that release's image."
        ),
        // The image with no tag (the owner's choice of 22 November 2026; backlog 0721, part 5): Docker then starts
        // the newest one already on the computer, which can be older than the one that printed them.
        _ => format!(
            " These settings start {image} with no tag: the newest copy already on your computer, which Docker \
             does not refresh by itself. Run `docker pull {image}` first, and again whenever you update. The \
             image is built from StackVet's newest code, not from the release that printed this ({built}), so after a \
             pull it can be a later build with the same version number: `sv --version` in it names its commit."
        ),
    }
}

/// The person's key folder on this computer, when its list of trusted keys is there to give the container without
/// `--keys` being typed (backlog 0831). In the container their folders cannot be seen, so nothing is found there.
fn keys_here() -> KeysHere {
    if in_a_container() {
        return KeysHere::CannotSee;
    }
    let Some(folder) =
        sv_frameworks::home::config().map(|c| c.join(sv_frameworks::names::CONFIG_DIR))
    else {
        return KeysHere::NoList(None);
    };
    let shown = folder.display().to_string();
    if !folder.join(sv_check::signed::TRUSTED_FILE).is_file() {
        return KeysHere::NoList(Some(shown));
    }
    match check_keys(&shown) {
        Ok(keys) => KeysHere::Given(keys),
        Err(why) => KeysHere::NotGiven(shown, why.to_string()),
    }
}

/// What `keys_here` found.
#[derive(Debug, Clone, PartialEq, Eq)]
enum KeysHere {
    /// The list is there, in this folder, and Docker can be given it.
    Given(String),
    /// There is no list yet, in the folder named when one could be told.
    NoList(Option<String>),
    /// The list is there, in this folder, and Docker cannot be given it, for this reason.
    NotGiven(String, String),
    /// This `sv` is in its container, and cannot see the person's folders.
    CannotSee,
}

/// Whether an option is among the arguments.
fn asked(args: &[String], option: &str) -> bool {
    args.iter().any(|a| a == option)
}

/// What the line beside the settings says of the list of trusted keys, when `--docker` was given without `--keys`
/// (backlog 0831).
fn keys_said(args: &[String]) -> String {
    if !asked(args, "--docker") || asked(args, "--keys") {
        return String::new();
    }
    let list = sv_check::signed::TRUSTED_FILE;
    if asked(args, "--no-keys") {
        return " With --no-keys, the container is not given your list of trusted keys, so it cannot count what you \
                recorded with `sv review`."
            .to_owned();
    }
    match keys_here() {
        KeysHere::Given(keys) => format!(
            " These settings also give the container your list of trusted keys, {list} in {keys}: that one file, \
             read-only, and nothing else of the folder. With it the container can count what you recorded with \
             `sv review`. To leave it out, run `sv connect` with --no-keys."
        ),
        KeysHere::NoList(folder) => format!(
            " You have no list of trusted keys yet{}, so the container is given none. After your first `sv review`, \
             run `sv connect` again: until then the container cannot count what you record with it.",
            folder.map(|f| format!(" ({list} in {f})")).unwrap_or_default()
        ),
        KeysHere::NotGiven(folder, why) => format!(
            " Your list of trusted keys, {list} in {folder}, was not given to the container, so it cannot count \
             what you recorded with `sv review`: {why}"
        ),
        KeysHere::CannotSee => " These settings do not give the container your list of trusted keys: sv in its \
             container cannot see whether you have one, so it is given only when you name your key folder. Without \
             it the container cannot count what you recorded with `sv review`. To give it, run this again with \
             --keys and your key folder's full path, such as \"$HOME/.config/stackvet\"."
            .to_owned(),
    }
}

/// Where the container's settings folder is, when it is given the list of trusted keys.
const CONTAINER_CONFIG: &str = "/sv-config";

/// Where the container's records folder is, when it is given the folder of notes.
const CONTAINER_STATE: &str = "/sv-state";

/// The one folder of the person's records the container is given: where `sv` notes where an app's build-loop record
/// has got to (`av_record::outside_note`).
pub const NOTES_DIR: &str = "loop-notes";

/// The hooks block that keeps the hook record for the app in `folder` (backlog 0566, ADR-122): Claude Code's, for the
/// person to add to its settings. Each runs `program hook-record --app folder` after a command or file write, whether it
/// finished or failed, and at the end of each turn. Since backlog 0718 it also runs when Claude Code is about to ask
/// the person's permission for any tool, and after any tool: `sv hook-record` keeps a line for the asking, and for a
/// tool with no line of its own only while an asking for it is unanswered in its session (answered only by a run of
/// the same call, backlog 0801), so the record can show "asked, and did not run".
/// Since backlog 0768, part 5, it also runs for each message of the tool's (`MessageDisplay`): `sv hook-record` keeps
/// the kinds of claim a message makes and never its words, and prints nothing, so what Claude Code shows is unchanged.
/// Since backlog 0799 it also runs when the tool goes to run a command or write a file (`PreToolUse`), for those
/// tools only: `sv hook-record` keeps a line then, so a call stopped partway, after which no hook runs, leaves one.
pub fn hook_block(program: &Path, folder: &Path) -> Value {
    let command = format!(
        "{} hook-record --app {}",
        shell_word(&program.display().to_string()),
        shell_word(&folder.display().to_string())
    );
    let hooks = json!([{ "type": "command", "command": command }]);
    // No matcher: every tool. Which lines are kept is `sv hook-record`'s to decide, not the matcher's.
    json!({
        "hooks": {
            av_record::hook_record::ASKS: [{ "hooks": hooks }],
            av_record::hook_record::SAYS: [{ "hooks": hooks }],
            // Before a call, only for the tools whose use is recorded: not before each file the tool reads.
            av_record::hook_record::STARTS: [{
                "matcher": av_record::hook_record::before_matcher(),
                "hooks": hooks,
            }],
            "PostToolUse": [{ "hooks": hooks }],
            "PostToolUseFailure": [{ "hooks": hooks }],
            "Stop": [{ "hooks": hooks }],
        }
    })
}

/// A path as one word of a shell command: in single quotes, a quote inside it closed, escaped, and opened again.
pub(crate) fn shell_word(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// `sv connect [TOOL] [--docker PATH] [--user UID:GID] [--keys DIR | --no-keys] [--notes DIR] [--newest]
/// [--tools [--rules DIR]] [--folder DIR] [--hook]`.
pub fn command(args: &[String]) -> Result<String> {
    let mut tool = None;
    let mut hook = false;
    let mut docker = None;
    let mut user = None;
    let mut keys = None;
    let mut notes = None;
    let mut folder = None;
    let mut rules = None;
    let (mut no_keys, mut newest, mut tools) = (false, false, false);
    let mut words = args.iter();
    while let Some(arg) = words.next() {
        match arg.as_str() {
            "--docker" => docker = Some(words.next().context("--docker needs docker's full path")?),
            "--user" => user = Some(words.next().context("--user needs UID:GID")?),
            "--keys" => {
                keys =
                    Some(words.next().context(
                        "--keys needs your key folder, such as \"$HOME/.config/stackvet\"",
                    )?)
            }
            "--notes" => notes = Some(words.next().context(
                "--notes needs your records folder for sv, such as \"$HOME/.local/state/stackvet\"",
            )?),
            "--folder" => {
                folder = Some(PathBuf::from(
                    words.next().context("--folder needs a folder")?,
                ))
            }
            "--hook" => hook = true,
            "--no-keys" => no_keys = true,
            "--newest" => newest = true,
            "--tools" => tools = true,
            "--rules" => {
                rules = Some(words.next().context(
                    "--rules needs the folder you downloaded Semgrep's rules to, such as \"$HOME/semgrep-rules\"",
                )?)
            }
            other if other.starts_with("--") => bail!("unknown option: {other}"),
            other => {
                tool = Some(Tool::named(other).with_context(|| {
                    format!(
                        "`{other}` is not a tool `sv connect` knows: give {}",
                        Tool::NAMES
                    )
                })?)
            }
        }
    }
    let folder = folder.unwrap_or_else(|| PathBuf::from("."));
    let folder = folder
        .canonical()
        .with_context(|| format!("{} is not a folder `sv` can open", folder.display()))?;
    if !folder.is_dir() {
        bail!("{} is not a folder", folder.display());
    }
    if hook {
        return hook_for(tool, docker.is_some(), &folder);
    }
    if rules.is_some() && !tools {
        bail!("--rules is for the outside tools: give it with --tools, which turns them on");
    }
    let runner = match docker {
        Some(docker) => {
            check_docker_on(docker, cfg!(windows))?;
            if let Some(user) = user {
                check_user(user)?;
            }
            let keys = match keys {
                Some(_) if no_keys => bail!(
                    "--keys gives the container your list of trusted keys and --no-keys leaves it out: give one of them"
                ),
                Some(keys) => Some(check_keys(keys)?),
                None if no_keys => None,
                // The list in the person's own key folder, when it is there (backlog 0831).
                None => match keys_here() {
                    KeysHere::Given(keys) => Some(keys),
                    _ => None,
                },
            };
            let notes = notes
                .map(|n| check_notes_on(n, cfg!(windows)))
                .transpose()?;
            Runner::Docker {
                docker: docker.clone(),
                user: user.cloned(),
                keys,
                notes,
                image: image_of(package(tools), VERSION, newest),
                rules: tools
                    .then(|| outside_tools::folder(rules.map(String::as_str), &folder))
                    .transpose()?,
            }
        }
        None => {
            if no_keys {
                bail!("--no-keys is for the container: give it with --docker");
            }
            if newest {
                bail!(
                    "--newest is for the container: give it with --docker. It chooses which image the settings start"
                );
            }
            if tools {
                bail!(
                    "--tools is for the container: give it with --docker, and the settings start the image that \
                     carries Semgrep and Bandit. A copy of `sv` installed on your computer runs the tools installed \
                     there when `--tools` is added after `mcp` in the settings"
                );
            }
            if user.is_some() {
                bail!("--user is for the container: give it with --docker");
            }
            if keys.is_some() {
                bail!(
                    "--keys is for the container: give it with --docker. A copy of `sv` installed on your computer \
                     reads your key folder itself"
                );
            }
            if notes.is_some() {
                bail!(
                    "--notes is for the container: give it with --docker. A copy of `sv` installed on your computer \
                     reaches its own records folder itself"
                );
            }
            if in_a_container() {
                bail!(
                    "this `sv` is running inside its container, so its own path means nothing to your \
                     AI coding tool. Give --docker with docker's full path on your computer (`which \
                     docker` prints it), for example: sv connect {}--docker /usr/local/bin/docker",
                    tool.map(|t| format!("{} ", tool_word(t)))
                        .unwrap_or_default()
                );
            }
            let program = lasting::this_program()
                .context("could not find where this copy of `sv` is")?
                .path;
            Runner::Installed(program)
        }
    };
    let printed = match tool {
        Some(tool) => block(tool, &runner, &folder),
        None => server(&runner, &folder),
    };
    let text = serde_json::to_string_pretty(&printed)?;
    Ok(format!("{text}\n"))
}

/// `sv connect claude --hook`: the hook block, for an `sv` installed on this computer, which the hook runs.
fn hook_for(tool: Option<Tool>, docker: bool, folder: &Path) -> Result<String> {
    if tool != Some(Tool::Claude) {
        bail!(
            "--hook prints Claude Code's hook, the one tool whose hook input is documented for it: give `claude`. Other \
             AI coding tools are not offered one yet"
        );
    }
    if docker || in_a_container() {
        bail!(
            "--hook is not offered for sv in its container yet: the hook runs sv after each of the tool's commands, and \
             needs a copy of sv installed on your computer (docs/INSTALL.md)"
        );
    }
    let program = lasting::this_program()
        .context("could not find where this copy of `sv` is")?
        .path;
    let text = serde_json::to_string_pretty(&hook_block(&program, folder))?;
    Ok(format!("{text}\n"))
}

/// What pasting the printed block would drop from the `stackvet` entry already in the tool's settings file in the
/// folder (backlog 0833): an `av proxy` wrapping, a mount, an environment variable, or another setting. `None` when
/// there is no such file or entry, no tool was named, or nothing would be dropped. `sv connect` still writes nothing:
/// this is said on standard error beside the block, so the person keeps what is there.
pub fn what_pasting_drops(args: &[String], printed: &str) -> Option<String> {
    let tool = args.iter().find_map(|a| Tool::named(a))?;
    if args.iter().any(|a| a == "--hook") {
        return None;
    }
    let folder = args
        .iter()
        .position(|a| a == "--folder")
        .and_then(|at| args.get(at + 1))
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    let file = tool.settings_file();
    let text = sv_frameworks::plain::read_to_string(folder.join(file)).ok()?;
    let servers = match tool {
        Tool::Claude | Tool::Cursor => "mcpServers",
        Tool::VsCode => "servers",
    };
    let Ok(there) = serde_json::from_str::<Value>(&text) else {
        return Some(format!(
            "{file} in the app's folder could not be read as plain JSON, so sv could not see whether it already starts \
             StackVet in a way of your own. Look at it before you paste: if it has a `stackvet` entry, keep what that \
             entry adds."
        ));
    };
    let there = there.get(servers)?.get("stackvet")?;
    let printed: Value = serde_json::from_str(printed).ok()?;
    let new = printed.get(servers)?.get("stackvet")?;
    let dropped = dropped_from(there, new);
    if dropped.is_empty() {
        return None;
    }
    Some(format!(
        "{file} in the app's folder already has a `stackvet` entry, and pasting this block over it would drop {}. To \
         keep them, change only what you meant to in the entry that is there, or put this block's arguments into it \
         by hand, keeping those. sv wrote nothing.",
        listed(&dropped)
    ))
}

/// "a", "a and b", "a, b, and c".
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// What `there`, an entry already in the settings, has that `new`, the printed one, does not.
fn dropped_from(there: &Value, new: &Value) -> Vec<String> {
    let strings = |entry: &Value, key: &str| -> Vec<String> {
        entry
            .get(key)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let command = |entry: &Value| {
        entry
            .get("command")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    };
    let (there_args, new_args) = (strings(there, "args"), strings(new, "args"));
    let mut dropped = Vec::new();
    let program = |c: &str| {
        let name = c
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(c)
            .to_ascii_lowercase();
        name.strip_suffix(".exe").map(str::to_owned).unwrap_or(name)
    };
    let there_command = command(there);
    if program(&there_command) == "av" && there_args.first().is_some_and(|a| a == "proxy") {
        dropped.push(
            "its `av proxy` wrapping, so AgentVet's pass-through would stop keeping its record of the tool's calls"
                .to_owned(),
        );
    } else if !there_command.is_empty() && there_command != command(new) {
        dropped.push(format!(
            "the program it starts the server with, `{there_command}`"
        ));
    }
    let flagged = |args: &[String], names: &[&str]| -> Vec<String> {
        let mut found = Vec::new();
        let mut words = args.iter();
        while let Some(word) = words.next() {
            if names.contains(&word.as_str()) {
                if let Some(value) = words.next() {
                    found.push(value.clone());
                }
            } else if let Some(value) = names
                .iter()
                .find_map(|n| word.strip_prefix(&format!("{n}=")))
            {
                found.push(value.to_owned());
            }
        }
        found
    };
    if there_args.iter().any(|a| a == "--tools") && !new_args.iter().any(|a| a == "--tools") {
        dropped.push("its `--tools` option, so the outside tools would not run".to_owned());
    }
    let mounts = ["-v", "--volume", "--mount"];
    let new_mounts = flagged(&new_args, &mounts);
    for mount in flagged(&there_args, &mounts) {
        if !new_mounts.contains(&mount) {
            dropped.push(format!("the mount `{mount}`"));
        }
    }
    let name = |v: &str| v.split('=').next().unwrap_or(v).to_owned();
    let env = ["-e", "--env"];
    let mut new_names: Vec<String> = flagged(&new_args, &env).iter().map(|v| name(v)).collect();
    if let Some(map) = new.get("env").and_then(Value::as_object) {
        new_names.extend(map.keys().cloned());
    }
    let mut there_names: Vec<String> = flagged(&there_args, &env).iter().map(|v| name(v)).collect();
    if let Some(map) = there.get("env").and_then(Value::as_object) {
        there_names.extend(map.keys().cloned());
    }
    there_names.sort();
    there_names.dedup();
    for variable in there_names {
        if !new_names.contains(&variable) {
            dropped.push(format!("the environment variable `{variable}`"));
        }
    }
    if let Some(map) = there.as_object() {
        for key in map.keys() {
            if !matches!(key.as_str(), "command" | "args" | "env" | "type")
                && new.get(key).is_none()
            {
                dropped.push(format!("its `{key}` setting"));
            }
        }
    }
    dropped
}

/// The line that says where the block goes, for standard error, so standard output is the block alone.
pub fn where_it_goes(args: &[String]) -> String {
    let said = where_it_goes_alone(args);
    // Which path to this `sv` the settings name, and why (backlog 0818): not for the container, which names docker.
    if args.iter().any(|a| a == "--docker") || in_a_container() {
        return said;
    }
    match lasting::this_program() {
        Ok(program) => format!("{said} {}", lasting::said(&program)),
        Err(_) => said,
    }
}

/// `where_it_goes`, without the sentence on which path to `sv` the settings name.
fn where_it_goes_alone(args: &[String]) -> String {
    if args.iter().any(|a| a == "--hook") {
        return "Add this to .claude/settings.local.json in the app's folder, under \"hooks\" with any hooks already \
                there, then restart Claude Code. It runs sv after each tool Claude Code uses, before each command \
                and file write, each time it is \
                about to ask your permission, and for each message it writes you, and records outside this folder \
                each command it ran, each file it wrote, and each thing it asked your permission for, with whether \
                that then ran (no file contents, output, or prompts; what a tool was to be given is cut short, \
                with any key cut out). With each it keeps the name of the permission mode Claude Code was in, so \
                nothing asked can be told from asking being off. Of a command that runs tests, a commit, or a push it \
                keeps whether it named which tests to run, and whether it ran in another folder than the app's, never \
                which folder. Before the first command or file write of a turn, \
                and at the turn's end, it reads the files git tracks in this folder, and keeps the names of those \
                that changed and never their contents; until the turn ends it keeps a fingerprint of each, outside \
                this folder. Before and after a command that runs `git commit` it asks git which commit this \
                folder stands at, and keeps that commit's name; it fetches nothing. After a `git push` \
                written so that the command ends without an error whatever the push did (piped into another \
                command, say), it also asks git whether one of this folder's notes of a remote's branch holds \
                that commit, and keeps a yes or a no; it asks no remote. Of a command left \
                running in the background it keeps that it was left running, since the hook runs when such a \
                command starts and not when it ends. Before a command or a file write it keeps a line saying \
                the tool went to make the call, so one you stop partway, after which no hook runs, still leaves \
                a line; sv prints nothing then and never stops the call. When a helper the tool started \
                makes a call, it keeps Claude Code's own id for that helper, never the helper's name or its \
                words. Of a message it keeps \
                only the kind of claim it made, such as that the \
                tests pass, never its words, and nothing for a message that made none; what you are shown is \
                unchanged. Nothing reads that record unless you run `sv report --hook-record` or \
                `av report --hook-record`."
            .to_owned();
    }
    let notes = args
        .iter()
        .position(|a| a == "--notes")
        .and_then(|at| args.get(at + 1))
        .map(|dir| {
            let dir = dir.trim_end_matches('/');
            format!(
                " With --notes, sv in the container notes where this app's build-loop record has got to in \
                 {dir}/{NOTES_DIR}, outside the app's folder. That folder must be there, and yours alone, before \
                 the tool starts the container: {}",
                make_notes(dir)
            )
        })
        .unwrap_or_default();
    let image = if asked(args, "--docker") {
        image_said(
            package(asked(args, "--tools")),
            VERSION,
            asked(args, "--newest"),
            &crate::doctor::version_line(),
        )
    } else {
        String::new()
    };
    let tools = if asked(args, "--docker") && asked(args, "--tools") {
        outside_tools::said()
    } else {
        String::new()
    };
    let keys = keys_said(args);
    let said = where_the_block_goes(args);
    let not_kept = if args.iter().any(|a| a == "--docker") {
        format!(" {NOT_KEPT_IN_A_CONTAINER} {WRITES_IN_THE_FOLDER}")
    } else {
        String::new()
    };
    said + &image + &tools + &keys + &not_kept + &notes
}

/// What `sv` in its container does not carry from one session to the next, said beside the settings that start it
/// that way (backlog 0729; design entry 0398, recommendation 2). The container is started with `--rm`, and is given
/// only the app's folder and what `--keys` and `--notes` mount. Said, and nothing more is mounted for it.
pub const NOT_KEPT_IN_A_CONTAINER: &str = "Two things do not carry over when sv runs this way, because each session \
     starts a fresh container that sees only your app's folder: history is not kept for runs made in the container, \
     even if you turned history on; and a report the container wrote in an earlier session is not offered again as \
     one sv wrote, so your AI coding tool asks for a new report each session. The report's files stay in your app's \
     folder either way.";

/// Why the settings give the container the app's folder to write and not only to read (backlog 0827): the guidance
/// describes `sv` as reading the app, and a session took the writable mount for a mistake. Said beside the settings.
pub const WRITES_IN_THE_FOLDER: &str = "The container may write into your app's folder, on purpose: StackVet writes \
     its report into a folder of its own there, `stackvet-report`, and the answers your AI tool records into \
     `security-notes.md`. It never changes your app's own code.";

/// The commands that make the folder of notes under `dir`, readable by the person alone.
fn make_notes(dir: &str) -> String {
    make_notes_on(dir, cfg!(windows))
}

/// `make_notes`, with whether this is Windows given. On Windows, PowerShell's command, which makes the folder under the
/// person's own profile folder, where only they and the computer's administrators can open it.
fn make_notes_on(dir: &str, windows: bool) -> String {
    if windows {
        let quoted = format!("'{}'", format!("{dir}\\{NOTES_DIR}").replace('\'', "''"));
        return format!("New-Item -ItemType Directory -Force -Path {quoted}");
    }
    let (dir, notes) = (shell_word(dir), shell_word(&format!("{dir}/{NOTES_DIR}")));
    format!("mkdir -p {notes} && chmod 700 {dir} {notes}")
}

fn where_the_block_goes(args: &[String]) -> String {
    match args.iter().find_map(|a| Tool::named(a)) {
        Some(tool) => format!(
            "Put this in {} in the app's folder, then restart your AI coding tool and ask it to list the \
             `stackvet_` tools. {OLDER}",
            tool.settings_file()
        ),
        None => "This is StackVet's MCP server for this folder, in no app's format: a local server that talks over \
                 standard input and output. Put its name, command, and arguments, exactly as printed, into your AI \
                 coding tool's MCP settings, in that tool's own way; then have it load them and list the `stackvet_` \
                 tools. "
            .to_owned()
            + OLDER,
    }
}

/// What `sv connect` adds for a tool that keeps one MCP setting for the whole account (backlog 0541): a server
/// started for an earlier app can still be running, and the tool talking to it.
pub const OLDER: &str = "Each app's folder has a StackVet server of its own. If your AI tool keeps one MCP setting for your \
     whole account, a server started for an earlier app may still be running: stop it (`docker ps` lists it, `docker \
     stop` stops it) or restart the tool, then check that `stackvet_status` names this folder.";

fn tool_word(tool: Tool) -> &'static str {
    match tool {
        Tool::Claude => "claude",
        Tool::VsCode => "vscode",
        Tool::Cursor => "cursor",
    }
}

/// `UID:GID`, two numbers, as `id -u` and `id -g` print them.
fn check_user(user: &str) -> Result<()> {
    let numbers = user.split_once(':').filter(|(u, g)| {
        !u.is_empty()
            && !g.is_empty()
            && u.bytes().all(|b| b.is_ascii_digit())
            && g.bytes().all(|b| b.is_ascii_digit())
    });
    if numbers.is_none() {
        bail!(
            "--user needs UID:GID, two numbers, such as 1000:1000 (`id -u` and `id -g` print yours)"
        );
    }
    Ok(())
}

/// The key folder as Docker is given it: a full path, without a trailing `/`, and holding no `:` or `,`, which Docker
/// reads as separators. Outside the container its list of trusted keys must be there already: Docker would make a folder
/// in its place. Inside, the person's folders cannot be seen, and the setup makes the file first.
fn check_keys(keys: &str) -> Result<String> {
    check_keys_on(keys, cfg!(windows))
}

/// `check_keys`, with whether this is Windows given, so the drive's colon is tested everywhere.
fn check_keys_on(keys: &str, windows: bool) -> Result<String> {
    let trimmed = keys.trim_end_matches(['/', '\\']);
    // On Windows a full path starts with its drive (`C:\Users\…`), whose colon Docker Desktop reads as part of the
    // path; past it, a colon is a separator there as everywhere.
    let drive = windows && !trimmed.starts_with('/') && is_drive_path(trimmed);
    if !trimmed.starts_with('/') && !drive {
        bail!(
            "--keys needs your key folder's full path, such as \"$HOME/.config/stackvet\" (the shell fills in \
             $HOME), not {keys}"
        );
    }
    let past_drive = if drive {
        trimmed.get(2..).unwrap_or_default()
    } else {
        trimmed
    };
    if past_drive.contains([':', ',']) {
        bail!(
            "--keys cannot name a folder whose path holds `:` or `,`, which Docker reads as separators: {keys}"
        );
    }
    let list = Path::new(trimmed).join(sv_check::signed::TRUSTED_FILE);
    if !in_a_container() && !list.is_file() {
        bail!(
            "{} is not there yet, and Docker would make a folder in its place. Make it first: mkdir -p {trimmed} && \
             chmod 700 {trimmed} && touch {}",
            list.display(),
            list.display()
        );
    }
    Ok(trimmed.to_owned())
}

/// The records folder as Docker is given it: a full path, without a trailing `/`, and holding no `:` or `,`. Outside
/// the container its folder of notes must be there already, a real folder and the person's alone: Docker would make
/// one in its place, as another user on Linux. Inside, the person's folders cannot be seen, and `where_it_goes` says
/// how to make it. On Windows (backlog 0728) a drive's path is taken too, and `av` on the computer must have a records
/// folder to read the notes from: it finds one where HOME, USERPROFILE, or XDG_STATE_HOME names one (backlog 0731).
fn check_notes_on(notes: &str, windows: bool) -> Result<String> {
    let trimmed = notes.trim_end_matches(['/', '\\']);
    // On Windows a full path starts with its drive, whose colon Docker Desktop reads as part of the path.
    let drive = windows && !trimmed.starts_with('/') && is_drive_path(trimmed);
    if !trimmed.starts_with('/') && !drive {
        let example = if windows {
            "\"$HOME\\.local\\state\\stackvet\" (PowerShell fills in $HOME)"
        } else {
            "\"$HOME/.local/state/stackvet\" (the shell fills in $HOME)"
        };
        bail!("--notes needs your records folder's full path, such as {example}, not {notes}");
    }
    if windows && !in_a_container() && av_record::hook_record::folder().is_none() {
        bail!(
            "--notes needs a records folder that `av report` on this computer reads, and `av` finds one only when \
             the HOME, USERPROFILE, or XDG_STATE_HOME setting names it, which none does here. Set XDG_STATE_HOME to \
             your user folder's .local\\state for your account, then name that folder's stackvet here"
        );
    }
    let past_drive = if drive {
        trimmed.get(2..).unwrap_or_default()
    } else {
        trimmed
    };
    if past_drive.contains([':', ',']) {
        bail!(
            "--notes cannot name a folder whose path holds `:` or `,`, which Docker reads as separators: {notes}"
        );
    }
    if in_a_container() {
        return Ok(trimmed.to_owned());
    }
    let folder = Path::new(trimmed).join(NOTES_DIR);
    let meta = std::fs::symlink_metadata(&folder);
    if !meta.as_ref().is_ok_and(|m| m.is_dir()) {
        bail!(
            "{} is not there yet as a folder of its own, and Docker would make one in its place. Make it first: {}",
            folder.display(),
            make_notes_on(trimmed, windows)
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.is_ok_and(|m| m.permissions().mode() & 0o077 != 0) {
            bail!(
                "{} can be read or written by others on this computer, and the notes are yours alone. Close it \
                 first: {}",
                folder.display(),
                make_notes(trimmed)
            );
        }
    }
    Ok(trimmed.to_owned())
}

/// Docker's path as the settings give it: a full one, since an app started from the Dock (or the Start menu) often
/// cannot find a bare `docker`. On Windows that is a path from a drive's root (`C:\Program Files\Docker\...\docker.exe`;
/// backlog 0375, ADR-153), and anywhere it may start with `/`.
fn check_docker_on(docker: &str, windows: bool) -> Result<()> {
    if docker.starts_with('/') || (windows && is_drive_path(docker)) {
        return Ok(());
    }
    if windows {
        bail!(
            "--docker needs docker's full path, such as \"C:\\Program Files\\Docker\\Docker\\resources\\bin\\docker.exe\" \
             (`where.exe docker` prints it), because an app started from the Start menu often cannot find a bare \
             `docker`"
        );
    }
    bail!(
        "--docker needs docker's full path, such as /usr/local/bin/docker (`which docker` prints it), because an \
         app started from the Dock often cannot find a bare `docker`"
    );
}

use sv_frameworks::paths::is_drive_path;

/// Docker marks every container with `/.dockerenv`.
pub fn in_a_container() -> bool {
    Path::new("/.dockerenv").exists() || std::env::var_os("SV_CONNECT_IN_CONTAINER").is_some()
}

pub mod lasting;
pub mod outside_tools;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lasting_tests;

#[cfg(test)]
mod windows_docker_tests;

#[cfg(test)]
mod windows_keys_tests;

#[cfg(test)]
mod notes_tests;

#[cfg(test)]
mod release_image_tests;
