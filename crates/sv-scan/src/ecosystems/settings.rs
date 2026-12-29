//! A `pyproject.toml` that holds settings for tools and asks for no package (backlog 1028).
//!
//! Taken for a project, it had `sv` say that nothing gives Python's versions, beside a `requirements.txt` that gives
//! every one. It is passed over only when another list of packages in its folder speaks for the folder: alone, it is the
//! one sign that the folder is Python, and leaving it out would make a list look whole that is not (ADR-037).

use super::{ECOSYSTEMS, EcosystemDef};
use std::path::Path;

pub(super) fn only_settings_beside_a_list(dir: &Path, eco: &EcosystemDef) -> bool {
    eco.manifest == "pyproject.toml"
        && ECOSYSTEMS.iter().any(|other| {
            other.name == eco.name
                && other.manifest != eco.manifest
                && dir.join(other.manifest).exists()
        })
        && sv_frameworks::plain::read_to_string(dir.join(eco.manifest))
            .is_ok_and(|text| only_settings(&text))
}

/// Whether the file has nothing but tools' settings, none of which names a package to install. One that cannot be read
/// as TOML is not known to.
fn only_settings(text: &str) -> bool {
    text.parse::<toml::Table>().is_ok_and(|file| {
        // `[project]`, `[build-system]`, and `[dependency-groups]` each say what to install.
        file.keys().all(|key| key == "tool") && !asks_for_packages(&toml::Value::Table(file))
    })
}

/// Tools have their own names for a list of packages (`dev-dependencies`, `extra-dependencies`, `requires`), so any name
/// like one counts.
fn asks_for_packages(value: &toml::Value) -> bool {
    // These say which version of a package another list may bring, and bring none.
    const LIMITS: &[&str] = &[
        "override-dependencies",
        "constraint-dependencies",
        "build-constraint-dependencies",
        "exclude-dependencies",
    ];
    match value {
        toml::Value::Table(table) => table.iter().any(|(key, inside)| {
            let is_a_list = key.contains("dependencies") || key.contains("requires");
            // A workspace is a project, whatever its members ask for, and so is one Poetry or Flit has a table for.
            let is_a_project = matches!(key.as_str(), "workspace" | "poetry" | "flit");
            (is_a_list && !LIMITS.contains(&key.as_str()))
                || is_a_project
                || asks_for_packages(inside)
        }),
        toml::Value::Array(all) => all.iter().any(asks_for_packages),
        _ => false,
    }
}
