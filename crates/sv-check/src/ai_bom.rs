//! The AI models an app uses, as a list a program can read: an AI bill of materials, or AI BOM (backlog 1012, ADR-184).
//!
//! It finds, does not judge, and never says it is whole. A model's license, datasets, and where its data came from are not in
//! an app's code. They are only ever what `stackvet.toml` gives, said to be not checked, and what it does not give is
//! listed as not known.

use crate::list_file::{ListFile, Made, property};
use crate::sbom;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use sv_manifest::ModelEntry;
use sv_scan::files::Listing;

pub mod files;
pub mod reads;

pub use files::ModelFile;

/// What `sv` cannot see from an app's files, whatever the app.
pub const NEVER_SEEN: &str = "a model chosen by a setting at the host, the model a hosted service or a gateway answers with \
     when it is asked for another, a model downloaded outside the code (by a script, or into a server's image), and what \
     a model was trained on";

/// What the list is, for whoever is sent it.
const WHAT_THIS_IS: &str = "A list to start from, read from the app's files by StackVet without running it or looking a \
     model up. It says which models the app names, not whether they are safe or fit for their use. A license, a \
     dataset, or where data came from is as stackvet.toml gives it, not checked: an AI coding tool often writes that \
     file. A name in text that is not code, or in an app that itself answers as a model's service does, can \
     be in this list by mistake. It is not evidence that any requirement is met.";

/// Beside every fact that is only `stackvet.toml`'s.
const AS_GIVEN: &str = "as stackvet.toml gives it, not checked";

/// Where a model is named, or used without a name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub file: String,
    /// Counted from 1.
    pub line: usize,
    /// The call or the setting's own word, never what it was given.
    pub call: String,
}

/// How the app gets a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// Asked for by name: the code calls a service that has it, or a program that runs it.
    AskedFor,
    /// Downloaded by name, from Hugging Face.
    Downloaded,
}

#[derive(Debug, Clone, Default)]
pub struct ModelBom {
    /// By how the app gets it, its name, and, for a download, the commit it is pinned to.
    pub named: BTreeMap<(How, String, Option<String>), BTreeSet<Place>>,
    /// Places that use a model whose name the code does not say.
    pub not_named: BTreeSet<Place>,
    pub files: Vec<ModelFile>,
    /// What `stackvet.toml` gives, in its `[[model]]` entries.
    pub given: Vec<ModelEntry>,
    /// Files that could not be read, with why.
    pub not_read: Vec<(String, String)>,
    pub also_missing: Vec<String>,
    pub test_files: usize,
    pub with_tests_inside: usize,
    pub not_the_app: Vec<String>,
}

/// The list for an app: its own files, with test code and the folders in `not_the_app` left out (ADR-140).
pub fn read(listing: &Listing, not_the_app: &[String], given: &[ModelEntry]) -> ModelBom {
    let (ours, _) = listing.split(not_the_app);
    let mut bom = ModelBom {
        given: given.to_vec(),
        not_the_app: not_the_app.to_vec(),
        ..ModelBom::default()
    };
    for entry in ours.app_files() {
        let kind = files::kind(&entry.relative);
        if ours.is_test_code(&entry.relative) {
            bom.test_files += usize::from(entry.language.is_some() || kind.is_some());
            continue;
        }
        if let Some(kind) = kind {
            match files::read(&entry.path, &entry.relative, kind) {
                Ok(file) => bom.files.push(file),
                Err(e) => bom.not_read.push((entry.relative.clone(), e.to_string())),
            }
            continue;
        }
        let Some(language) = entry.language else {
            continue;
        };
        match entry.read_text() {
            Ok(source) => bom.take(&entry.relative, language, &source),
            Err(why) => (bom.not_read).push((entry.relative.clone(), why.explain().to_owned())),
        }
    }
    bom.also_missing.extend(ours.links_not_followed());
    if !ours.unopened.is_empty() {
        bom.also_missing.push(format!(
            "folders that could not be opened: {}",
            ours.unopened.join(", ")
        ));
    }
    bom
}

impl ModelBom {
    fn take(&mut self, file: &str, language: &'static str, source: &str) {
        let app_part = crate::crypto_inventory::without_rust_tests(Some(language), source);
        self.with_tests_inside += usize::from(matches!(app_part, std::borrow::Cow::Owned(_)));
        for found in reads::in_text(language, &app_part) {
            let place = Place {
                file: file.to_owned(),
                line: found.line,
                call: found.call,
            };
            match found.said {
                reads::Said::Named(how, name, pinned) => {
                    self.named
                        .entry((how, name, pinned))
                        .or_default()
                        .insert(place);
                }
                reads::Said::NotNamed => {
                    self.not_named.insert(place);
                }
            }
        }
    }

    /// The names of every model listed, however it was found.
    fn names(&self) -> BTreeSet<&str> {
        (self.named.keys().map(|(_, name, _)| name.as_str()))
            .chain(self.files.iter().map(|f| f.path.as_str()))
            .collect()
    }

    fn given_for(&self, name: &str) -> Option<&ModelEntry> {
        self.given.iter().find(|m| m.name.trim() == name)
    }

