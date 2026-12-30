//! What Checkov and kube-linter did not look at, known from each one's own list of what it read (backlog 1040; ADR-157,
//! Later, 30 December 2026). Each passes over a manifest it cannot take in, or one object of it, and exits as if it had
//! read it all. Checkov writes a CycloneDX report beside its findings, which names every object it read, the ones it has no
//! check for among them. kube-linter is run once more with one check that finds something in every object. `cv` reads the
//! same manifests itself, so it knows which objects should be there, and what is not named is said.
//!
//! What a tool says it could not read is not used: that shows only the faults it noticed.

use crate::tools::{known_to_checkov, names_not_known};
use cv_rules::kubernetes::Object;
use serde_json::Value;
use std::path::Path;
use sv_check::adapters::Adapter;

/// The check of `cv`'s own that lists what kube-linter loaded (`list_settings` in `data/cv-adapters.json`).
const LISTING_CHECK: &str = "cv-read";

/// How Checkov's names for what it read begin, after the kind of file: what `--repo-id` in the same data says.
const CHECKOV_REPO: &str = "/cv/files/";

/// One object a tool names as read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Named {
    file: String,
    kind: String,
    namespace: String,
    name: String,
}

/// What a tool's own list says it read.
#[derive(Debug, Default)]
struct Listed {
    objects: Vec<Named>,
    /// What Checkov names of a Dockerfile, each beginning with the file's name and a slash. kube-linter reads none.
    of_dockerfiles: Vec<String>,
}

/// What the files were that a tool was handed, of the kinds its list can be held to.
pub struct Handed<'a> {
    pub manifests: &'a [String],
    pub dockerfiles: &'a [String],
}

/// What the report says of the objects and the Dockerfiles handed to a tool that its own list does not name. Nothing for a
/// tool that writes no such list.
///
/// A Terraform plan is not compared: Checkov names a plan's resources only where it has a check for them, so one it read
/// can go unnamed.
pub fn passed_over(
    adapter: &Adapter,
    folder: &Path,
    handed: &Handed<'_>,
    list: Option<&str>,
) -> Vec<String> {
    let read: fn(&Value) -> Option<Listed> = match adapter.id.as_str() {
        "checkov" => by_checkov,
        "kube-linter" => by_kube_linter,
        _ => return Vec::new(),
    };
    if handed.manifests.is_empty() && handed.dockerfiles.is_empty() {
        return Vec::new();
    }
    let parsed = list.and_then(|text| serde_json::from_str::<Value>(text).ok());
    let Some(listed) = parsed.as_ref().and_then(read) else {
        let mut said = vec![format!(
            "{} did not write the list of what it read, so what it passed over is not known",
            adapter.name
        )];
        said.extend(names_not_known(adapter, handed.dockerfiles));
        return said;
    };
    let mut said = Vec::new();
    let missed: Vec<String> = handed
        .manifests
        .iter()
        .filter_map(|file| missed_in(folder, file, &listed.objects))
        .collect();
    if !missed.is_empty() {
        said.push(format!(
            "{} passes over a Kubernetes object it cannot take in and says nothing of it, and its own list of what it read \
             leaves out what is in these files, so finding nothing there is not a clean result: {}",
            adapter.name,
            missed.join(", ")
        ));
    }
    let not_named: Vec<String> = handed
        .dockerfiles
        .iter()
        .filter(|file| {
            let begins = format!("{file}/");
            !listed.of_dockerfiles.iter().any(|n| n.starts_with(&begins))
        })
        .cloned()
        .collect();
    said.extend(names_not_known(adapter, &not_named));
    let unexplained: Vec<&str> = not_named
        .iter()
        .map(String::as_str)
        .filter(|file| known_to_checkov(file))
        .collect();
    if !unexplained.is_empty() {
        said.push(format!(
            "{}'s own list of what it read leaves out these Dockerfiles, so finding nothing in them is not a clean result: {}",
            adapter.name,
            unexplained.join(", ")
        ));
    }
    said
}

/// The file, when an object in it is not among those named, with how many when it is not every one.
fn missed_in(folder: &Path, file: &str, named: &[Named]) -> Option<String> {
    let objects = sv_frameworks::plain::read_to_string(folder.join(file))
        .map_err(|e| e.to_string())
        .and_then(|text| cv_rules::kubernetes::objects(&text));
    let objects = match objects {
        Ok(objects) => objects,
        Err(e) => return Some(format!("{file} (cv could not read it again: {e})")),
    };
    let missed = not_named(&objects, named.iter().filter(|n| n.file == file));
    match missed {
        0 => None,
        all if all == objects.len() => Some(file.to_owned()),
        some => Some(format!("{file} ({some} of its {} objects)", objects.len())),
    }
}

