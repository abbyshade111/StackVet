//! `sv doctor [PATH]`: is everything ready? (backlog 0217, part 3, narrowed as the owner chose on 9
//! October 2026).
//!
//! Setting up, a person finds out what is missing one failure at a time. This answers in plain
//! sentences, one line each: which `sv` this is and where its data is, whether the folder is in git,
//! whether `stackvet.toml` is there and reads, whether it says how to start the app, whether the
//! rules for the AI coding tool are where each tool reads them, and whether Docker can start it,
//! which is what `sv report --run` needs.
//!
//! # What it cannot say
//!
//! Whether this copy is the newest: that would mean asking the internet, and `sv` opens no network
//! connection of its own. And, run inside StackVet's container, whether Docker on the computer can
//! start the app: the container cannot see that, and says so rather than guess.
//!
//! # What it is worth
//!
//! Nothing, as evidence: it credits nothing and writes nothing. Each answer is only as good as the
//! piece of `sv` it asks, which is the same piece the real run uses: the git guard (ADR-032), the
//! manifest reader, the run plan, and Docker's own `docker info`.

use sv_frameworks::said;
use sv_report::told::{App, Said, Words, plain};
use sv_run::CannotRun;

mod hook;

/// How one answer came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ready,
    NotReady,
    /// `sv` could not find out, and says why rather than guess.
    CannotTell,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Ready => "ready",
            State::NotReady => "not ready",
            State::CannotTell => "can't tell",
        }
    }
}

/// One answer: what was asked, how it came out, and the sentence that says so.
#[derive(Debug, Clone)]
pub struct Line {
    pub topic: &'static str,
    pub state: State,
    /// In the pieces it is made of: the MCP server fences those that are the app's own text (ADR-066, ADR-197).
    pub said: Said,
}

fn line(topic: &'static str, state: State, said: impl Into<Said>) -> Line {
    Line {
        topic,
        state,
        said: said.into(),
    }
}

/// `sv --version`'s first line: this copy's version and the commit it was built from.
pub const VERSION_LINE: &str = concat!(
    "sv ",
    env!("SV_VERSION"),
    " (commit ",
    env!("SV_GIT_COMMIT"),
    ")"
);

/// In the container, the version line is the image's own build, which need not be the one on the computer (backlog 0826).
/// Said beside it, with how to tell a release from a build made between two (ADR-198).
pub const CONTAINER_BUILD: &str = " In StackVet's container this is the image's own build, which can differ from an sv \
                                   on your computer. A version with -dev in it was made from StackVet's newest code \
                                   between two releases, and what follows the + is its commit. A release has neither.";

/// What the answers depend on that is not the folder, given so a test can set each.
pub struct Asked<'a> {
    /// `sv --version`'s first line.
    pub version: &'static str,
    /// Where this copy reads its data, or why it found none.
    pub data: Result<std::path::PathBuf, String>,
    /// Whether `sv` is running inside a container (`/.dockerenv`).
    pub in_container: bool,
    /// Asks the container backend whether it can run anything (`docker info`).
    pub backend: &'a dyn Fn() -> Result<(), CannotRun>,
    /// Whether this copy was built for Windows, where the checks that start the app are untried (backlog 0510).
    pub windows: bool,
}

/// What `sv doctor` says on Windows beside its Docker line, and what the guide and the setup page say too
/// (backlog 0510; ADR-108, Later, 14 October 2026): the checks that start the app have never been tried there.
pub const WINDOWS_RUN_UNTRIED: &str = "The checks that start your app (`sv report --run`) have not been tried on a \
     Windows computer, even with Docker Desktop running. Without them, the report says which requirements only they \
     reach. A Mac or Linux computer, or a cloud runner, is the known way to run them.";

