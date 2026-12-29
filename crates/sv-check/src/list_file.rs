//! What every list `sv sbom` prints as CycloneDX 1.6 has around its own components: when it was made and from which
//! commit, what it is about, how whole it is, and what it cannot say (ADR-183).
//!
//! The caveats are given twice. `stackvet:` properties are for a program that knows `sv`. The `annotations` and each component's
//! `description` are CycloneDX's own fields for words, which any reader can show (backlog 1021): a caveat only `sv`'s own
//! tools can read is not one for whoever is sent the file.

use serde_json::{Value, json};
use std::path::Path;

/// When and from what a list was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// In UTC, as `2026-12-28T21:14:03Z`.
    pub at: String,
    /// CycloneDX's `serialNumber`, new for every list.
    pub serial: String,
    /// The commit checked out, when the app is a git checkout.
    pub commit: Option<Commit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub name: String,
    /// Whether a file git tracks differs from it. `None` when git could not say.
    pub changed: Option<bool>,
}

impl Made {
    pub fn new(at: String, app_dir: &Path) -> Result<Made, getrandom::Error> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes)?;
        let commit = crate::git::head_commit(app_dir).map(|name| Commit {
            name,
            changed: crate::git::has_uncommitted_changes(app_dir),
        });
        Ok(Made {
            at,
            serial: serial(bytes),
            commit,
        })
    }
}

/// A version 4 UUID (RFC 9562) as a CycloneDX serial number.
fn serial(mut bytes: [u8; 16]) -> String {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// One list, before it is written.
pub struct ListFile<'a> {
    pub made: &'a Made,
    /// The app's name, when `stackvet.toml` gives one.
    pub app: Option<&'a str>,
    pub what_this_is: &'a str,
    pub never_seen: &'a str,
    /// Everything known to be missing, in words.
    pub missing: Vec<String>,
    /// What was left out on purpose, in words.
    pub left_out: Vec<String>,
    /// Properties of this list's own.
    pub properties: Vec<Value>,
    pub components: Vec<Value>,
    /// CycloneDX's `services`, for a list that is about them.
    pub services: Option<Vec<Value>>,
    /// CycloneDX's `dependencies`, or nothing.
    pub dependencies: Vec<Value>,
}

pub fn property(name: &str, value: impl Into<String>) -> Value {
    json!({ "name": name, "value": value.into() })
}

impl ListFile<'_> {
    /// CycloneDX 1.6's word for how whole the list is. Never `complete`: nothing here can know that.
    fn aggregate(&self) -> &'static str {
        if self.missing.is_empty() {
            "unknown"
        } else {
            "incomplete"
        }
    }

    pub fn write(self) -> Value {
        let tool = json!({
            "type": "application", "group": "StackVet", "name": "sv", "version": env!("CARGO_PKG_VERSION"),
        });
        let mut properties = vec![
            property("stackvet:what-this-is", self.what_this_is),
            property("stackvet:never-seen", self.never_seen),
        ];
        let name = self.app.filter(|n| !n.is_empty());
        let subject = name.map_or("app".to_owned(), |n| format!("app:{n}"));
        let mut about = json!({
            "type": "application",
            "bom-ref": subject,
            "name": name.unwrap_or("The app (stackvet.toml gives no name)"),
        });
        if let Some(commit) = &self.made.commit {
            // The commit names what was read only when nothing git tracks was changed since.
            if commit.changed == Some(false) {
                about["version"] = json!(commit.name);
            }
            properties.push(property(
                "stackvet:commit",
                match commit.changed {
                    Some(false) => format!(
                        "{}. A file git does not track, if there is one, was read too.",
                        commit.name
                    ),
                    Some(true) => format!(
                        "{}, with changes since that are not committed, so this list is not of that commit alone",
                        commit.name
                    ),
                    None => format!(
                        "{}. Whether anything was changed since could not be told.",
                        commit.name
                    ),
                },
            ));
        }
        properties.extend(self.properties.iter().cloned());
        for missing in &self.missing {
            properties.push(property("stackvet:missing", missing));
        }
        for left_out in &self.left_out {
            properties.push(property("stackvet:left-out", left_out));
        }
        let mut words = format!(
            "{} StackVet never sees {}.",
            self.what_this_is, self.never_seen
        );
        if !self.missing.is_empty() {
            words = format!(
                "{words} Known to be missing from this list: {}.",
                self.missing.join("; ")
            );
        }
        let mut out = json!({
            "bomFormat": "CycloneDX",
            "specVersion": "1.6",
            "serialNumber": self.made.serial,
            "version": 1,
            "metadata": {
                "timestamp": self.made.at,
                "tools": { "components": [tool] },
                "component": about,
                "properties": properties,
            },
            "components": self.components,
            "dependencies": self.dependencies,
            "compositions": [{ "aggregate": self.aggregate(), "assemblies": [subject] }],
            "annotations": [{
                "subjects": [subject],
                "annotator": { "component": tool },
                "timestamp": self.made.at,
                "text": words,
            }],
        });
        if let Some(services) = self.services {
            out["services"] = json!(services);
        }
        out
    }
}

#[cfg(test)]
#[path = "list_file_tests.rs"]
mod tests;
