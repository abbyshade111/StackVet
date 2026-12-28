//! Which folder of downloaded vulnerability data a command compares the app's packages with (backlog 0893, ADR-179): the one
//! named for this run, or else the person's default. The default is the setting `SV_ADVISORY_DIR`, or else the first line of
//! the file `advisory-folder` in the `stackvet` config folder, which `sv` only reads.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The setting that names the default folder.
pub const VARIABLE: &str = "SV_ADVISORY_DIR";
/// The file in the config folder whose first line names it.
pub const FILE: &str = "advisory-folder";

/// A folder to compare with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvisoryFolder {
    pub path: PathBuf,
    /// Not named for this run, so nobody may have looked at it for months: one that has grown old credits nothing.
    pub by_default: bool,
}

/// What a command has to compare with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chosen {
    Folder(AdvisoryFolder),
    /// No folder was named for this run, and there is no default.
    None,
    /// There is a default that cannot be used, and why, as a sentence.
    Unusable(String),
}

impl Chosen {
    /// The folder, and what to say when there is none to use: `none` when no default was set, or what is wrong with it.
    pub fn or_say(self, none: &str) -> (Option<AdvisoryFolder>, String) {
        match self {
            Self::Folder(folder) => (Some(folder), String::new()),
            Self::None => (None, none.to_owned()),
            Self::Unusable(why) => (None, why),
        }
    }
}

/// The folder `named` for this run, or the person's default when there is none.
pub fn choose(app_dir: &Path, named: Option<PathBuf>) -> Chosen {
    if let Some(path) = named {
        return Chosen::Folder(AdvisoryFolder {
            path,
            by_default: false,
        });
    }
    // The person's own default is no part of this crate's tests, which assemble reports inside their own process.
    if cfg!(test) {
        return Chosen::None;
    }
    the_default(app_dir, std::env::var_os(VARIABLE), file())
}

/// The person's default, from the setting's value and the file that may name it.
fn the_default(app_dir: &Path, setting: Option<OsString>, file: Option<PathBuf>) -> Chosen {
    if let Some(path) = setting.filter(|v| !v.is_empty()) {
        return default_folder(app_dir, PathBuf::from(path), &format!("`{VARIABLE}`"));
    }
    let Some(file) = file else {
        return Chosen::None;
    };
    let said = format!("`{}`", file.display());
    match std::fs::read_to_string(&file) {
        Ok(text) => match named_in(&text, sv_frameworks::home::folder()) {
            Some(path) => default_folder(app_dir, path, &said),
            None => Chosen::Unusable(format!(
                "The first line of {said} does not name a folder by its whole path, or by one that starts with `~/`."
            )),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Chosen::None,
        Err(e) => Chosen::Unusable(format!(
            "{said}, which names the default folder of downloaded vulnerability data, could not be read ({e})."
        )),
    }
}

/// The file that names the default folder, whether or not it is there.
pub fn file() -> Option<PathBuf> {
    Some(
        sv_frameworks::home::config()?
            .join(sv_frameworks::names::CONFIG_DIR)
            .join(FILE),
    )
}

/// The folder the first line of `text` names: a whole path, or one under the home folder.
fn named_in(text: &str, home: Option<PathBuf>) -> Option<PathBuf> {
    // Windows' Notepad may put a mark before the first letter, which no path starts with.
    let line = text.trim_start_matches('\u{feff}').lines().next()?.trim();
    let path = match line.strip_prefix("~/").or_else(|| line.strip_prefix("~\\")) {
        Some(under) => home?.join(under),
        None => PathBuf::from(line),
    };
    path.is_absolute().then_some(path)
}

/// The default folder `named_by` names, when it is a folder outside the app being checked: what is in the app is written by the
/// AI coding tool whose work is checked, and records about nothing would earn it a clean comparison.
fn default_folder(app_dir: &Path, path: PathBuf, named_by: &str) -> Chosen {
    let Ok(whole) = sv_frameworks::paths::canonical(&path) else {
        return Chosen::Unusable(format!(
            "{named_by} names {} as the default folder of downloaded vulnerability data, and there is no such folder.",
            path.display()
        ));
    };
    if !whole.is_dir() {
        return Chosen::Unusable(format!(
            "{named_by} names {} as the default folder of downloaded vulnerability data, and it is not a folder.",
            path.display()
        ));
    }
    if sv_frameworks::paths::canonical(app_dir).is_ok_and(|app| whole.starts_with(app)) {
        return Chosen::Unusable(format!(
            "{named_by} names {} as the default folder of downloaded vulnerability data, and it is inside the app being \
             checked, where the tool that writes the app could write it too. Keep the default folder outside your apps, or \
             name this one for a run with --advisories.",
            path.display()
        ));
    }
    Chosen::Folder(AdvisoryFolder {
        path,
        by_default: true,
    })
}

/// How to set the default folder, for a command that found none.
pub fn how_to_set() -> String {
    let file = file().map_or_else(
        || format!("~/.config/{}/{FILE}", sv_frameworks::names::CONFIG_DIR),
        |file| file.display().to_string(),
    );
    format!(
        "To name the folder once and for all, write its whole path as the first line of the file {file}."
    )
}

#[cfg(test)]
#[path = "advisory_folder_tests.rs"]
mod tests;
