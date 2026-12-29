//! The app's cryptography as a list a program can read: a cryptography bill of materials, or CBOM (backlog 1011, ADR-183).
//!
//! It starts from the draft shown beside the key-management questions (`crate::crypto_inventory`), and goes further: it
//! names each algorithm the code names, keeps every place, and is written in CycloneDX 1.6's form for cryptography.
//!
//! # It finds, does not judge, and never says it is whole
//!
//! It makes no finding and credits nothing. What was seen and not read, or read and not named, is in the file, and so is
//! what `sv` cannot see from code at all. No key or part of one is kept: a call is kept by its own name, never by what
//! it was given.

use crate::list_file::{ListFile, Made, property};
use crate::sbom::{self, Component, VersionSource};
use locked::Locked;
use names::{Algorithm, NIST_IR_8547, Quantum};
use origins::{BuiltIn, Origin};
use reads::Said;
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use sv_scan::files::Listing;

pub mod locked;
pub mod names;
pub mod origins;
pub mod reads;

/// What `sv` cannot see from an app's files, whatever the app.
pub const NEVER_SEEN: &str = "keys kept in a cloud provider's key service or in the hosting settings, the encryption of \
     connections (TLS) when the host or a proxy sets it up, cryptography inside the packages the app uses, an algorithm \
     chosen by a setting or by a library's default, and a call by a name of the app's own";

const KEY_FILE: &str = "The file's name says it holds a key or a certificate. It was not opened.";

/// What the list is, for whoever is sent it.
const WHAT_THIS_IS: &str = "A list to start from, read from the app's code by StackVet without running it. It says where \
     cryptography is used, not whether it is used well, what each key protects, or who holds it. A use named in text or in \
     a comment beside code can be in it by mistake. Where the code and the app's lists of packages show which library a use \
     is from, it says so. It does not say whether a library is validated, as FIPS 140 has it: that is looked up by the \
     library's exact version and build. It is not evidence that any requirement is met.";

const NO_MARK: &str = "An algorithm with no such mark is one those tables do not settle. That does not say it is safe.";

/// Cryptography libraries beside those the draft next to the key questions knows (`crate::crypto_inventory`).
const MORE_LIBRARIES: &[&str] = &[
    "aes",
    "aes-gcm",
    "argon2",
    "bcrypt-pbkdf",
    "blake3",
    "chacha20poly1305",
    "ctr",
    "ed25519-dalek",
    "hkdf",
    "hmac",
    "jsonwebtoken",
    "k256",
    "md-5",
    "native-tls",
    "openssl",
    "p256",
    "p384",
    "pbkdf2",
    "ring",
    "rsa",
    "rustls",
    "scrypt",
    "sha1",
    "sha2",
    "sha3",
    "x25519-dalek",
    "aws-lc-rs",
    "elliptic",
    "ethereum-cryptography",
    "sodium-native",
    "tink-crypto",
    "authlib",
    "ecdsa",
    "m2crypto",
    "python-gnupg",
    "filippo.io/age",
    "filippo.io/edwards25519",
    "github.com/cloudflare/circl",
    "github.com/go-jose/go-jose/v4",
    "github.com/tink-crypto/tink-go/v2",
    "lockbox",
    "attr_encrypted",
    "ed25519",
    "phpseclib/phpseclib",
    "paragonie/halite",
    "paragonie/sodium_compat",
    "lcobucci/jwt",
];

fn is_library(name: &str) -> bool {
    crate::crypto_inventory::is_library(name)
        || MORE_LIBRARIES.contains(&name)
        || name.starts_with("github.com/golang-jwt/jwt")
}

/// Where something is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub file: String,
    pub line: usize,
    /// The call's own name, or nothing for a setting.
    pub call: String,
    /// The libraries it is from. Empty when that is not shown, and for a setting.
    pub from: BTreeSet<Library>,
}

/// A library a use of cryptography is from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Library {
    BuiltIn(BuiltIn),
    /// One of the app's packages, at each version its lists have.
    Package {
        ecosystem: String,
        name: String,
        versions: BTreeSet<String>,
    },
}

impl Library {
    fn component(&self, version: &str) -> Option<Component> {
        match self {
            Library::BuiltIn(_) => None,
            Library::Package {
                ecosystem, name, ..
            } => Some(Component {
                name: name.clone(),
                version: version.to_owned(),
                ecosystem: ecosystem.clone(),
                source: VersionSource::Locked,
            }),
        }
    }

