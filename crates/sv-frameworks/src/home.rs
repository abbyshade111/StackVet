//! The folders `sv` and `av` keep things in outside an app's folder (backlog 0731): the config folder (keys, trusted
//! keys, the board link, the switch that turns history on), the state folder (`av`'s records), and the data folder
//! (history). Every reader goes through here, so each finds the same folder by the same rule.
//!
//! Each is its `XDG_*` setting when that names an absolute folder, or else a folder under the home folder:
//! `.config`, `.local/state`, or `.local/share`. The home folder is `HOME`, or, where `HOME` is not set, `USERPROFILE`:
//! a Windows account usually sets no `HOME`, and its profile folder (`C:\Users\name`) is where `.config` then goes, so
//! one guide names the same folders on every system (the owner's choice, 10 December 2026; ADR-153, Later, the same
//! day). A setting that is empty or names a relative folder is passed over: a relative folder would move with
//! whichever folder a command was started in.

use std::ffi::OsString;
use std::path::PathBuf;

/// The home folder: `HOME`, or `USERPROFILE` where `HOME` names no absolute folder. `None` when neither does.
pub fn folder() -> Option<PathBuf> {
    folder_from(&setting)
}

/// The config folder: `$XDG_CONFIG_HOME`, or `.config` under the home folder.
pub fn config() -> Option<PathBuf> {
    under_from(&setting, "XDG_CONFIG_HOME", &[".config"])
}

/// The state folder: `$XDG_STATE_HOME`, or `.local/state` under the home folder.
pub fn state() -> Option<PathBuf> {
    under_from(&setting, "XDG_STATE_HOME", &[".local", "state"])
}

/// The data folder: `$XDG_DATA_HOME`, or `.local/share` under the home folder.
pub fn data() -> Option<PathBuf> {
    under_from(&setting, "XDG_DATA_HOME", &[".local", "share"])
}

fn setting(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// The home folder from the settings `get` gives, so the rule is tried without changing this process's own.
pub(crate) fn folder_from(get: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    absolute(get, "HOME").or_else(|| absolute(get, "USERPROFILE"))
}

/// The folder an `XDG_*` setting names, or `parts` under the home folder.
pub(crate) fn under_from(
    get: &dyn Fn(&str) -> Option<OsString>,
    xdg: &str,
    parts: &[&str],
) -> Option<PathBuf> {
    absolute(get, xdg).or_else(|| {
        folder_from(get).map(|home| parts.iter().fold(home, |path, part| path.join(part)))
    })
}

fn absolute(get: &dyn Fn(&str) -> Option<OsString>, name: &str) -> Option<PathBuf> {
    get(name).map(PathBuf::from).filter(|p| p.is_absolute())
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod home_tests;