/// How many of a file's objects are not among those a tool names in it.
fn not_named<'n>(objects: &[Object], named: impl Iterator<Item = &'n Named>) -> usize {
    let mut left: Vec<&Named> = named.collect();
    let same = |object: &Object, named: &Named| {
        object.kind.as_deref() == Some(&named.kind)
            && namespace(object.namespace.as_deref()) == namespace(Some(&named.namespace))
    };
    let (with_a_name, without): (Vec<&Object>, Vec<&Object>) =
        objects.iter().partition(|object| object.name.is_some());
    let mut missed = with_a_name
        .iter()
        .filter(|object| {
            !left
                .iter()
                .any(|n| same(object, n) && object.name.as_deref() == Some(&n.name))
        })
        .count();
    // One with no name (`generateName`) is known only by its kind, so it is held to a name no other object has.
    left.retain(|n| {
        !with_a_name
            .iter()
            .any(|object| same(object, n) && object.name.as_deref() == Some(&n.name))
    });
    for object in without {
        match left.iter().position(|n| same(object, n)) {
            Some(at) => {
                left.remove(at);
            }
            None => missed += 1,
        }
    }
    missed
}

/// An object that names no namespace goes in the one called `default`, which is how Checkov writes it. It writes one
/// left empty as `None`.
fn namespace(written: Option<&str>) -> &str {
    match written {
        None | Some("" | "None") => "default",
        Some(name) => name,
    }
}

/// kube-linter's JSON report of the listing run: one finding for each object it loaded.
fn by_kube_linter(report: &Value) -> Option<Listed> {
    // With nothing found the list is `null`, which names nothing; with no such key it is not that report.
    let found = report.get("Reports")?.as_array().into_iter().flatten();
    let objects = found
        .filter(|one| one["Check"] == LISTING_CHECK)
        .filter_map(|one| {
            let object = &one["Object"]["K8sObject"];
            Some(Named {
                file: as_handed(one["Object"]["Metadata"]["FilePath"].as_str()?),
                kind: object["GroupVersionKind"]["Kind"].as_str()?.to_owned(),
                namespace: object["Namespace"].as_str().unwrap_or_default().to_owned(),
                name: object["Name"].as_str().unwrap_or_default().to_owned(),
            })
        })
        .collect();
    Some(Listed {
        objects,
        of_dockerfiles: Vec::new(),
    })
}

/// Checkov's CycloneDX report: a component for each object of a manifest and each instruction of a Dockerfile it read,
/// whose package address holds the file, as `pkg:kubernetes/cv/files/k8s/web.yaml/Deployment.default.web@sha1:...`.
fn by_checkov(report: &Value) -> Option<Listed> {
    if report["bomFormat"] != "CycloneDX" {
        return None;
    }
    let mut listed = Listed::default();
    // With nothing read there may be no components at all, and then nothing is named.
    for component in report["components"].as_array().into_iter().flatten() {
        let Some(address) = component["purl"].as_str() else {
            continue;
        };
        let address = address.rsplit_once("@sha1:").map_or(address, |(a, _)| a);
        if let Some(rest) = address
            .strip_prefix("pkg:kubernetes")
            .and_then(|rest| rest.strip_prefix(CHECKOV_REPO))
        {
            // No object's name may hold a slash, so the last one is before it.
            let Some((file, object)) = rest.rsplit_once('/') else {
                continue;
            };
            let object = decoded(object);
            let mut parts = object.splitn(3, '.').map(str::to_owned);
            if let (Some(kind), Some(namespace), Some(name)) =
                (parts.next(), parts.next(), parts.next())
            {
                listed.objects.push(Named {
                    file: as_handed(&decoded(file)),
                    kind,
                    namespace,
                    name,
                });
            }
        } else if let Some(rest) = address
            .strip_prefix("pkg:dockerfile")
            .and_then(|rest| rest.strip_prefix(CHECKOV_REPO))
        {
            listed.of_dockerfiles.push(as_handed(&decoded(rest)));
        }
    }
    Some(listed)
}

/// A file's name as `cv` hands it over: from the folder, with slashes.
fn as_handed(file: &str) -> String {
    let file = if cfg!(windows) {
        file.replace('\\', "/")
    } else {
        file.to_owned()
    };
    file.strip_prefix("./").map_or(file.clone(), str::to_owned)
}

/// Text with each `%2C` and the like put back.
fn decoded(text: &str) -> String {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let byte = (first == b'%')
            .then(|| after.get(..2))
            .flatten()
            .and_then(|two| std::str::from_utf8(two).ok())
            .and_then(|two| u8::from_str_radix(two, 16).ok());
        match byte {
            Some(byte) => {
                out.push(byte);
                rest = &after[2..];
            }
            None => {
                out.push(first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
#[path = "read_lists_tests.rs"]
mod tests;
