//! Which version of a crate each of the app's own crates uses, when `Cargo.lock` has more than one (backlog 1028).
//!
//! `Cargo.lock` lists what each crate is built with, the app's own crates included, and gives a version wherever the
//! name alone would not settle it. So a file's crate settles which one its code calls. Where it does not, as when one
//! crate has two versions under names of its own, nothing is chosen.

use std::collections::{BTreeMap, BTreeSet};
use sv_scan::files::Listing;

/// The folder of each of the app's crates, with the versions of each dependency that `Cargo.lock` gives it.
#[derive(Debug, Default)]
pub struct Locked(BTreeMap<String, BTreeMap<String, BTreeSet<String>>>);

impl Locked {
    pub fn of(listing: &Listing) -> Locked {
        let read = |path: &str| {
            sv_frameworks::plain::read_to_string(listing.root.join(path))
                .ok()?
                .parse::<toml::Table>()
                .ok()
        };
        let mut out = Locked::default();
        let mut locks: BTreeMap<String, Option<toml::Table>> = BTreeMap::new();
        for project in sv_scan::ecosystems::detect_in(listing) {
            if project.name != "Rust" {
                continue;
            }
            let folder = (project.manifest.rsplit_once('/')).map_or("", |(folder, _)| folder);
            let lock = (project.lockfile).and_then(|file| {
                locks
                    .entry(file)
                    .or_insert_with_key(|path| read(path))
                    .as_ref()
            });
            let named = read(&project.manifest)
                .and_then(|m| Some(m.get("package")?.get("name")?.as_str()?.to_owned()));
            let uses = lock.zip(named).and_then(|(lock, name)| uses(lock, &name));
            // A crate nothing is known of is kept, so its files are not taken for those of the crate around it.
            out.0.insert(folder.to_owned(), uses.unwrap_or_default());
        }
        out
    }

    /// The version of `package` the code in `file` calls, when `Cargo.lock` gives its crate one and no more.
    pub fn version(&self, file: &str, package: &str) -> Option<&str> {
        let holds = |folder: &str| folder.is_empty() || file.starts_with(&format!("{folder}/"));
        // The innermost folder is the crate the file is part of.
        let (_, uses) = (self.0.iter())
            .filter(|(folder, _)| holds(folder))
            .max_by_key(|(folder, _)| folder.len())?;
        let versions = uses.get(package)?;
        (versions.len() == 1)
            .then(|| versions.first().map(String::as_str))
            .flatten()
    }
}

/// What the app's own crate `name` is built with. A package from a registry has a `source`, and the app's own has none.
fn uses(lock: &toml::Table, name: &str) -> Option<BTreeMap<String, BTreeSet<String>>> {
    let ours = |p: &&toml::Value| {
        p.get("name").and_then(toml::Value::as_str) == Some(name) && p.get("source").is_none()
    };
    let mut found = lock.get("package")?.as_array()?.iter().filter(ours);
    let (package, None) = (found.next()?, found.next()) else {
        return None;
    };
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for one in package.get("dependencies")?.as_array()? {
        // `name`, `name version`, or `name version (source)`. With no version, the name is that of one package only.
        let mut words = one.as_str()?.split_whitespace();
        if let (Some(name), Some(version)) = (words.next(), words.next()) {
            out.entry(name.to_owned())
                .or_default()
                .insert(version.to_owned());
        }
    }
    Some(out)
}

#[cfg(test)]
#[path = "locked_tests.rs"]
mod tests;
