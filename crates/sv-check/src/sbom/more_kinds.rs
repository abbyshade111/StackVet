//! What .NET, Dart, and Swift say they install, and the versions a Java or .NET build writes out when it has no lockfile
//! (backlog 0892; ADR-189). A lockfile gives what is installed; a build file gives what is asked for, which can bring a
//! finding and never a credit.

use super::{Component, Disagreement, Sbom, VersionSource, count};
use regex::Regex;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;
use sv_scan::ecosystems::{NUGET, PUB, SWIFT, UnreadDeclaration};

/// What a lockfile lists: packages at a version, and those with none that can be looked up.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Listed {
    pub pairs: Vec<(String, String)>,
    pub unversioned: Vec<String>,
}

impl Listed {
    fn add(&mut self, name: String, version: Option<&str>) {
        match version.map(str::trim).filter(|v| !v.is_empty()) {
            Some(version) => self.pairs.push((name, version.to_owned())),
            None => self.unversioned.push(name),
        }
    }

    fn tidy(mut self) -> Listed {
        self.unversioned.sort();
        self.unversioned.dedup();
        self.pairs.sort();
        self.pairs.dedup();
        self
    }
}

/// NuGet's `packages.lock.json`: each framework the project is built for, and what it installs for it. The app's own
/// projects are listed there too, and are not packages.
pub(super) fn from_nuget_lock(text: &str) -> Option<Listed> {
    let read: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let mut listed = Listed::default();
    for framework in read.get("dependencies")?.as_object()?.values() {
        for (name, entry) in framework.as_object()? {
            let kind = entry.get("type").and_then(|t| t.as_str()).unwrap_or("");
            if !kind.eq_ignore_ascii_case("project") {
                listed.add(name.clone(), entry.get("resolved").and_then(|v| v.as_str()));
            }
        }
    }
    Some(listed.tidy())
}

/// pub's `pubspec.lock`. What comes with the Dart or Flutter kit (`source: sdk`) has no version of its own.
pub(super) fn from_pubspec_lock(text: &str) -> Option<Listed> {
    let read = sv_yaml::parse(text).ok()?;
    let mut listed = Listed::default();
    let sv_yaml::Value::Map(packages) = read.get("packages")? else {
        return None;
    };
    for (name, entry) in packages {
        let word = |key: &str| entry.get(key).and_then(|v| v.text());
        match word("source") {
            Some("sdk") => {}
            Some("hosted") => listed.add(name.clone(), word("version")),
            _ => listed.add(name.clone(), None),
        }
    }
    Some(listed.tidy())
}

/// Swift's `Package.resolved`, in each of the forms Swift and Xcode have written. A package is named by its address with
/// no scheme, as OSV and package URLs name one. One held to a branch or a commit has no version.
pub(super) fn from_package_resolved(text: &str) -> Option<Listed> {
    let read: serde_json::Value = serde_json::from_str(text).ok()?;
    let pins = read
        .get("pins")
        .or_else(|| read.get("object")?.get("pins"))?
        .as_array()?;
    let mut listed = Listed::default();
    for pin in pins {
        let word = |key: &str| pin.get(key).and_then(|v| v.as_str());
        let address = word("location")
            .or_else(|| word("repositoryURL"))
            .and_then(swift_name);
        let version = pin.get("state").and_then(|s| s.get("version")?.as_str());
        match address {
            Some(name) => listed.add(name, version),
            // From a registry or a folder: nothing it could be looked up by.
            None => listed.add(
                word("identity").or_else(|| word("package"))?.to_owned(),
                None,
            ),
        }
    }
    Some(listed.tidy())
}

/// `https://github.com/apple/swift-nio.git` and `git@github.com:apple/swift-nio.git` as `github.com/apple/swift-nio`.
fn swift_name(address: &str) -> Option<String> {
    let address = address.trim();
    let rest = match address.split_once("://") {
        Some(("file", _)) => return None,
        Some((_, rest)) => rest.to_owned(),
        None if address.starts_with(['/', '.', '~']) => return None,
        None => address.replacen(':', "/", 1),
    };
    let (host, path) = rest.split_once('/')?;
    // A name or a key before the host is how somebody signs in, and never part of a package's name.
    let host = host.rsplit('@').next()?.split(':').next()?;
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    (host.contains('.') && !path.is_empty()).then(|| format!("{}/{path}", host.to_lowercase()))
}

static XML_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").expect("a valid pattern"));
/// An item with its attributes, and what is inside it when it is not closed at once.
static ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?s)<(PackageReference|PackageVersion|package)\s((?:[^>\x22']|\x22[^\x22]*\x22|'[^']*')*?)(?:/>|>(.*?)</(?:PackageReference|PackageVersion|package)>)",
    )
    .expect("a valid pattern")
});

