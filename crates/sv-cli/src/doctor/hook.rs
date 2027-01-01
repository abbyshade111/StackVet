//! Whether the program the hook record's hook names is still there (backlog 0818).
//!
//! The hook `sv connect claude --hook` prints runs `sv` by a path. When that path stops leading to a program, as it
//! did when an upgrade removed the versioned folder a hook named, Claude Code reports the hook failing and carries on,
//! so the hook record stops growing, and a session after that looks in the record like one that did nothing. A record
//! that stopped and an agent that stopped look the same, so this asks the one thing that tells them apart from here:
//! whether the program is there. It reads Claude Code's two settings files in the app's folder and never writes. It
//! does not run the program, and cannot tell whether Claude Code runs the hook at all.

use super::{Line, State, line};
use crate::connect::lasting::versioned;
use serde_json::Value;
use std::path::{Path, PathBuf};
use sv_frameworks::paths::Canonical;
use sv_frameworks::said;
use sv_report::told::Said;

const TOPIC: &str = "hook";

/// The settings files Claude Code reads hooks from in a project, in the order a person is told to use them.
const SETTINGS: [&str; 2] = [".claude/settings.local.json", ".claude/settings.json"];

/// The answer about the hook, or `None` when neither settings file holds `sv`'s hook: it is not needed to use `sv`.
pub(super) fn hook_program(app_dir: &Path) -> Option<Line> {
    let mut found: Vec<(&'static str, String)> = Vec::new();
    for file in SETTINGS {
        let at = app_dir.join(file);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Some(line(
                TOPIC,
                State::CannotTell,
                said![
                    file,
                    " is a link to somewhere else, and `sv` does not read through a link, so whether the hook's \
                     program is there can't be told.",
                ],
            ));
        }
        let Ok(text) = sv_frameworks::plain::read_to_string(&at) else {
            continue;
        };
        if !text.contains("hook-record") {
            continue;
        }
        let Ok(settings) = serde_json::from_str::<Value>(&text) else {
            return Some(line(
                TOPIC,
                State::CannotTell,
                said![
                    file,
                    " mentions sv's hook but does not read as JSON, so Claude Code likely does not run it either; \
                     whether its program is there can't be told.",
                ],
            ));
        };
        for program in programs(&settings) {
            if !found.iter().any(|(_, p)| *p == program) {
                found.push((file, program));
            }
        }
    }
    let (file, program) = found.first()?.clone();
    // The program is named by the app's own settings, so it is the app's text (backlog 0818).
    let answer = |state: State, mut said: Said| {
        if found.len() > 1 {
            said.add(said![
                " The settings name ",
                found.len(),
                " programs for sv's hook; this answer is about the first.",
            ]);
        }
        Some(line(TOPIC, state, said))
    };
    let path = PathBuf::from(&program);
    if !path.is_absolute() {
        return answer(
            State::CannotTell,
            said![
                "The hook in ",
                file,
                " runs `",
                program,
                "` with no full path, so which program runs depends on the PATH Claude Code has, which `sv` cannot see \
                 from here.",
            ],
        );
    }
    if !path.is_file() {
        return answer(
            State::NotReady,
            said![
                "The hook in ",
                file,
                " runs ",
                program,
                ", which is not there, so Claude Code reports the hook failing and carries on, and the hook record has \
                 stopped growing: a session since then looks in the record like one that did nothing. An upgrade that \
                 removed the folder that program was in does this. `sv connect claude --hook` prints the hook again; \
                 replace the old one with it.",
            ],
        );
    }
    let lasting = versioned(&path).filter(|(lasting, _)| {
        lasting.canonical().ok().is_some() && lasting.canonical().ok() == path.canonical().ok()
    });
    let mut said = said!["The hook in ", file, " runs ", program];
    said.add(match lasting {
        Some((lasting, _)) => said![
            ", which is there, but in the folder for this one version, which the next upgrade removes; the hook would \
             then stop without a word. `sv connect claude --hook` prints one that names ",
            lasting.display().to_string(),
            " or the copy your PATH finds; replace the old one with it.",
        ],
        None => said![
            ", which is there. Whether Claude Code runs the hook is only known from the hook record growing.",
        ],
    });
    answer(State::Ready, said)
}

/// The program each of `sv`'s hook commands in `settings` runs: the first word of each command under `hooks` that
/// runs `hook-record`, as a shell reads it.
fn programs(settings: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let Some(events) = settings.get("hooks").and_then(Value::as_object) else {
        return out;
    };
    for groups in events.values().filter_map(Value::as_array) {
        for group in groups {
            for hook in group
                .get("hooks")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(command) = hook.get("command").and_then(Value::as_str)
                    && command.contains(" hook-record")
                    && let Some(program) = first_word(command)
                    && !out.contains(&program)
                {
                    out.push(program);
                }
            }
        }
    }
    out
}

/// The first word of a shell command: in single quotes, as `sv connect` writes it (a quote inside closed, escaped,
/// and opened again), in double quotes, or up to the first space.
pub(super) fn first_word(command: &str) -> Option<String> {
    let command = command.trim_start();
    let mut word = String::new();
    let mut chars = command.chars().peekable();
    while let Some(&c) = chars.peek() {
        match c {
            '\'' => {
                chars.next();
                loop {
                    match chars.next()? {
                        '\'' => break,
                        c => word.push(c),
                    }
                }
            }
            '"' => {
                chars.next();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => word.push(chars.next()?),
                        c => word.push(c),
                    }
                }
            }
            '\\' => {
                chars.next();
                word.push(chars.next()?);
            }
            c if c.is_whitespace() => break,
            c => {
                chars.next();
                word.push(c);
            }
        }
    }
    (!word.is_empty()).then_some(word)
}