    /// Its `bom-ref`. A package at one version has the one its own entry has.
    fn reference(&self) -> String {
        match self {
            Library::BuiltIn(b) => format!("crypto:built-in:{}", b.id),
            Library::Package { versions, .. } => {
                let first = versions.iter().next().map_or("", String::as_str);
                let purl = self.component(first).map_or(String::new(), |c| c.purl());
                if versions.len() == 1 {
                    purl
                } else {
                    without_version(&purl).to_owned()
                }
            }
        }
    }

    fn in_words(&self) -> String {
        match self {
            Library::BuiltIn(b) => b.name.to_owned(),
            Library::Package { name, versions, .. } if versions.len() == 1 => {
                format!(
                    "{name} {}",
                    versions.iter().next().map_or("", String::as_str)
                )
            }
            Library::Package { name, .. } => format!("{name}, version not known"),
        }
    }

    /// Its entry, when none of the app's packages is one already.
    fn entry(&self) -> Option<Value> {
        let (name, about) = match self {
            Library::BuiltIn(b) => (
                b.name,
                format!("Not a package, so no lockfile has it. {}", b.about),
            ),
            Library::Package { name, versions, .. } if versions.len() > 1 => (
                name.as_str(),
                format!(
                    "The app's packages have it at more than one version ({}), and the code does not say which this is.",
                    versions.iter().cloned().collect::<Vec<_>>().join(", ")
                ),
            ),
            Library::Package { .. } => return None,
        };
        let mut out = json!({
            "type": "library",
            "bom-ref": self.reference(),
            "name": name,
            "description": about,
            "properties": [property("stackvet:version-not-known", about.as_str())],
        });
        if matches!(self, Library::Package { .. }) {
            out["purl"] = json!(self.reference());
        }
        Some(out)
    }
}

/// The `bom-ref` of random bytes from the operating system.
const RANDOM: &str = "crypto:random:system";

fn algorithm_reference(key: &str) -> String {
    format!("crypto:algorithm:{key}")
}

fn not_named_reference(kind: &str) -> String {
    format!("crypto:not-named:{kind}")
}

fn without_version(purl: &str) -> &str {
    purl.rsplit_once('@').map_or(purl, |(name, _)| name)
}

/// The app's packages, to say which of them a module named in the code of `file` is.
struct Packages<'a> {
    listed: &'a [Component],
    locked: &'a Locked,
    file: &'a str,
}

impl Packages<'_> {
    /// The one library `could_be` is: `None` when no list of the app's has it, or when it could be more than one.
    fn library(&self, could_be: &[Origin]) -> Option<Library> {
        let mut found: BTreeSet<Library> = BTreeSet::new();
        for origin in could_be {
            match origin {
                Origin::BuiltIn(b) => {
                    found.insert(Library::BuiltIn(*b));
                }
                Origin::Package { ecosystem, names } => {
                    found.extend(names.iter().filter_map(|n| self.installed(ecosystem, n)));
                }
            }
        }
        (found.len() == 1).then(|| found.pop_first()).flatten()
    }

    fn installed(&self, ecosystem: &str, name: &str) -> Option<Library> {
        // Registries take `_` and `-`, and capitals, as the same name.
        let plain = |n: &str| match ecosystem {
            "Go" => n.to_owned(),
            _ => n.to_lowercase().replace('_', "-"),
        };
        let wanted = plain(name);
        let is_it = |c: &&Component| {
            let has = plain(&c.name);
            // A Go import can name a folder inside the module that is listed.
            c.ecosystem == ecosystem
                && (has == wanted || (ecosystem == "Go" && wanted.starts_with(&format!("{has}/"))))
        };
        // The longest name is the innermost module, when one is inside another.
        let listed = (self.listed.iter().filter(is_it)).max_by_key(|c| c.name.len())?;
        let mut versions: BTreeSet<String> = (self.listed.iter())
            .filter(|c| c.ecosystem == ecosystem && c.name == listed.name)
            .map(|c| c.version.clone())
            .collect();
        if ecosystem == "Rust"
            && let Some(one) = self.locked.version(self.file, &listed.name)
            && versions.contains(one)
        {
            versions = BTreeSet::from([one.to_owned()]);
        }
        Some(Library::Package {
            ecosystem: ecosystem.to_owned(),
            name: listed.name.clone(),
            versions,
        })
    }
}