/// The answers for the app in `app_dir`, in the order a person sets things up.
pub fn answers(app_dir: &std::path::Path, asked: &Asked) -> Vec<Line> {
    let mut lines = Vec::new();
    lines.push(match &asked.data {
        Ok(dir) => line(
            "sv",
            State::Ready,
            said![
                "This is ",
                asked.version,
                ", reading its data from ",
                dir.display().to_string(),
                ". Whether a newer one is out is not asked: `sv` opens no network connection to find out.",
                if asked.in_container {
                    CONTAINER_BUILD
                } else {
                    ""
                },
            ],
        ),
        Err(why) => line(
            "sv",
            State::NotReady,
            said![
                "This is ",
                asked.version,
                ", and it found no data to read: ",
                why.clone(),
            ],
        ),
    });

    lines.push(match sv_check::git::ls_files(app_dir) {
        Some(files) => line(
            "git",
            State::Ready,
            said![
                "The folder is in git, with ",
                files.len(),
                if files.len() == 1 {
                    " file in it so far."
                } else {
                    " files in it so far."
                },
            ],
        ),
        None if let Some(why) = sv_check::git::not_asked(app_dir) => line(
            "git",
            State::NotReady,
            said![
                "The folder is in git, and ",
                why,
                ". Checks that read its history say so.",
            ],
        ),
        None => line(
            "git",
            State::NotReady,
            "git could not list the folder's files: either the folder is not in git yet, or git \
             is not installed. Some checks read the folder's history, which needs git: `git init` \
             in the folder starts it.",
        ),
    });

    let manifest = match sv_manifest::locate(app_dir) {
        Err(e) => {
            lines.push(line("stackvet.toml", State::NotReady, format!("{e:#}")));
            None
        }
        Ok(None) => {
            lines.push(line(
                "stackvet.toml",
                State::NotReady,
                "There is no stackvet.toml in the folder yet. It says what the app is and does; \
                 `sv init` prints the description of it to hand to your AI coding tool, which \
                 writes it; a tool connected to StackVet can call stackvet_spec for the same.",
            ));
            None
        }
        Ok(Some(located)) => match sv_manifest::Manifest::load(&located.path) {
            Ok(manifest) => {
                let mut said = said!["stackvet.toml is there and reads."];
                if let Some(note) = located.note() {
                    said.add(said![" ", note]);
                }
                lines.push(line("stackvet.toml", State::Ready, said));
                Some(manifest)
            }
            Err(e) => {
                lines.push(line(
                    "stackvet.toml",
                    State::NotReady,
                    said![
                        "stackvet.toml is there and does not read: ",
                        format!("{e:#}"),
                    ],
                ));
                None
            }
        },
    };

    lines.push(match &manifest {
        None => line(
            "how to start the app",
            State::CannotTell,
            "Whether stackvet.toml says how to start the app can't be told until it reads.",
        ),
        Some(manifest) => match sv_run::RunPlan::from_manifest(manifest, app_dir) {
            Ok(_) => line(
                "how to start the app",
                State::Ready,
                "stackvet.toml says how to start the app (`[stack.run]` names an image and a start \
                 command). Whether the app really starts that way is only known by starting it.",
            ),
            Err(why) => line("how to start the app", State::NotReady, why.said()),
        },
    });

    lines.push(rules_for_the_tool(app_dir));
    lines.extend(ai_tools_list(app_dir));
    lines.extend(hook::hook_program(app_dir));

    lines.push(if asked.in_container {
        line(
            "Docker",
            State::CannotTell,
            "This is `sv` inside StackVet's container, which cannot see whether Docker on your \
             computer can start the app. `sv report --run` needs StackVet installed on the \
             computer itself, not this container (the guide, \"Installing StackVet on your \
             computer, for `--run`\").",
        )
    } else {
        match (asked.backend)() {
            Ok(()) => line(
                "Docker",
                State::Ready,
                "Docker is running and runs Linux containers, so `sv report --run` can start the \
                 app.",
            ),
            // Installed and kept from this shell, as by an AI coding tool's sandbox (backlog 0544): what Docker can
            // do is not known from here, and "not ready" would send the person to install what they have.
            Err(
                why @ CannotRun::NoBackend {
                    unreachable: Some(_),
                    ..
                },
            ) => line("Docker", State::CannotTell, why.said()),
            Err(why) => line("Docker", State::NotReady, why.said()),
        }
    });
    if asked.windows {
        lines.push(line("on Windows", State::CannotTell, WINDOWS_RUN_UNTRIED));
    }
    lines
}

/// Whether the app's folder holds `sv`'s rules for the AI coding tool where each tool reads them
/// (backlog 0667). It reads and never writes: `sv rules`, run by the person, writes them (ADR-066,
/// ADR-144). It names files by their fixed names alone, never a folder's or a file's own text, and
/// says nothing about whether the rules are the newest, which it cannot tell without choosing them
/// again for the app.
fn rules_for_the_tool(app_dir: &std::path::Path) -> Line {
    const TOPIC: &str = "rules for the AI tool";
    let agents = app_dir.join("AGENTS.md");
    if std::fs::symlink_metadata(&agents).is_ok_and(|m| m.file_type().is_symlink()) {
        return line(
            TOPIC,
            State::CannotTell,
            "AGENTS.md is a link to somewhere else, and `sv` does not read through a link, so \
             whether it holds StackVet's rules can't be told.",
        );
    }
    let Ok(text) = sv_frameworks::plain::read_to_string(&agents) else {
        return line(
            TOPIC,
            State::NotReady,
            "There is no AGENTS.md, so an AI coding tool is not given StackVet's rules, nor told \
             to stop when StackVet is not connected. `sv rules` writes them into it.",
        );
    };
    if !text.contains(sv_frameworks::names::RULES_BEGIN)
        && !text.contains(sv_frameworks::names::OLD_RULES_BEGIN)
    {
        return line(
            TOPIC,
            State::NotReady,
            "AGENTS.md has no section of StackVet's rules for the AI coding tool. `sv rules` adds \
             it after what is there, which it leaves as it was.",
        );
    }
    let plan = sv_check::tool_files::plan(app_dir);
    let mut said = said!["AGENTS.md holds StackVet's rules for the AI coding tool."];
    let state = match &plan.claude {
        Some(sv_check::tool_files::Claude::Import { file, .. }) => {
            said.add(said![
                " But this project has ",
                *file,
                ", which does not bring AGENTS.md in, so Claude Code does not see the rules. `sv rules` adds the line \
                 that does.",
            ]);
            State::NotReady
        }
        _ => State::Ready,
    };
    for note in &plan.notes {
        said.add(said![" "]);
        said.add(note.clone());
    }
    line(TOPIC, state, said)
}

