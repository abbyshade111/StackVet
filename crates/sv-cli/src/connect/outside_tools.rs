//! `sv connect --docker PATH --tools [--rules DIR]`: settings that start the image that carries Semgrep and Bandit, give
//! it the folder of Semgrep's rules read-only, and turn the tools on (backlog 1015, ADR-182). `sv` downloads no rules: the
//! person does, beforehand, and this looks whether they are there.
//!
//! What a folder of rules could fake: rules that match nothing look like a clean run. Inside the container the app's
//! folder and the rules' have different names, so `sv` there cannot tell that one is in the other. This can, and refuses
//! a folder or a file of rules that is really inside the app. Where this `sv` is itself in its container it sees only
//! the names it was given, and goes by those.

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::path::Path;
use sv_frameworks::paths::{Canonical, is_drive_path};

/// Where the image looks for the rules: what its `SV_SEMGREP_RULES` says (`tools-image/Dockerfile`).
pub const CONTAINER_RULES: &str = "/semgrep-rules";

/// The folder README.md has the person download the rules to, under their home folder.
const RULES_FOLDER: &str = "semgrep-rules";

/// Each file of rules, by its name, with the address it is downloaded from.
pub fn files() -> Result<BTreeMap<String, String>> {
    let adapters = sv_check::adapters::Adapters::load(&crate::adapters_path())?;
    Ok(adapters
        .all()
        .iter()
        .filter_map(|a| a.rules_files.as_ref())
        .flat_map(|r| {
            r.files
                .iter()
                .map(|(pack, file)| (file.clone(), format!("{}{pack}", r.fetch)))
        })
        .collect())
}

/// The folder of rules the settings give the container for the app in `app`: the one named, or the one README.md has the
/// person make, where this `sv` can see it.
pub fn folder(named: Option<&str>, app: &Path) -> Result<String> {
    let seen = !super::in_a_container();
    let own = sv_frameworks::home::folder()
        .filter(|_| seen)
        .map(|home| home.join(RULES_FOLDER).display().to_string());
    let rules = named
        .map(str::to_owned)
        .or(own)
        .context(
            "--tools needs the folder you downloaded Semgrep's rules to, which this sv cannot see for itself: name it \
             with --rules, such as --rules \"$HOME/semgrep-rules\"",
        )?;
    let rules = check_path_on(&rules, cfg!(windows))?;
    if Path::new(&rules).starts_with(app) {
        bail!("{}", inside_the_app(&rules));
    }
    if seen {
        check_files(Path::new(&rules), app)?;
    }
    Ok(rules)
}

/// The folder as Docker is given it: a full path, without a trailing `/`, and holding no `:` or `,` past a Windows drive.
pub(super) fn check_path_on(rules: &str, windows: bool) -> Result<String> {
    let trimmed = rules.trim_end_matches(['/', '\\']);
    let drive = windows && !trimmed.starts_with('/') && is_drive_path(trimmed);
    if !trimmed.starts_with('/') && !drive {
        bail!(
            "--rules needs the full path of the folder you downloaded Semgrep's rules to, such as \
             \"$HOME/semgrep-rules\" (the shell fills in $HOME), not {rules}"
        );
    }
    let past_drive = if drive {
        trimmed.get(2..).unwrap_or_default()
    } else {
        trimmed
    };
    if past_drive.contains([':', ',']) {
        bail!(
            "--rules cannot name a folder whose path holds `:` or `,`, which Docker reads as separators: {rules}"
        );
    }
    Ok(trimmed.to_owned())
}

/// Whether every file of rules is in the folder, and none is really the app's own.
fn check_files(rules: &Path, app: &Path) -> Result<()> {
    let mut missing = Vec::new();
    for (file, address) in files()? {
        let path = rules.join(&file);
        if !path.is_file() {
            missing.push(format!("{file}, from {address}"));
        } else if path
            .canonical()
            .with_context(|| format!("{} could not be opened", path.display()))?
            .starts_with(app)
        {
            bail!("{}", inside_the_app(&path.display().to_string()));
        }
    }
    if !missing.is_empty() {
        bail!(
            "Semgrep in the container reads its rules from files you download beforehand, and these are not in {}: \
             {}. Save each there under that name, then run this again. sv downloads nothing itself; README.md, \"From \
             inside your AI coding tool\", has one command that fetches them all",
            rules.display(),
            missing.join("; ")
        );
    }
    Ok(())
}

fn inside_the_app(rules: &str) -> String {
    format!(
        "{rules} is inside the app, where the tool that writes the app could have written the rules too. Keep them in \
         a folder outside your apps, and name it with --rules"
    )
}

/// What the line beside the settings says of the tools.
pub fn said() -> String {
    let unseen = if super::in_a_container() {
        " sv in its container cannot see that folder, so look that the rules are in it before the tool starts: with a \
         file missing, the report says that Semgrep did not run, and which file it was."
    } else {
        ""
    };
    format!(
        " With --tools, that image also carries Semgrep and Bandit, other people's tools, and your AI coding tool's \
         checks run them, still with no network. The container is given your folder of Semgrep's rules, \
         read-only.{unseen} The rules change only when you download them again. Semgrep takes about half a minute on a \
         small app: if a check says it was stopped, add \"--time-limit\" and \"120\" after \"--tools\" in the settings."
    )
}

#[cfg(test)]
#[path = "outside_tools_tests.rs"]
mod outside_tools_tests;
