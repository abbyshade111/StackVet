//! A package whose name is one letter from a well-known one (backlog 0891, ADR-186): `loadsh` for `lodash`.
//!
//! Somebody typing, or an AI coding tool writing, can get a name slightly wrong, and somebody else can have published a
//! package under the wrong name in the hope of it. A name does not show which happened: many honest packages are one
//! letter from a well-known one. So a match is a question, it counts against no requirement, and finding none is said
//! nowhere, since it shows nothing.
//!
//! Compared are the names the app asks npm and PyPI for itself, with the list `data/popular-packages.json` keeps.
//! What those packages bring in was chosen by others.

use crate::config::ConfigReport;
use crate::finding::{Confidence, Finding, Location, Severity};
use crate::manifest_lock::{asked_of_the_registry, python_name};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use sv_scan::ecosystems::DeclarationKind;
use sv_scan::files::Listing;

mod one_letter;

/// The check's id.
pub const ID: &str = "config.package-name-one-letter-off";

/// How many of a registry's best-known names an app's own is compared with. The rest of the list only says that a name
/// is known too. Measured on what 2,686 real packages ask for: with all of the list, about twice as many are asked about.
const COMPARED_WITH: usize = 5_000;

/// The shortest name compared. Names of four characters and fewer are close to one another by chance.
const SHORTEST: usize = 5;

#[derive(Deserialize)]
struct Lists {
    npm: List,
    #[serde(rename = "Python")]
    python: List,
}

/// One registry's best-known names, best known first.
#[derive(Deserialize)]
struct List {
    /// The day the names were gathered.
    as_of: String,
    names: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Registry {
    Npm,
    PyPi,
}

impl Registry {
    fn named(self) -> &'static str {
        match self {
            Registry::Npm => "npm",
            Registry::PyPi => "PyPI",
        }
    }

    /// The page a registry shows about a package.
    fn page(self, name: &str) -> String {
        match self {
            Registry::Npm => format!("https://www.npmjs.com/package/{name}"),
            Registry::PyPi => format!("https://pypi.org/project/{name}"),
        }
    }

    /// `name` as the registry compares it. npm takes no new name with a capital letter.
    fn compares(self, name: &str) -> String {
        match self {
            Registry::Npm => name.to_lowercase(),
            Registry::PyPi => python_name(name),
        }
    }
}

/// A registry's list, ready to be asked about a name.
struct Known {
    as_of: String,
    all: HashSet<String>,
    best: Vec<String>,
    /// Each of the best-known names, under itself and under itself with any one character left out. Two names one
    /// letter apart always share one of these, so a name is held to the few it could match and not to all of them.
    near: HashMap<String, Vec<usize>>,
}

impl Known {
    fn of(registry: Registry, list: List) -> Known {
        let names: Vec<String> = list.names.iter().map(|n| registry.compares(n)).collect();
        let best: Vec<String> = names.iter().take(COMPARED_WITH).cloned().collect();
        let mut near: HashMap<String, Vec<usize>> = HashMap::new();
        for (rank, name) in best.iter().enumerate() {
            for key in one_letter::keys(name) {
                near.entry(key).or_default().push(rank);
            }
        }
        Known {
            as_of: list.as_of,
            all: names.into_iter().collect(),
            best,
            near,
        }
    }

    /// The best known of the names `name` is one letter from, and what is different.
    fn resembles(&self, name: &str) -> Option<(&str, one_letter::Differs)> {
        if name.len() < SHORTEST || self.all.contains(name) {
            return None;
        }
        let ranks: BTreeSet<usize> = one_letter::keys(name)
            .iter()
            .filter_map(|key| self.near.get(key))
            .flatten()
            .copied()
            .collect();
        ranks.into_iter().find_map(|rank| {
            let known = self.best[rank].as_str();
            let differs = one_letter::differs(name, known)?;
            (known.len() >= SHORTEST && !one_owner(name, known)).then_some((known, differs))
        })
    }
}

/// Whether both are under one npm scope, `@types/raf` and `@types/rax`: whoever owns the scope publishes both.
fn one_owner(a: &str, b: &str) -> bool {
    match (a.split_once('/'), b.split_once('/')) {
        (Some((a, _)), Some((b, _))) => a == b,
        _ => false,
    }
}

/// Where a name is asked for: the first list, and how many others.
struct Asked {
    file: String,
    others: usize,
}

/// Compares the names the app asks npm and PyPI for with the best known of each. `left_out` is what the inventory of
/// the app left out: the lists of tests and samples, which install nothing in the app.
pub fn check(listing: &Listing, left_out: &[String], report: &mut ConfigReport) {
    let asked = names(listing, left_out);
    if asked.is_empty() {
        return;
    }
    let lists: Lists = match read_lists() {
        Ok(lists) => lists,
        Err(why) => {
            report.not_assessed.push((ID.to_owned(), why));
            return;
        }
    };
    report
        .findings
        .extend(compare(&asked, lists, |file| text_of(listing, file)));
}

fn read_lists() -> Result<Lists, String> {
    sv_frameworks::data::read_json(&sv_frameworks::data::file("popular-packages.json")).map_err(|_| {
        "`popular-packages.json`, the list of well-known package names, could not be read from `sv`'s own `data` \
         folder, so no name the app asks for was compared with it"
            .to_owned()
    })
}

