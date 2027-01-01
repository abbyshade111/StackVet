//! `sv staged`: keys in what the next commit would add, said before it is made, and the git hook that asks (backlog 1095;
//! ADR-195). The looking is `sv_check::staged`. `sv` writes no hook: it prints one, and the person puts it in place.

use crate::connect::{in_a_container, lasting, shell_word};
use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use sv_check::staged::{Staged, look};

/// The hook git runs before it makes a commit.
const HOOK: &str = "pre-commit";

/// `sv staged [PATH] [--hook]`.
pub fn command(args: &[String]) -> Result<i32> {
    let app_dir = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    if !app_dir.is_dir() {
        bail!("{} is not a folder", app_dir.display());
    }
    if args.iter().any(|a| a == "--hook") {
        let (hook, how) = hook(&app_dir)?;
        // The hook alone on standard output, so that it can be sent to its file.
        print!("{hook}");
        eprintln!("{how}");
        return Ok(i32::from(sv_core::exit::CLEAN));
    }
    let rules = sv_check::secrets::SecretRules::shared().map_err(anyhow::Error::msg)?;
    let (said, status) = say(&look(&app_dir, rules));
    print!("{said}");
    Ok(i32::from(status))
}

/// What is printed, and the exit status. A key outranks what was not looked at.
fn say(looked: &Result<Staged, String>) -> (String, u8) {
    let staged = match looked {
        Ok(staged) => staged,
        Err(why) => {
            return (
                format!("StackVet did not look for keys in this commit: {why}.\n"),
                sv_core::exit::NOT_ASSESSED,
            );
        }
    };
    let mut out = String::new();
    let mut line = |text: &str| {
        out.push_str(text);
        out.push('\n');
    };
    if !staged.found.is_empty() {
        line("StackVet found what looks like a key in this commit:\n");
        for found in &staged.found {
            let at = found
                .line
                .map(|n| format!(", line {n}"))
                .unwrap_or_default();
            line(&format!("  {}{at}: {}", found.file, found.what));
        }
        line(
            "\nOnce a commit is shared, every copy of the repository holds what is in it. Take the key out and keep it \
             outside the code, in an environment variable or a file git ignores, then run `git add` again. To take a \
             whole file out of this commit, run `git rm --cached` and its name, and name it in .gitignore.\n\
             If it is not a key, `git commit --no-verify` makes this one commit without asking any hook.",
        );
    } else if staged.files > 0 {
        let files = match staged.files {
            1 => "the 1 file".to_owned(),
            n => format!("the {n} files"),
        };
        line(&format!(
            "StackVet found no key it knows the shape of in the lines this commit adds to {files} it read."
        ));
    } else if staged.not_read.is_empty() {
        line("This commit adds no lines, so there was nothing to look for keys in.");
    }
    match staged.held_before {
        0 => {}
        1 => line(
            "One key in a line it changes is in the last commit already, so this commit does not add it. `sv check` lists it.",
        ),
        n => line(&format!(
            "{n} keys in lines it changes are in the last commit already, so this commit does not add them. `sv check` \
             lists them."
        )),
    }
    if !staged.not_read.is_empty() {
        line("StackVet did not look for keys in:");
        for what in &staged.not_read {
            line(&format!("  {what}"));
        }
    }
    let status = if !staged.found.is_empty() {
        sv_core::exit::ATTENTION
    } else if !staged.not_read.is_empty() {
        sv_core::exit::NOT_ASSESSED
    } else {
        sv_core::exit::CLEAN
    };
    (out, status)
}

/// The hook for the repository `app_dir` is in, and how to put it in place.
fn hook(app_dir: &Path) -> Result<(String, String)> {
    if in_a_container() {
        bail!(
            "--hook is not offered for sv in its container: git runs the hook on your computer, which needs a copy of sv \
             installed there (docs/INSTALL.md)"
        );
    }
    let program = lasting::this_program()
        .context("could not find where this copy of `sv` is")?
        .path;
    let text = hook_text(&program);
    let place = sv_check::git::hook_path(app_dir, HOOK)
        .with_context(|| format!("{} is not in a git repository", app_dir.display()))?;
    let place = app_dir.join(place);
    let how = match std::fs::read_to_string(&place) {
        Ok(there) if there == text => format!("It is in place already, at {}.", place.display()),
        // Anything there, and anything that cannot be read, is somebody's.
        _ if std::fs::symlink_metadata(&place).is_ok() => format!(
            "There is a hook at {} already, which this must not replace. Add the lines after the first to it, above \
             any line that ends it.",
            place.display()
        ),
        _ => {
            let word = shell_word(&place.display().to_string());
            let folder = place.parent().unwrap_or(app_dir);
            format!(
                "To put it in place, run this in the same folder{}:\n\n  mkdir -p {} && {} staged --hook > {word} && \
                 chmod +x {word}\n\nEach copy of the repository needs its own.",
                if cfg!(windows) { ", in Git Bash" } else { "" },
                shell_word(&folder.display().to_string()),
                shell_word(&program.display().to_string()),
            )
        }
    };
    Ok((text, how))
}

/// The hook itself. It names `sv` by its whole path, since a program with windows that makes commits often has a `PATH`
/// without it, and keeps the exit status by hand, since some tools run a hook so that any other than 0 ends it.
fn hook_text(program: &Path) -> String {
    format!(
        "#!/bin/sh\n\
         # Looks for keys in what this commit would add, with StackVet (printed by `sv staged --hook`).\n\
         # A key stops the commit. What could not be looked at is named, and does not stop it.\n\
         {} staged && looked=0 || looked=$?\n\
         case $looked in\n\
         0 | 2) ;;\n\
         1) exit 1 ;;\n\
         *) echo \"StackVet could not run, so nothing looked for keys in this commit.\" >&2 ;;\n\
         esac\n",
        shell_word(&program.display().to_string())
    )
}

#[cfg(test)]
#[path = "staged_tests.rs"]
mod tests;
