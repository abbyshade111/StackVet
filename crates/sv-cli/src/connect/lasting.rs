//! Which path to this copy of `sv` the settings `sv connect` prints should name: one that is still there after the
//! next upgrade (backlog 0818).
//!
//! Homebrew keeps each version in a folder of its own (`Cellar/sv/0.4.0/`) and links it into `bin/` and `opt/`; an
//! upgrade makes the next version's folder, moves the links, and its cleanup removes the old folder. Scoop does the
//! same with `apps/sv/<version>/`, its `current` link, and `scoop cleanup`. Resolving every link, as `sv connect` did
//! until 18 December 2026, gives the versioned folder, so a hook pasted as printed ran a program that was gone after
//! the next upgrade. Claude Code reports a failing hook and carries on, so the hook record quietly stopped growing.
//!
//! So the path printed is, in this order: the `sv` on the `PATH` that is this very program, as the `PATH` names it
//! (Homebrew's `bin/sv`, a link the upgrade moves); else the package manager's own lasting link to the versioned
//! folder (Homebrew's `opt/sv`, Scoop's `apps/sv/current`), when it leads to this very program; else the real place,
//! as before, which is right for a copy built with `cargo` or copied by hand.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use sv_frameworks::paths::Canonical;

/// Why the path printed was chosen, for the line on standard error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    /// The `sv` the `PATH` finds that is this program, by the name the `PATH` gives it.
    OnPath,
    /// The package manager's link that moves to each new version (`opt` for Homebrew, `current` for Scoop).
    Lasting(&'static str),
    /// The program's real place: nothing that lasts longer leads to it.
    Real,
}

/// A path to this program for settings to keep, and why it was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub path: PathBuf,
    pub chosen: Chosen,
}

/// The path for this running `sv`, from its real place and the `PATH` it was started with.
pub fn this_program() -> std::io::Result<Program> {
    let real = std::env::current_exe()?.canonical()?;
    Ok(choose(&real, std::env::var_os("PATH").as_deref()))
}

/// `this_program`, with the real place and the `PATH` given, so it is tested without installing anything.
pub fn choose(real: &Path, path_var: Option<&OsStr>) -> Program {
    let is_this = |candidate: &Path| candidate.canonical().is_ok_and(|c| c == real);
    if let (Some(name), Some(path_var)) = (real.file_name(), path_var) {
        for dir in std::env::split_paths(path_var) {
            // A folder named relative to wherever the tool happens to start means nothing in a settings file.
            if !dir.is_absolute() {
                continue;
            }
            let candidate = dir.join(name);
            // Only this very program: another program of the same name (runit's `sv`, on Linux) is not this one.
            if !is_this(&candidate) {
                continue;
            }
            // And not a versioned folder the `PATH` happens to name, when the package manager's lasting link leads
            // to the same program.
            let through_a_link =
                versioned(&candidate).is_some_and(|(lasting, _)| is_this(&lasting));
            if !through_a_link {
                return Program {
                    path: candidate,
                    chosen: Chosen::OnPath,
                };
            }
        }
    }
    if let Some((lasting, link)) = versioned(real)
        && is_this(&lasting)
    {
        return Program {
            path: lasting,
            chosen: Chosen::Lasting(link),
        };
    }
    Program {
        path: real.to_path_buf(),
        chosen: Chosen::Real,
    }
}

/// When `path` is inside a package manager's folder for one version, the same path through the package manager's
/// link that moves to each new version, and that link's name; otherwise `None`. Homebrew:
/// `<prefix>/Cellar/<name>/<version>/rest` is also `<prefix>/opt/<name>/rest`. Scoop:
/// `<root>/apps/<name>/<version>/rest` is also `<root>/apps/<name>/current/rest`. Only the shape is read here; whether
/// the link is there and leads to the same program is for the caller to ask.
pub fn versioned(path: &Path) -> Option<(PathBuf, &'static str)> {
    let parts: Vec<Component> = path.components().collect();
    for (at, part) in parts.iter().enumerate() {
        let Component::Normal(word) = part else {
            continue;
        };
        // Three parts after the marker at least: the package's name, its version, and something inside.
        if parts.len() < at + 4 {
            break;
        }
        let prefix: PathBuf = parts[..at].iter().collect();
        let name = parts[at + 1].as_os_str();
        let rest: PathBuf = parts[at + 3..].iter().collect();
        let version = parts[at + 2].as_os_str();
        if word == &OsStr::new("Cellar") {
            return Some((prefix.join("opt").join(name).join(rest), "opt"));
        }
        if word.eq_ignore_ascii_case("apps") && version != OsStr::new("current") {
            return Some((
                prefix.join("apps").join(name).join("current").join(rest),
                "current",
            ));
        }
    }
    None
}

/// The sentence for standard error saying which path the settings name and why (backlog 0818).
pub fn said(program: &Program) -> String {
    let path = program.path.display();
    match &program.chosen {
        Chosen::OnPath => format!(
            "They name sv as {path}, the copy your PATH finds, rather than the folder it really lives in, so an \
             upgrade that moves sv to a new folder does not leave them naming one that is gone."
        ),
        Chosen::Lasting(link) => format!(
            "They name sv as {path}, through the package manager's `{link}` link, which each upgrade moves to the new \
             version, rather than the folder for this version, which the next upgrade removes."
        ),
        Chosen::Real => format!(
            "They name sv at its real place, {path}: no copy on your PATH and no package manager's link leads to it. \
             If you move or delete that file, print these again."
        ),
    }
}