/// One algorithm, or one kind of use `sv` could not name, with every place it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Used {
    pub does: BTreeSet<&'static str>,
    pub places: BTreeSet<Place>,
}

/// Everything found, and everything known to be missing.
#[derive(Debug, Clone, Default)]
pub struct CryptoBom {
    pub algorithms: BTreeMap<String, (Algorithm, Used)>,
    /// Random bytes from the operating system.
    pub random: Used,
    /// Uses whose algorithm the code does not say, by what they do.
    pub not_named: BTreeMap<String, Used>,
    /// Files named as keys or certificates, never opened.
    pub key_files: Vec<String>,
    /// Settings a secret is read from, by name.
    pub settings: BTreeMap<String, BTreeSet<Place>>,
    pub libraries: Vec<Component>,
    /// Code files that could not be read, with why.
    pub not_read: Vec<(String, String)>,
    /// How many files of each language whose calls are not read for an algorithm's name.
    pub languages_not_read: BTreeMap<String, usize>,
    /// Anything else known to be missing, in words.
    pub also_missing: Vec<String>,
    /// How many code files were left out as test code, and the folders left out as not the app.
    pub test_files: usize,
    /// How many Rust files hold tests among the app's own code, which are left out line by line.
    pub with_tests_inside: usize,
    pub not_the_app: Vec<String>,
}

