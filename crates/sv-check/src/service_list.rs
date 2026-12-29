//! The outside services an app depends on, as a list a program can read (backlog 1013, ADR-185).
//!
//! It finds, does not judge, and never says it is whole. Of an address only the host name is kept. What a service is for and
//! what is sent to it are only ever what `stackvet.toml` gives, said to be not checked.

use crate::list_file::{ListFile, Made, property};
use crate::{browser, sbom};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use sv_manifest::OutsideService;
use sv_scan::files::Listing;

pub mod packages;
pub mod reads;

use reads::{Found, Host, How};

/// What `sv` cannot see from an app's files, whatever the app.
pub const NEVER_SEEN: &str = "an address set at the host or in a settings file, one put together while the app runs, a \
     service that a package calls by itself, a site a page reaches in a browser (the report of a run compares those), \
     what is really sent, and whom a service passes it on to";

const WHAT_THIS_IS: &str = "A list to start from, read from the app's files by StackVet without running it or reaching any \
     service. Of each address only the host name is kept. It says which outside services the app names, not whether they \
     are safe, approved, or still in use. A package shows that it is installed, not that it is called. What a service is \
     for, and what is sent to it, are as stackvet.toml gives them, not checked: an AI coding tool often writes that \
     file, and the code too, so the two agreeing does not say a person approved either. It is not evidence that any \
     requirement is met.";

const AS_GIVEN: &str = "as stackvet.toml gives it, not checked";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub file: String,
    /// Counted from 1.
    pub line: usize,
    pub how: How,
    /// The call, the setting's name, or the tag, never what it was given.
    pub by: String,
}