fn attribute(item: &str, name: &str) -> Option<String> {
    static ATTRIBUTE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"([\w.:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).expect("a valid pattern")
    });
    ATTRIBUTE
        .captures_iter(item)
        .find(|c| c[1].eq_ignore_ascii_case(name))
        .and_then(|c| c.get(2).or_else(|| c.get(3)))
        .map(|m| m.as_str().trim().to_owned())
}

/// What a .NET project file, `packages.config`, or `Directory.Packages.props` names: each package, with its version as written.
fn dotnet_items(text: &str) -> Vec<(String, Option<String>)> {
    let text = XML_COMMENT.replace_all(text, "");
    ITEM.captures_iter(&text)
        .filter_map(|c| {
            let named = if &c[1] == "package" { "id" } else { "Include" };
            let name = attribute(&c[2], named).filter(|n| !n.is_empty())?;
            let inside = |tag: &str| {
                let body = c.get(3)?.as_str();
                let (_, rest) = body.split_once(&format!("<{tag}>"))?;
                Some(rest.split_once('<')?.0.trim().to_owned())
            };
            let version = ["VersionOverride", "Version"]
                .iter()
                .find_map(|v| attribute(&c[2], v).or_else(|| inside(v)));
            Some((name, version))
        })
        .collect()
}

/// The one version a .NET build asks for: `1.2.3`, which NuGet takes when nothing else asks for a later one, or `[1.2.3]`.
fn one_version(written: &str) -> Option<String> {
    let version = written
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(written)
        .trim();
    (version.starts_with(|c: char| c.is_ascii_digit())
        && !version.contains(['*', ',', '$', '(', ')', '[', ']']))
    .then(|| version.to_owned())
}

/// Reads one declaration of a kind the scan names and does not read itself. `false` when it is not of a kind read here, or
/// nothing in it says a version, and the caller says it was not read.
pub(super) fn read(
    app_dir: &Path,
    declared: &UnreadDeclaration,
    all: &[UnreadDeclaration],
    sbom: &mut Sbom,
) -> bool {
    let file = |path: &str| sv_frameworks::plain::read_to_string(app_dir.join(path)).ok();
    if declared.name == NUGET && said_by_another(app_dir, declared, all) {
        return true;
    }
    // A list of everything installed, which is a lockfile under another name.
    let config = declared.path.ends_with("packages.config");
    let lockfile = if config {
        Some(&declared.path)
    } else {
        declared.lockfile.as_ref()
    };
    let Some(lockfile) = lockfile else {
        return declared.name == NUGET && dotnet_asked_for(app_dir, declared, sbom);
    };
    // `packages.lock.json` holds one project's packages, and nothing in it says whose. Which of several in the folder is
    // left out of it cannot be told, so it is read once and each of the others is named.
    if sbom.lockfiles.contains(lockfile) {
        sbom.unread.push((
            declared.name.to_owned(),
            format!(
                "`{}` is in one folder with another project, and `{lockfile}` holds the packages of one of them, so those of the other \
                 may not be listed or compared with known vulnerabilities. Named `packages.<project>.lock.json`, each \
                 project has a lockfile of its own",
                declared.path
            ),
        ));
        return true;
    }
    let text = file(lockfile);
    let listed = text.as_deref().and_then(|text| match declared.name {
        _ if config => {
            let mut listed = Listed::default();
            for (name, version) in dotnet_items(text) {
                listed.add(name, version.as_deref());
            }
            Some(listed.tidy())
        }
        NUGET => from_nuget_lock(text),
        PUB => from_pubspec_lock(text),
        SWIFT => from_package_resolved(text),
        _ => None,
    });
    let not_read = |sbom: &mut Sbom, why: &str| {
        sbom.unread
            .push((declared.name.to_owned(), format!("`{lockfile}` {why}")));
        true
    };
    let Some(listed) = listed else {
        return declared.is_read()
            && not_read(
                sbom,
                "could not be read as a lockfile, so none of the packages in it is listed or compared with known \
                 vulnerabilities",
            );
    };
    if !listed.unversioned.is_empty() {
        let many = listed.unversioned.len();
        not_read(
            sbom,
            &format!(
                "holds {} from a repository, a folder, or a private list, with no version that can be looked up ({}), so {} \
                 not listed; the rest are",
                count(many, "package", "packages"),
                listed.unversioned.join(", "),
                if many == 1 { "it is" } else { "they are" },
            ),
        );
    }
    if listed.pairs.is_empty() {
        return !listed.unversioned.is_empty()
            || not_read(
                sbom,
                "lists no package but the app's own, so nothing here says what this project installs",
            );
    }
    sbom.lockfiles.push(lockfile.clone());
    if *lockfile != declared.path {
        sbom.disagreements.push(Disagreement {
            project: declared.name.to_owned(),
            manifest: declared.path.clone(),
            lockfile: lockfile.clone(),
            comparison: crate::manifest_lock::Comparison {
                whole: Some(format!(
                    "`sv` does not compare a file of this kind with its lockfile, so whether `{}` still asks for what `{lockfile}` \
                     has is not known",
                    declared.path
                )),
                ..Default::default()
            },
        });
    }
    add(sbom, declared.name, listed.pairs, VersionSource::Locked);
    true
}