/// The list for an app: its own files, with test code and the folders in `not_the_app` left out (ADR-140).
pub fn read(listing: &Listing, not_the_app: &[String]) -> CryptoBom {
    let (ours, _) = listing.split(not_the_app);
    let packages = sbom::build_app_in(listing, not_the_app);
    let locked = Locked::of(&ours);
    let mut bom = CryptoBom {
        not_the_app: not_the_app.to_vec(),
        ..CryptoBom::default()
    };
    for entry in ours.app_files() {
        if ours.is_test_code(&entry.relative) {
            bom.test_files += usize::from(entry.language.is_some());
            continue;
        }
        if crate::crypto_inventory::is_key_file(&entry.relative) {
            bom.key_files.push(entry.relative.clone());
            continue;
        }
        let Some(language) = entry.language else {
            continue;
        };
        match entry.read_text() {
            Ok(source) => bom.take(
                &entry.relative,
                language,
                &source,
                &Packages {
                    listed: &packages.components,
                    locked: &locked,
                    file: &entry.relative,
                },
            ),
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
    for (_, why) in &packages.unread {
        bom.also_missing
            .push(format!("cryptography libraries among these: {why}"));
    }
    // Those known for cryptography, and any other the code was seen to take it from.
    let used: BTreeSet<Library> = bom.used_libraries().cloned().collect();
    let is_used = |c: &Component| {
        used.iter().any(|l| {
            matches!(l, Library::Package { ecosystem, name, versions }
                if *ecosystem == c.ecosystem && *name == c.name && versions.contains(&c.version))
        })
    };
    bom.libraries = (packages.components.into_iter())
        .filter(|c| is_library(&c.name.to_lowercase()) || is_used(c))
        .collect();
    bom
}

impl CryptoBom {
    /// Every library a use was seen to be from.
    fn used_libraries(&self) -> impl Iterator<Item = &Library> {
        self.uses().flat_map(|p| p.from.iter())
    }

    /// Every place cryptography is used, named or not.
    fn uses(&self) -> impl Iterator<Item = &Place> {
        (self.algorithms.values().map(|(_, used)| used))
            .chain([&self.random])
            .chain(self.not_named.values())
            .flat_map(|used| used.places.iter())
    }

    fn take(&mut self, file: &str, language: &'static str, source: &str, packages: &Packages) {
        let app_part = crate::crypto_inventory::without_rust_tests(Some(language), source);
        self.with_tests_inside += usize::from(matches!(app_part, Cow::Owned(_)));
        let source = app_part.as_ref();
        // A page's own scripts are JavaScript, and its other text calls nothing.
        let read_as = if language == "html" {
            "javascript"
        } else {
            language
        };
        if !reads::LANGUAGES.contains(&read_as) {
            *self
                .languages_not_read
                .entry(language.to_owned())
                .or_default() += 1;
        }
        for found in reads::in_text(read_as, source) {
            let used = match found.said {
                Said::Named(a) => {
                    &mut (self.algorithms)
                        .entry(a.key())
                        .or_insert_with(|| (a, Used::default()))
                        .1
                }
                Said::SystemRandom => &mut self.random,
                Said::NotNamed(kind) => self.not_named.entry(kind).or_default(),
            };
            used.does.insert(found.does);
            used.places.insert(Place {
                file: file.to_owned(),
                line: found.line,
                call: found.call,
                from: (found.from.iter())
                    .filter_map(|could_be| packages.library(could_be))
                    .collect(),
            });
        }
        for setting in crate::crypto_inventory::in_text(file, source).1 {
            let name = setting.what.split('`').nth(1).unwrap_or_default();
            self.settings
                .entry(name.to_owned())
                .or_default()
                .insert(Place {
                    file: setting.file,
                    line: setting.line,
                    call: String::new(),
                    from: BTreeSet::new(),
                });
        }
    }

    /// Everything known to be missing, in words. Empty does not mean the list is whole: see `NEVER_SEEN`.
    pub fn missing(&self) -> Vec<String> {
        let mut out = Vec::new();
        let unnamed: Vec<&Place> = self.not_named.values().flat_map(|u| &u.places).collect();
        if !unnamed.is_empty() {
            out.push(format!(
                "{} whose algorithm the code does not say in words `sv` reads ({})",
                sbom::count(unnamed.len(), "use of cryptography", "uses of cryptography"),
                in_which_files(&unnamed)
            ));
        }
        let unplaced: Vec<&Place> = self.uses().filter(|p| p.from.is_empty()).collect();
        if !unplaced.is_empty() {
            out.push(format!(
                "the library behind {}, which the code and the lists of packages do not show ({})",
                sbom::count(
                    unplaced.len(),
                    "use of cryptography",
                    "uses of cryptography"
                ),
                in_which_files(&unplaced)
            ));
        }
        for (language, files) in &self.languages_not_read {
            out.push(format!(
                "algorithms in {} of {language}, a language whose calls are not read for them",
                sbom::count(*files, "file", "files")
            ));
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

    /// How many a large quantum computer would break, by NIST's tables.
    pub fn broken_by_quantum(&self) -> usize {
        (self.algorithms.values())
            .filter(|(a, _)| matches!(a.quantum, Quantum::Broken(_)))
            .count()
    }

    /// The list as CycloneDX 1.6. `app` is the app's name, when `stackvet.toml` gives one.
    pub fn to_cyclonedx(&self, app: Option<&str>, made: &Made) -> Value {
        let quantum = format!("{NIST_IR_8547}. {NO_MARK}");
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
            what_this_is: &format!(
                "{WHAT_THIS_IS} What a large quantum computer would break is marked from {quantum}"
            ),
            never_seen: NEVER_SEEN,
            missing: self.missing(),
            left_out,
            properties: vec![property("stackvet:quantum-source", quantum.as_str())],
            components: self.components(),
            services: None,
            dependencies: self.provided(),
        }
        .write()
    }

    /// CycloneDX's `provides`: each library, with what the code uses from it, named or not.
    fn provided(&self) -> Vec<Value> {
        let mut by_library: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let named =
            (self.algorithms.iter()).map(|(key, (_, used))| (algorithm_reference(key), used));
        let not_named =
            (self.not_named.iter()).map(|(kind, used)| (not_named_reference(kind), used));
        for (reference, used) in named
            .chain([(RANDOM.to_owned(), &self.random)])
            .chain(not_named)
        {
            for library in used.places.iter().flat_map(|p| &p.from) {
                by_library
                    .entry(library.reference())
                    .or_default()
                    .insert(reference.clone());
            }
        }
        (by_library.into_iter())
            .map(|(library, algorithms)| json!({ "ref": library, "provides": algorithms }))
            .collect()
    }

    fn components(&self) -> Vec<Value> {
        let mut out: Vec<Value> = (self.algorithms.iter())
            .map(|(key, (algorithm, used))| {
                asset(
                    algorithm_reference(key),
                    &algorithm.name,
                    json!({
                        "assetType": "algorithm",
                        "algorithmProperties": algorithm_properties(algorithm, used),
                    }),
                    &used.places,
                    (key_line(algorithm).into_iter())
                        .chain(quantum_line(algorithm.quantum))
                        .collect(),
                )
            })
            .collect();
        if !self.random.places.is_empty() {
            out.push(asset(
                RANDOM.to_owned(),
                "Random bytes from the operating system",
                json!({
                    "assetType": "algorithm",
                    "algorithmProperties": { "primitive": "drbg", "cryptoFunctions": ["generate"] },
                }),
                &self.random.places,
                vec![property(
                    "stackvet:not-named",
                    "The operating system, or the browser, chooses how these are made. The code does not say.",
                )],
            ));
        }
        for (kind, used) in &self.not_named {
            out.push(asset(
                not_named_reference(kind),
                &format!("Algorithm not named: {kind}"),
                json!({
                    "assetType": "algorithm",
                    "algorithmProperties": { "primitive": kind_of(used), "cryptoFunctions": functions(used) },
                }),
                &used.places,
                vec![property(
                    "stackvet:not-named",
                    format!(
                        "This is not an algorithm's name. The code uses cryptography here ({kind}), and its words do not say \
                         which algorithm."
                    ),
                )],
            ));
        }
        for file in &self.key_files {
            let lower = file.to_lowercase();
            // The others can hold a key, a certificate, or both, and their names do not say which.
            let properties = if lower.ends_with(".crt") || lower.ends_with(".cer") {
                json!({ "assetType": "certificate" })
            } else {
                json!({
                    "assetType": "related-crypto-material",
                    "relatedCryptoMaterialProperties": { "type": "unknown" },
                })
            };
            out.push(json!({
                "type": "cryptographic-asset",
                "bom-ref": format!("crypto:file:{file}"),
                "name": file,
                "cryptoProperties": properties,
                "evidence": { "occurrences": [{ "location": file }] },
                "description": KEY_FILE,
                "properties": [property("stackvet:by-name-only", KEY_FILE)],
            }));
        }
        for (name, places) in &self.settings {
            out.push(asset(
                format!("crypto:setting:{name}"),
                name,
                json!({
                    "assetType": "related-crypto-material",
                    "relatedCryptoMaterialProperties": { "type": "unknown" },
                }),
                places,
                vec![property(
                    "stackvet:by-name-only",
                    "A setting the code reads, whose name says it holds a secret. Its value was not looked for.",
                )],
            ));
        }
        let used: BTreeSet<&Library> = self.used_libraries().collect();
        out.extend(used.into_iter().filter_map(Library::entry));
        // One package can be in two lists at one version: it is one component.
        let mut seen = BTreeSet::new();
        for library in (self.libraries.iter()).filter(|l| seen.insert(l.purl())) {
            out.push(json!({
                "type": "library",
                "bom-ref": library.purl(),
                "name": library.name,
                "version": library.version,
                "purl": library.purl(),
                "properties": [property(
                    "stackvet:version-source",
                    match library.source {
                        VersionSource::Locked => "locked: this is what is installed",
                        VersionSource::Declared => "declared: this is what was asked for, and may be a range",
                    },
                )],
            }));
        }
        out
    }
}

/// The files these are in, the one with the most first: `7 in src/a.rs, 1 in src/b.rs`, and the rest counted.
fn in_which_files(places: &[&Place]) -> String {
    const NAMED: usize = 8;
    let mut by_file: BTreeMap<&str, usize> = BTreeMap::new();
    for place in places {
        *by_file.entry(&place.file).or_default() += 1;
    }
    let mut files: Vec<(&str, usize)> = by_file.into_iter().collect();
    // Those with as many stay in the order of their names.
    files.sort_by_key(|(_, uses)| std::cmp::Reverse(*uses));
    let others = files.split_off(files.len().min(NAMED));
    let mut out: Vec<String> = (files.iter())
        .map(|(file, uses)| format!("{uses} in {file}"))
        .collect();
    if !others.is_empty() {
        let uses: usize = others.iter().map(|(_, uses)| uses).sum();
        out.push(format!(
            "and {uses} in {}",
            sbom::count(others.len(), "other file", "other files")
        ));
    }
    out.join(", ")
}

/// One cryptographic asset with the places it is.
fn asset(
    reference: String,
    name: &str,
    crypto: Value,
    places: &BTreeSet<Place>,
    properties: Vec<Value>,
) -> Value {
    let occurrences: Vec<Value> = places
        .iter()
        .map(|p| {
            let mut at = json!({ "location": p.file, "line": p.line });
            if !p.call.is_empty() {
                at["symbol"] = json!(p.call);
                let from: Vec<String> = p.from.iter().map(Library::in_words).collect();
                at["additionalContext"] = json!(if from.is_empty() {
                    "Which library this is from is not shown.".to_owned()
                } else {
                    format!("From {}.", from.join(", and "))
                });
            }
            at
        })
        .collect();
    let mut out = json!({
        "type": "cryptographic-asset",
        "bom-ref": reference,
        "name": name,
        "cryptoProperties": crypto,
        "evidence": { "occurrences": occurrences },
    });
    if !properties.is_empty() {
        out["description"] = json!(in_plain_words(&properties));
        out["properties"] = json!(properties);
    }
    out
}

/// What a component's own properties say, for its `description`: a reader that does not know `stackvet:` shows that.
fn in_plain_words(properties: &[Value]) -> String {
    let said: Vec<&str> = (properties.iter())
        .filter_map(|p| p["value"].as_str())
        .collect();
    said.join(" ")
}

/// The kind of algorithm a use needs, when all its calls say one: a call that hashes uses some hash.
fn kind_of(used: &Used) -> &'static str {
    let kinds: BTreeSet<&str> = (used.does.iter())
        .map(|does| match *does {
            "digest" => "hash",
            "sign" | "verify" | "signature" => "signature",
            "tag" => "mac",
            "keyderive" => "kdf",
            _ => "unknown",
        })
        .collect();
    match kinds.iter().next() {
        Some(&"hash") if kinds.len() == 1 => "hash",
        Some(&"signature") if kinds.len() == 1 => "signature",
        Some(&"mac") if kinds.len() == 1 => "mac",
        Some(&"kdf") if kinds.len() == 1 => "kdf",
        _ => "unknown",
    }
}

/// For a key the code makes without saying what it is for.
fn key_line(algorithm: &Algorithm) -> Option<Value> {
    if algorithm.primitive != "unknown" {
        return None;
    }
    let either = if algorithm.curve.is_some() {
        "signs (ECDSA) or agrees on a key (ECDH)"
    } else {
        "signs or encrypts"
    };
    Some(property(
        "stackvet:key",
        format!("The code makes a key of this kind, and does not say here whether it {either}."),
    ))
}

/// What the calls do, in CycloneDX's words. One that makes a cipher or a signer its code may use either way is `unknown`.
fn functions(used: &Used) -> BTreeSet<&'static str> {
    (used.does.iter())
        .map(|does| match *does {
            "cipher" | "signature" | "agreement" => "unknown",
            word => word,
        })
        .collect()
}

fn algorithm_properties(algorithm: &Algorithm, used: &Used) -> Value {
    let mut out = Map::new();
    out.insert("primitive".to_owned(), json!(algorithm.primitive));
    for (name, said) in [
        ("parameterSetIdentifier", algorithm.parameter.as_deref()),
        ("mode", algorithm.mode),
        ("padding", algorithm.padding),
        ("curve", algorithm.curve),
    ] {
        if let Some(said) = said {
            out.insert(name.to_owned(), json!(said));
        }
    }
    out.insert("cryptoFunctions".to_owned(), json!(functions(used)));
    // 0 is CycloneDX's word for one that meets none of NIST's categories.
    match algorithm.quantum {
        Quantum::Broken(_) => out.insert("nistQuantumSecurityLevel".to_owned(), json!(0)),
        Quantum::Category(n) => out.insert("nistQuantumSecurityLevel".to_owned(), json!(n)),
        Quantum::NotSettled => None,
    };
    Value::Object(out)
}

fn quantum_line(quantum: Quantum) -> Option<Value> {
    let said = match quantum {
        Quantum::Broken(family) => format!(
            "A large quantum computer would break it. NIST IR 8547 lists {family} as deprecated after 2030 and \
             disallowed after 2035."
        ),
        Quantum::Category(n) => {
            format!(
                "NIST IR 8547 gives it security category {n}, of 1 to 5, against a large quantum computer."
            )
        }
        Quantum::NotSettled => return None,
    };
    Some(property("stackvet:quantum", said))
}

#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod where_tests;