    /// Everything known to be missing, in words. Empty does not mean the list is whole: see `NEVER_SEEN`.
    pub fn missing(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.not_named.is_empty() {
            out.push(format!(
                "the model in {}, whose name the code does not say",
                sbom::count(self.not_named.len(), "place", "places")
            ));
        }
        let all: BTreeSet<&str> = (self.names().into_iter())
            .chain(self.given.iter().map(|m| m.name.trim()))
            .collect();
        for (fact, is_given) in FACTS {
            let without: Vec<&str> = (all.iter().copied())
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
        ListFile {
            made,
            app,
            what_this_is: WHAT_THIS_IS,
            never_seen: NEVER_SEEN,
            missing: self.missing(),
            left_out,
            properties: Vec::new(),
            components: self.components(),
            services: None,
            dependencies: Vec::new(),
        }
        .write()
    }

    fn components(&self) -> Vec<Value> {
        let mut out = Vec::new();
        for ((how, name, pinned), places) in &self.named {
            let (kind, about) = match (how, pinned) {
                (How::AskedFor, _) => (
                    "asked-for",
                    "The code asks for this model by name. Which model answers is up to whoever runs it.".to_owned(),
                ),
                (How::Downloaded, Some(commit)) => (
                    "downloaded",
                    format!("The code downloads this model by name, pinned to commit {commit}."),
                ),
                (How::Downloaded, None) => (
                    "downloaded",
                    "The code downloads this model by name, and does not pin it to a commit: it gets whatever was uploaded last."
                        .to_owned(),
                ),
            };
            let mut reference = format!("model:{kind}:{name}");
            if let Some(commit) = pinned {
                reference.push('@');
                reference.push_str(commit);
            }
            let mut model = self.model(&reference, name, about);
            if let Some(commit) = pinned {
                model["version"] = json!(commit);
            }
            model["evidence"] = occurrences(places);
            out.push(model);
        }
        for file in &self.files {
            let mut model = self.model(
                &format!("model:file:{}", file.path),
                &file.path,
                file.about(),
            );
            if let Some(checksum) = &file.sha256 {
                model["hashes"] = json!([{ "alg": "SHA-256", "content": checksum }]);
            }
            model["evidence"] = json!({ "occurrences": [{ "location": file.path }] });
            out.push(model);
        }
        if !self.not_named.is_empty() {
            let mut model = self.model(
                "model:not-named",
                "Model not named",
                "This is not a model's name. The code uses a model here, and takes its name from a setting, a variable, or a \
                 library's own choice."
                    .to_owned(),
            );
            model["evidence"] = occurrences(&self.not_named);
            out.push(model);
        }
        let seen = self.names();
        let mut listed = BTreeSet::new();
        for entry in &self.given {
            let name = entry.name.trim();
            if !seen.contains(name) && listed.insert(name) {
                out.push(self.model(
                    &format!("model:given:{name}"),
                    name,
                    format!("Named only in stackvet.toml ({AS_GIVEN}). StackVet did not see it in the code."),
                ));
            }
        }
        out
    }

    /// One model, with what `stackvet.toml` gives of it, and what nobody gave.
    fn model(&self, reference: &str, name: &str, about: String) -> Value {
        let given = self.given_for(name);
        let mut words = vec![about.clone()];
        let mut properties = vec![property("stackvet:how", about)];
        let mut out = json!({
            "type": "machine-learning-model",
            "bom-ref": reference,
            "name": name,
        });
        if let Some(entry) = given {
            if let Some(license) = filled(entry.license.as_deref()) {
                out["licenses"] =
                    json!([{ "license": { "name": license, "acknowledgement": "declared" } }]);
                words.push(format!("License, {AS_GIVEN}: {license}."));
                properties.push(property("stackvet:license", AS_GIVEN));
            }
            let datasets: Vec<Value> = (entry.datasets.iter())
                .filter_map(|d| filled(Some(d)))
                .map(|d| json!({ "type": "dataset", "name": d, "description": format!("Named {AS_GIVEN}.") }))
                .collect();
            if !datasets.is_empty() {
                out["modelCard"] = json!({ "modelParameters": { "datasets": datasets } });
                words.push(format!("Datasets, {AS_GIVEN}, are listed."));
            }
            if let Some(origin) = filled(entry.data_origin.as_deref()) {
                words.push(format!("Where its data came from, {AS_GIVEN}: {origin}."));
                properties.push(property(
                    "stackvet:data-origin",
                    format!("{origin} ({AS_GIVEN})"),
                ));
            }
        }
        if reference != "model:not-named" {
            for (fact, _) in (FACTS.iter()).filter(|(_, is)| !given.is_some_and(is)) {
                words.push(format!("Not known: {fact}."));
                properties.push(property("stackvet:not-known", *fact));
            }
        }
        out["description"] = json!(words.join(" "));
        out["properties"] = json!(properties);
        out
    }
}

type Given = fn(&ModelEntry) -> bool;

/// What AISVS C6.2.1 asks of a model's list and no code shows, each with whether an entry gives it. An empty answer does not.
const FACTS: [(&str, Given); 3] = [
    ("the license", |m| filled(m.license.as_deref()).is_some()),
    ("the datasets it was trained on", |m| {
        m.datasets.iter().any(|d| filled(Some(d)).is_some())
    }),
    ("where its data came from", |m| {
        filled(m.data_origin.as_deref()).is_some()
    }),
];

fn filled(said: Option<&str>) -> Option<&str> {
    said.map(str::trim).filter(|s| !s.is_empty())
}

fn occurrences(places: &BTreeSet<Place>) -> Value {
    let all: Vec<Value> = (places.iter())
        .map(|p| json!({ "location": p.file, "line": p.line, "symbol": p.call }))
        .collect();
    json!({ "occurrences": all })
}

#[cfg(test)]
mod tests;