/// Where the rules for the AI tool name the list of approved AI tools.
pub const AI_TOOLS_FILE: &str = "docs/ai-tools.md";

/// Whether the list of approved AI tools is there when the app's rules ask for it (backlog 0828). The rule
/// `ai-tools-are-named-first` has the AI coding tool stop and ask the owner when `docs/ai-tools.md` is missing, and
/// nothing said so before the tool met it partway through a build. Answered only when the StackVet section of
/// AGENTS.md names the file, which is when the rule was given to this app; otherwise there is nothing to say.
fn ai_tools_list(app_dir: &std::path::Path) -> Option<Line> {
    const TOPIC: &str = "list of AI tools";
    let agents = app_dir.join("AGENTS.md");
    if std::fs::symlink_metadata(&agents).is_ok_and(|m| m.file_type().is_symlink()) {
        return None;
    }
    let text = sv_frameworks::plain::read_to_string(&agents).ok()?;
    let rules = [
        (
            sv_frameworks::names::RULES_BEGIN,
            sv_frameworks::names::RULES_END,
        ),
        (
            sv_frameworks::names::OLD_RULES_BEGIN,
            sv_frameworks::names::OLD_RULES_END,
        ),
    ]
    .iter()
    .find_map(|(begin, end)| {
        let start = text.find(begin)?;
        let rest = &text[start..];
        Some(rest.find(end).map_or(rest, |stop| &rest[..stop]))
    })?;
    if !rules.contains(AI_TOOLS_FILE) {
        return None;
    }
    let file = app_dir.join(AI_TOOLS_FILE);
    Some(
        if std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file()) {
            line(
                TOPIC,
                State::Ready,
                said![
                    AI_TOOLS_FILE,
                    " is there, which the rules for the AI tool ask it to read before using any AI tool.",
                ],
            )
        } else {
            line(
                TOPIC,
                State::NotReady,
                said![
                    "The rules for the AI tool say to use only the AI tools ",
                    AI_TOOLS_FILE,
                    " names, and to stop and ask you when it is missing, which it is. Write it before the build starts: \
                     which AI tools may be used on this app, and what kinds of data each may be given.",
                ],
            )
        },
    )
}

/// The answers as the terminal prints them.
pub fn text(app_dir: &std::path::Path, lines: &[Line]) -> String {
    plain(|out| write(out, &app_dir.display().to_string(), lines))
}

/// The same, into an answer for an AI coding tool, with the folder's name and each piece of the app's own text fenced.
pub fn write(out: &mut Words, folder: &str, lines: &[Line]) {
    out.say(&[
        &"Is everything ready for ",
        &App(folder),
        &"? Nothing was written, and no network connection was opened.\n\n",
    ]);
    for l in lines {
        // In a column: a word shorter than the longest is followed by what it lacks.
        let word = l.state.word();
        let pad = &"           "[word.len()..];
        out.say(&[&"  ", &word, &pad, &l.topic, &": ", &l.said, &"\n"]);
    }
    match lines.iter().filter(|l| l.state == State::NotReady).count() {
        0 => out.say(&[
            &"\nNothing above is missing. That says the setup is in place; it says nothing about \
              whether the app is secure, which only a check and its report can speak to.\n",
        ]),
        1 => out.say(&[&"\n1 thing above is not ready yet.\n"]),
        n => out.say(&[&"\n", &n, &" things above are not ready yet.\n"]),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "doctor/rules_tests.rs"]
mod rules_tests;

#[cfg(test)]
#[path = "doctor/windows_tests.rs"]
mod windows_tests;

#[cfg(test)]
#[path = "doctor/container_build_tests.rs"]
mod container_build_tests;

#[cfg(test)]
#[path = "doctor/unreachable_tests.rs"]
mod unreachable_tests;

#[cfg(test)]
#[path = "doctor/hook_tests.rs"]
mod hook_tests;