/// Whether another file says all this one does: `Directory.Packages.props` holds versions for the projects below it, which
/// each say what they use, and a project beside a `packages.config` that names no package itself leaves that to it.
fn said_by_another(
    app_dir: &Path,
    declared: &UnreadDeclaration,
    all: &[UnreadDeclaration],
) -> bool {
    let (folder, name) = declared
        .path
        .rsplit_once('/')
        .unwrap_or(("", &declared.path));
    let project = |path: &str| path.ends_with("proj");
    if name == "Directory.Packages.props" {
        return all.iter().any(|d| {
            let below = folder.is_empty() || d.path.starts_with(&format!("{folder}/"));
            below && project(&d.path)
        });
    }
    let config = if folder.is_empty() {
        "packages.config".to_owned()
    } else {
        format!("{folder}/packages.config")
    };
    project(name)
        && all.iter().any(|d| d.path == config)
        && sv_frameworks::plain::read_to_string(app_dir.join(&declared.path))
            .is_ok_and(|text| dotnet_items(&text).is_empty())
}

fn add(sbom: &mut Sbom, kind: &str, pairs: Vec<(String, String)>, source: VersionSource) {
    sbom.components
        .extend(pairs.into_iter().map(|(name, version)| Component {
            name,
            version,
            ecosystem: kind.to_owned(),
            source,
        }));
}

/// The versions a .NET project with no lockfile writes out, its own or those `Directory.Packages.props` holds for it.
fn dotnet_asked_for(app_dir: &Path, declared: &UnreadDeclaration, sbom: &mut Sbom) -> bool {
    let read = |path: &str| {
        sv_frameworks::plain::read_to_string(app_dir.join(path))
            .ok()
            .map(|text| dotnet_items(&text))
    };
    let Some(items) = read(&declared.path) else {
        return false;
    };
    let mut folder = declared.path.rsplit_once('/').map(|(dir, _)| dir);
    let shared = loop {
        let path = folder.map_or("Directory.Packages.props".to_owned(), |dir| {
            format!("{dir}/Directory.Packages.props")
        });
        match (read(&path), folder) {
            (Some(items), _) => break items,
            (None, None) => break Vec::new(),
            (None, Some(dir)) => folder = dir.rsplit_once('/').map(|(up, _)| up),
        }
    };
    let (mut pairs, mut rest) = (Vec::new(), BTreeSet::new());
    for (name, own) in items {
        let version = own.or_else(|| {
            let same = shared.iter().find(|(n, _)| n.eq_ignore_ascii_case(&name));
            same.and_then(|(_, version)| version.clone())
        });
        match version.as_deref().and_then(one_version) {
            Some(version) => pairs.push((name, version)),
            None => {
                rest.insert(name);
            }
        }
    }
    if pairs.is_empty() {
        return false;
    }
    pairs.sort();
    pairs.dedup();
    sbom.unread.push((
        declared.name.to_owned(),
        asked_for_only(
            &declared.path,
            pairs.len(),
            &rest.into_iter().collect::<Vec<_>>(),
            "`dotnet restore --use-lock-file` writes `packages.lock.json`, which lists everything",
        ),
    ));
    add(sbom, declared.name, pairs, VersionSource::Declared);
    true
}

/// What a list made from a build file and no lockfile leaves out.
pub(super) fn asked_for_only(file: &str, listed: usize, rest: &[String], how: &str) -> String {
    let rest = if rest.is_empty() {
        String::new()
    } else {
        format!(
            " It also asks for {} at a range, or at a version `sv` cannot settle ({}), not listed.",
            count(rest.len(), "package", "packages"),
            rest.join(", ")
        )
    };
    format!(
        "`{file}` has no lockfile beside it, so {} listed at the version it asks for, and the packages {} in turn are not \
         listed or compared with known vulnerabilities.{rest} {how}",
        if listed == 1 {
            "one package is".to_owned()
        } else {
            format!("{listed} packages are")
        },
        if listed == 1 { "it needs" } else { "they need" },
    )
}

/// Every reader here on the same text, for the fuzzing target (`read_as_every_lockfile`).
pub(super) fn read_as_each(text: &str) {
    let _ = from_nuget_lock(text);
    let _ = from_pubspec_lock(text);
    let _ = from_package_resolved(text);
    for (_, version) in dotnet_items(text) {
        let _ = version.as_deref().and_then(one_version);
    }
}

#[cfg(test)]
#[path = "more_kinds_tests.rs"]
mod tests;