/// What shows one service.
#[derive(Debug, Clone, Default)]
pub struct Service {
    pub places: BTreeSet<Place>,
    pub schemes: BTreeSet<String>,
    /// The service's name, the package made for it, and the list that names the package.
    pub packages: BTreeSet<(&'static str, String, String)>,
    ai: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ServiceList {
    /// By host name, or `*.supabase.co` for a site under a name whose first part is not shown.
    pub used: BTreeMap<String, Service>,
    /// `external-apis`, as host names. `None` when it is not filled in.
    pub declared: Option<Vec<String>>,
    /// Entries of `stackvet.toml` that are not host names. Counted, since one could be a whole address with a key in it.
    pub not_hosts: usize,
    /// `[[outside-service]]`, by host name.
    pub given: Vec<(String, OutsideService)>,
    /// Hosts in text that nothing says the use of.
    pub mentioned: BTreeSet<String>,
    /// Places that use an address whose host the code does not say.
    pub not_shown: BTreeSet<Place>,
    /// AI models the code asks a service for.
    pub models: BTreeSet<String>,
    pub not_read: Vec<(String, String)>,
    pub also_missing: Vec<String>,
    pub test_files: usize,
    pub with_tests_inside: usize,
    pub not_the_app: Vec<String>,
}

/// The list for an app: its own files, with test code and the folders in `not_the_app` left out (ADR-140).
pub fn read(
    listing: &Listing,
    not_the_app: &[String],
    external_apis: Option<&[String]>,
    given: &[OutsideService],
) -> ServiceList {
    let (ours, _) = listing.split(not_the_app);
    let mut list = ServiceList {
        not_the_app: not_the_app.to_vec(),
        ..ServiceList::default()
    };
    list.take_given(external_apis, given);
    for entry in ours.app_files() {
        let Some(language) = entry.language else {
            continue;
        };
        if ours.is_test_code(&entry.relative) {
            list.test_files += 1;
            continue;
        }
        match entry.read_text() {
            Ok(source) => list.take(&entry.relative, language, &source),
            Err(why) => (list.not_read).push((entry.relative.clone(), why.explain().to_owned())),
        }
    }
    for package in sv_scan::deps::read_in(&ours) {
        if !ours.is_test_code(&package.manifest)
            && let Some(service) = packages::made_for(&package.ecosystem, &package.name)
        {
            list.take_package(service, package);
        }
    }
    for unread in sv_scan::deps::unread_in(&ours) {
        list.also_missing.push(format!(
            "the packages in {}, not read: {}",
            unread.manifest, unread.why
        ));
    }
    list.also_missing.extend(ours.links_not_followed());
    if !ours.unopened.is_empty() {
        list.also_missing.push(format!(
            "folders that could not be opened: {}",
            ours.unopened.join(", ")
        ));
    }
    list
}

/// The host name an entry of `stackvet.toml` gives, whether it is one or a whole address.
fn host_given(entry: &str) -> Option<String> {
    let entry = entry.trim();
    if let Some(domain) = entry.strip_prefix("*.") {
        return host_given(domain).map(|d| format!("*.{d}"));
    }
    let (scheme, rest) = entry.split_once("://").unwrap_or(("", entry));
    match reads::host_of(&scheme.to_ascii_lowercase(), rest) {
        Host::Named(host) => Some(host),
        Host::Under(domain) => Some(format!("*.{domain}")),
        Host::NotShown | Host::NotOutside => None,
    }
}

/// The host names `external-apis` gives, in order and each once, and how many of its entries are not one.
pub fn hosts_given(external_apis: &[String]) -> (Vec<String>, usize) {
    let hosts: BTreeSet<String> = external_apis.iter().filter_map(|e| host_given(e)).collect();
    let not_hosts = external_apis
        .iter()
        .filter(|e| host_given(e).is_none())
        .count();
    (hosts.into_iter().collect(), not_hosts)
}

/// The name without the `*.` of one whose first part is not shown.
fn site(name: &str) -> &str {
    name.strip_prefix("*.").unwrap_or(name)
}

/// Whether two names can be of one service: the same, one under the other, as the run compares them (backlog 0496).
fn same(declared: &str, used: &str) -> bool {
    browser::names_site(site(declared), site(used))
        || used.starts_with("*.") && browser::names_site(site(used), site(declared))
}

impl ServiceList {
    fn take_given(&mut self, external_apis: Option<&[String]>, given: &[OutsideService]) {
        self.declared = external_apis.map(|all| {
            let (hosts, not_hosts) = hosts_given(all);
            self.not_hosts += not_hosts;
            hosts
        });
        for entry in given {
            match host_given(&entry.name) {
                Some(host) => self.given.push((host, entry.clone())),
                None => self.not_hosts += 1,
            }
        }
    }

    fn take(&mut self, file: &str, language: &'static str, source: &str) {
        let app_part = crate::crypto_inventory::without_rust_tests(Some(language), source);
        self.with_tests_inside += usize::from(matches!(app_part, std::borrow::Cow::Owned(_)));
        for found in reads::in_text(language, &app_part) {
            match found {
                Found::Used {
                    line,
                    how,
                    host,
                    by,
                    scheme,
                } => {
                    let place = Place {
                        file: file.to_owned(),
                        line,
                        how,
                        by,
                    };
                    let name = match host {
                        Host::Named(name) => name,
                        Host::Under(domain) => format!("*.{domain}"),
                        Host::NotShown => {
                            self.not_shown.insert(place);
                            continue;
                        }
                        Host::NotOutside => continue,
                    };
                    let service = self.used.entry(name).or_default();
                    service.places.insert(place);
                    if !scheme.is_empty() {
                        service.schemes.insert(scheme);
                    }
                }
                Found::Mentioned(host) => {
                    self.mentioned.insert(host);
                }
            }
        }
        for model in crate::ai_bom::reads::in_text(language, &app_part) {
            if let crate::ai_bom::reads::Said::Named(crate::ai_bom::How::AskedFor, name, _) =
                model.said
            {
                self.models.insert(name);
            }
        }
    }

    fn take_package(
        &mut self,
        service: &'static packages::Service,
        package: sv_scan::deps::Declared,
    ) {
        let names: Vec<String> = match service.at {
            packages::At::Host(host) => vec![host.to_owned()],
            packages::At::Under(domain) => {
                let under = format!("*.{domain}");
                let known: Vec<String> = (self.used.keys())
                    .chain(self.declared.iter().flatten())
                    .filter(|name| browser::names_site(domain, site(name)))
                    .cloned()
                    .collect();
                if known.is_empty() { vec![under] } else { known }
            }
        };
        for name in names {
            let listed = self.used.entry(name).or_default();
            listed.ai |= service.ai;
            (listed.packages).insert((
                service.name,
                package.name.clone(),
                package.manifest.clone(),
            ));
        }
    }

    fn given_for(&self, name: &str) -> Option<&OutsideService> {
        (self.given.iter().find(|(host, _)| host == name))
            .or_else(|| self.given.iter().find(|(host, _)| same(host, name)))
            .map(|(_, entry)| entry)
    }

    /// Every service listed: used, or only named in `stackvet.toml`.
    fn names(&self) -> BTreeSet<&str> {
        let only_named = (self.declared.iter().flatten())
            .chain(self.given.iter().map(|(host, _)| host))
            .filter(|named| !self.used.keys().any(|used| same(named, used)));
        (self.used.keys().chain(only_named))
            .map(String::as_str)
            .collect()
    }

    /// What the app uses that `external-apis` does not name. `None` when it is not filled in.
    pub fn not_declared(&self) -> Option<Vec<&str>> {
        let declared = self.declared.as_ref()?;
        Some(
            (self.used.keys())
                .filter(|used| !declared.iter().any(|d| same(d, used)))
                .map(String::as_str)
                .collect(),
        )
    }

    /// What `external-apis` names that nothing in the app's files shows.
    pub fn not_seen(&self) -> Vec<&str> {
        (self.declared.iter().flatten())
            .filter(|d| !self.used.keys().any(|used| same(d, used)))
            .map(String::as_str)
            .collect()
    }

    /// Hosts in the app's text that nothing beside them says the use of, and that are not listed for another reason.
    pub fn only_mentioned(&self) -> Vec<&str> {
        let listed = self.names();
        (self.mentioned.iter().map(String::as_str))
            .filter(|host| !listed.contains(host))
            .collect()
    }

    /// Everything known to be missing, in words. Empty does not mean the list is whole: see `NEVER_SEEN`.
    pub fn missing(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.not_shown.is_empty() {
            out.push(format!(
                "the service in {}, whose host name the code does not say",
                sbom::count(self.not_shown.len(), "place", "places")
            ));
        }
        if self.declared.is_none() {
            out.push(
                "what the owner says the app calls: `external-apis` under `[capabilities]` in stackvet.toml is not filled in, so \
                 nothing was compared with it"
                    .to_owned(),
            );
        }
        if self.not_hosts > 0 {
            out.push(format!(
                "{} in stackvet.toml that {} not an outside host name, and {} not repeated here",
                sbom::count(self.not_hosts, "entry", "entries"),
                if self.not_hosts == 1 { "is" } else { "are" },
                if self.not_hosts == 1 { "is" } else { "are" },
            ));
        }
        if !self.models.is_empty() && !self.used.values().any(|s| s.ai) {
            let models: Vec<&str> = self.models.iter().map(String::as_str).collect();
            out.push(format!(
                "which service answers for the AI {} the code asks for: {}",
                if models.len() == 1 { "model" } else { "models" },
                models.join(", ")
            ));
        }
        for (fact, is_given) in FACTS {
            let without: Vec<&str> = (self.names().into_iter())
                .filter(|name| !self.given_for(name).is_some_and(is_given))
                .collect();
            if !without.is_empty() {
                out.push(format!("{fact}, not known for: {}", without.join(", ")));
            }
        }
        for (file, why) in &self.not_read {
            out.push(format!("{file}, not read: {why}"));
        }
        out.extend(self.also_missing.iter().cloned());
        // Some name a file, whose name can hold a line break.
        (out.iter())
            .map(|m| crate::text::invisible_written_out(m))
            .collect()
    }

    /// The list as CycloneDX 1.6. `app` is the app's name, when `stackvet.toml` gives one.
    pub fn to_cyclonedx(&self, app: Option<&str>, made: &Made) -> Value {
        let mut left_out = Vec::new();
        if self.test_files > 0 {
            left_out.push(format!(
                "{} of test code",
                sbom::count(self.test_files, "file", "files")
            ));
        }
        if self.with_tests_inside > 0 {
            left_out.push(format!(
                "the tests written inside {}",
                sbom::count(self.with_tests_inside, "Rust file", "Rust files")
            ));
        }
        left_out.extend(
            (self.not_the_app.iter())
                .map(|folder| format!("{folder}, which stackvet.toml says is not the app")),
        );
        let mut properties = Vec::new();
        for (name, hosts) in [
            (
                "not-in-external-apis",
                self.not_declared().unwrap_or_default(),
            ),
            ("only-in-external-apis", self.not_seen()),
            ("mentioned-and-not-listed", self.only_mentioned()),
        ] {
            if !hosts.is_empty() {
                properties.push(property(&format!("stackvet:{name}"), hosts.join(", ")));
            }
        }
        ListFile {
            made,
            app,
            what_this_is: WHAT_THIS_IS,
            never_seen: NEVER_SEEN,
            missing: self.missing(),
            left_out,
            properties,
            components: Vec::new(),
            services: Some(self.names().into_iter().map(|n| self.service(n)).collect()),
            dependencies: Vec::new(),
        }
        .write()
    }

    fn service(&self, name: &str) -> Value {
        let none = Service::default();
        let seen = self.used.get(name).unwrap_or(&none);
        let mut how = Vec::new();
        if name.starts_with("*.") {
            how.push(format!(
                "A site under {}. Which one is not shown.",
                site(name)
            ));
        }
        for (kind, words) in [
            (How::Asked, "The code sends requests to it"),
            (How::SetAs, "The code sets it as an address"),
            (How::Loaded, "The code or a page loads something from it"),
        ] {
            let places: Vec<String> = (seen.places.iter())
                .filter(|p| p.how == kind)
                .map(|p| format!("{}:{} ({})", p.file, p.line, p.by))
                .collect();
            if !places.is_empty() {
                how.push(format!("{words}: {}.", places.join(", ")));
            }
        }
        for (service, package, manifest) in &seen.packages {
            how.push(format!(
                "{manifest} lists {package}, a package made for {service}, whose usual address is this. That does not show \
                 it is called."
            ));
        }
        let named = self.declared.as_ref().map(|all| {
            if all.iter().any(|d| same(d, name)) {
                "`external-apis` in stackvet.toml names it."
            } else {
                "`external-apis` in stackvet.toml does not name it."
            }
        });
        if !self.used.contains_key(name) {
            how.push(format!(
                "Named only in stackvet.toml ({AS_GIVEN}). StackVet did not see it in the app's files."
            ));
        }
        how.extend(named.map(str::to_owned));
        let mut properties: Vec<Value> =
            (how.iter()).map(|h| property("stackvet:how", h)).collect();
        let mut words = how;
        let given = self.given_for(name);
        let mut out = json!({ "bom-ref": format!("service:{name}"), "name": name });
        if !name.starts_with("*.") && !seen.schemes.is_empty() {
            let all: Vec<String> = (seen.schemes.iter())
                .map(|s| format!("{s}://{name}"))
                .collect();
            out["endpoints"] = json!(all);
        }
        if let Some(entry) = given {
            if let Some(purpose) = filled(entry.purpose.as_deref()) {
                words.push(format!("What it is for, {AS_GIVEN}: {purpose}."));
                properties.push(property(
                    "stackvet:purpose",
                    format!("{purpose} ({AS_GIVEN})"),
                ));
            }
            let sent: Vec<Value> = (entry.sends.iter())
                .filter_map(|s| filled(Some(s)))
                .map(|s| {
                    // CycloneDX counts the direction from the service: what the app sends goes in.
                    json!({
                        "flow": "inbound", "classification": "not given", "name": s,
                        "description": format!("Sent to it, {AS_GIVEN}."),
                    })
                })
                .collect();
            if !sent.is_empty() {
                out["data"] = json!(sent);
                words.push(format!("What is sent to it, {AS_GIVEN}, is listed."));
            }
        }
        for (fact, _) in (FACTS.iter()).filter(|(_, is)| !given.is_some_and(is)) {
            words.push(format!("Not known: {fact}."));
            properties.push(property("stackvet:not-known", *fact));
        }
        out["description"] = json!(words.join(" "));
        out["properties"] = json!(properties);
        out
    }
}

type Given = fn(&OutsideService) -> bool;

/// What a plan asks of a service and no code shows, each with whether an entry gives it. An empty answer does not.
const FACTS: [(&str, Given); 2] = [
    ("what it is for", |s| filled(s.purpose.as_deref()).is_some()),
    ("what is sent to it", |s| {
        s.sends.iter().any(|d| filled(Some(d)).is_some())
    }),
];

fn filled(said: Option<&str>) -> Option<&str> {
    said.map(str::trim).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests;