fn compare(
    asked: &BTreeMap<(Registry, String), Asked>,
    lists: Lists,
    text_of: impl Fn(&str) -> Option<String>,
) -> Vec<Finding> {
    let mut found = Vec::new();
    for (registry, list) in [(Registry::Npm, lists.npm), (Registry::PyPi, lists.python)] {
        let mut ours = asked.iter().filter(|((r, _), _)| *r == registry).peekable();
        if ours.peek().is_none() {
            continue;
        }
        let known = Known::of(registry, list);
        // The lines of each file that has a match, read once however many it has.
        let mut lines: HashMap<&str, HashMap<String, usize>> = HashMap::new();
        for ((_, name), place) in ours {
            let Some((meant, differs)) = known.resembles(name) else {
                continue;
            };
            let line = *lines
                .entry(place.file.as_str())
                .or_insert_with(|| lines_of(registry, &text_of(&place.file).unwrap_or_default()))
                .get(name)
                .unwrap_or(&1);
            found.push(finding(
                registry,
                name,
                meant,
                differs,
                &known.as_of,
                place,
                line,
            ));
        }
    }
    found
}

/// The first line each name-like word of `text` is on, as the registry compares names.
fn lines_of(registry: Registry, text: &str) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for (i, line) in text.lines().enumerate() {
        for word in line.split(|c: char| !(c.is_ascii_alphanumeric() || "@/._-".contains(c))) {
            // `npm:other@1.2.3`, and `name@file:..`: what is before the version.
            let word = match word.char_indices().skip(1).find(|(_, c)| *c == '@') {
                Some((at, _)) => &word[..at],
                None => word,
            };
            if word.len() >= SHORTEST {
                out.entry(registry.compares(word)).or_insert(i + 1);
            }
        }
    }
    out
}

/// Every name the app's own npm and Python lists ask the registry for.
fn names(listing: &Listing, left_out: &[String]) -> BTreeMap<(Registry, String), Asked> {
    let left = |path: &str| left_out.iter().any(|l| l == path);
    let mut lists: Vec<(Registry, String)> = Vec::new();
    for eco in sv_scan::ecosystems::detect_in(listing) {
        let registry = match eco.name.as_str() {
            "npm" => Registry::Npm,
            "Python" => Registry::PyPi,
            _ => continue,
        };
        if !left(&eco.manifest) && !eco.lockfile.as_deref().is_some_and(left) {
            lists.push((registry, eco.manifest));
        }
    }
    for declared in sv_scan::ecosystems::python_declarations_in(listing) {
        if declared.kind == DeclarationKind::Requirements && !left(&declared.path) {
            lists.push((Registry::PyPi, declared.path));
        }
    }
    let mut out: BTreeMap<(Registry, String), Asked> = BTreeMap::new();
    for (registry, file) in lists {
        // One that cannot be read or understood is said by the bill of materials, which reads the same lists.
        let Some(names) = text_of(listing, &file)
            .and_then(|text| asked_of_the_registry(sv_scan::ecosystems::file_name(&file), &text))
        else {
            continue;
        };
        for name in names {
            out.entry((registry, registry.compares(&name)))
                .and_modify(|asked| asked.others += 1)
                .or_insert_with(|| Asked {
                    file: file.clone(),
                    others: 0,
                });
        }
    }
    out
}

fn text_of(listing: &Listing, file: &str) -> Option<String> {
    sv_frameworks::plain::read_to_string(listing.root.join(file)).ok()
}

fn finding(
    registry: Registry,
    name: &str,
    meant: &str,
    differs: one_letter::Differs,
    as_of: &str,
    place: &Asked,
    line: usize,
) -> Finding {
    let at = registry.named();
    let also = match place.others {
        0 => String::new(),
        1 => ", and so does 1 more list".to_owned(),
        n => format!(", and so do {n} more lists"),
    };
    crate::finding::found(Finding {
        evidence: Vec::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        rule_id: ID.into(),
        title: format!("Is `{name}` the package you meant, or `{meant}`?"),
        severity: Severity::Low,
        confidence: Confidence::Low,
        location: Location {
            file: place.file.clone(),
            line,
        },
        secret: None,
        // V15.2.4 asks which repository a component comes from, and about dependency confusion. A name close to another
        // is evidence of neither (ADR-186).
        requirement_ids: Vec::new(),
        cwe: Vec::new(),
        description: format!(
            "`{}` asks {at} for `{name}`{also}. That is `{meant}` {}. `{meant}` is one of {at}'s best-known packages, \
             and `{name}` was not on the list of them made on {as_of}. A name this close can be a slip, by a person or \
             by an AI coding tool, and some packages are published under such names in the hope of one. Many others are \
             honest packages, so this is a question and not a fault: `sv` compared the names and looked at nothing else.",
            place.file,
            differs.said(),
        ),
        impact: "If it is a slip, the app installs a package nobody chose, and its code runs on every computer that \
                 installs the app."
            .into(),
        fix: format!(
            "Look at {} before the app is next installed: who publishes it, since when, and whether the code it links to \
             is what you expect. If you meant `{meant}`, ask for that one in its place, make the lockfile again, and \
             change the keys and passwords held on each computer that installed `{name}`. If `{name}` is right, say so \
             with `sv review`, and it is not asked again.",
            registry.page(name)
        ),
    })
}

#[cfg(test)]
#[path = "look_alike/tests.rs"]
mod tests;
