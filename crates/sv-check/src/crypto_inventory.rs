//! A cryptographic inventory drafted from what the code shows, for the key-management questions (backlog 0494; ADR-022,
//! Later).
//!
//! V11.1.2 asks for a cryptographic inventory: every key, algorithm, and certificate the app uses, and where each may
//! be used. V11.1.1 asks for a key-management policy: where keys come from, and who else has them. An owner who is not
//! a programmer cannot write either from memory, but can start from what `sv` reads:
//!
//! - the places the code hashes, encrypts, signs, derives a key from a password, or makes random bytes for a secret;
//! - the files whose names say they hold a key or a certificate, named and never read;
//! - the cryptography libraries among the app's packages;
//! - the settings the code reads a secret from (`SECRET_KEY`, `JWT_SECRET`), by name, never the value.
//!
//! # It finds, and does not judge
//!
//! Like a locator (`crate::locate`), this makes no finding and credits nothing. It is a draft for the owner to correct:
//! a call it names may do something else, and a key may be made or kept in a way it does not read.

use regex::Regex;
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use sv_frameworks::said;
use sv_frameworks::told::Said;

/// The most places of each kind a question shows; the rest are counted.
pub const MOST_PLACES: usize = 25;

/// What the draft is, and what it is not, shown above it.
pub const INVENTORY_SAYS: &str = "A first draft of a cryptographic inventory, from what StackVet read: where the code \
     hashes, encrypts, signs, or makes keys, the files named as keys or certificates (never opened), the cryptography \
     libraries among the app's packages, and the settings it reads secrets from (names only). These are where to look, \
     not evidence: correct the draft, add what it missed, and say where each key comes from and who else has it.";

/// Kinds of use, each with a pattern for a call that does it. The first that matches a line names it.
static USES: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        (
            "password hashing",
            r"\b(bcrypt\.(?:hashpw|hashSync|hash|gensalt|genSalt)|argon2\.(?:hash|PasswordHasher)|PasswordHasher\(|scrypt(?:Sync)?\(|pbkdf2(?:Sync|_hmac)?\(|make_password\(|generate_password_hash\(|check_password_hash\()",
        ),
        (
            "key generation",
            r"\b(generateKeyPair(?:Sync)?|generate_private_key|RSA\.generate|KeyPairGenerator\.getInstance|crypto\.subtle\.generateKey|Fernet\.generate_key)\b",
        ),
        (
            "encryption",
            r"\b(createCipheriv|createDecipheriv|Fernet\(|AES\.new|AESGCM\(|ChaCha20Poly1305\(|Cipher\.getInstance|crypto\.subtle\.(?:encrypt|decrypt)|CryptoJS\.AES\.\w+|SecretBox\(|Box\()",
        ),
        (
            "signing or a token",
            r"\b(jwt\.(?:sign|encode|verify|decode)\b|createSign\(|createVerify\(|crypto\.sign\(|crypto\.verify\(|crypto\.subtle\.(?:sign|verify)|URLSafe(?:Timed)?Serializer\(|Signature\.getInstance)",
        ),
        (
            "a keyed hash (HMAC)",
            r"\b(createHmac|hmac\.new|HMAC\.new|Mac\.getInstance|OpenSSL::HMAC)\b",
        ),
        (
            "hashing",
            r"\b(createHash|hashlib\.(?:sha\d+|md5|sha1|blake2\w|new)|MessageDigest\.getInstance|crypto\.subtle\.digest|Digest::\w+)\b",
        ),
        (
            "random bytes for a secret",
            r"\b(randomBytes|secrets\.token_\w+|os\.urandom|crypto\.getRandomValues|SecureRandom)\b",
        ),
    ]
    .into_iter()
    .map(|(kind, pattern)| (kind, Regex::new(pattern).expect("a use pattern compiles")))
    .collect()
});

/// A setting the code reads, by its name: `os.environ["X"]`, `os.environ.get("X")`, `os.getenv("X")`,
/// `process.env.X`, `process.env["X"]`, `ENV["X"]`, `ENV.fetch("X")`.
static SETTING_READ: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:os\.environ(?:\.get)?\s*[\[(]\s*|os\.getenv\s*\(\s*|ENV(?:\.fetch)?\s*[\[(]\s*|process\.env\[\s*)['"]([A-Za-z_][A-Za-z0-9_]*)['"]|process\.env\.([A-Za-z_][A-Za-z0-9_]*)"#)
        .expect("the setting pattern compiles")
});

/// A setting whose name says it holds a secret.
static SECRET_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(secret|private|signing|encryption|_key$|^key$|_keys$|token_key|salt|pepper|cert|passphrase)")
        .expect("the secret name pattern compiles")
});

/// A file whose name says it holds a key or a certificate.
const KEY_FILE_ENDINGS: &[&str] = &[
    ".pem",
    ".key",
    ".p12",
    ".pfx",
    ".jks",
    ".keystore",
    ".crt",
    ".cer",
    ".der",
    ".p8",
];

/// Packages that do cryptography, by the name a package list gives.
const LIBRARIES: &[&str] = &[
    "cryptography",
    "pycryptodome",
    "pycryptodomex",
    "pycrypto",
    "pynacl",
    "bcrypt",
    "argon2-cffi",
    "passlib",
    "pyjwt",
    "python-jose",
    "jwcrypto",
    "itsdangerous",
    "pyopenssl",
    "bcryptjs",
    "argon2",
    "jsonwebtoken",
    "jose",
    "crypto-js",
    "node-forge",
    "tweetnacl",
    "libsodium-wrappers",
    "@noble/hashes",
    "@noble/curves",
    "jwt",
    "rbnacl",
    "golang.org/x/crypto",
    "github.com/golang-jwt/jwt/v5",
    "firebase/php-jwt",
    "defuse/php-encryption",
];

/// One place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// What it is: "hashing, `createHash`", "a key or certificate file", "the setting `JWT_SECRET`".
    pub what: Said,
    pub file: String,
    pub line: usize,
}

/// The draft.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CryptoInventory {
    pub uses: Vec<Place>,
    pub key_files: Vec<String>,
    pub libraries: Vec<String>,
    pub settings: Vec<Place>,
    /// Places past `MOST_PLACES`, of any kind, counted and not kept.
    pub more: usize,
}

impl CryptoInventory {
    pub fn is_empty(&self) -> bool {
        self.uses.is_empty()
            && self.key_files.is_empty()
            && self.libraries.is_empty()
            && self.settings.is_empty()
    }
}

/// Whether a file's name says it holds a key or a certificate.
pub(crate) fn is_key_file(relative: &str) -> bool {
    let lower = relative.to_lowercase();
    KEY_FILE_ENDINGS.iter().any(|e| lower.ends_with(e))
}

/// Whether a package, by its name in small letters, is one of the cryptography libraries known here.
pub(crate) fn is_library(name: &str) -> bool {
    LIBRARIES.contains(&name) || name.starts_with("@noble/")
}

/// The draft for an app: its own files, test code aside, and the packages its lists name.
pub fn read(listing: &sv_scan::files::Listing) -> CryptoInventory {
    let mut inventory = CryptoInventory::default();
    for entry in listing.app_files() {
        if listing.is_test_code(&entry.relative) {
            continue;
        }
        if is_key_file(&entry.relative) {
            inventory.key_files.push(entry.relative.clone());
            continue;
        }
        if entry.language.is_none() {
            continue;
        }
        let Ok(source) = entry.read_text() else {
            continue;
        };
        let (uses, settings) = in_text(
            &entry.relative,
            &without_rust_tests(entry.language, &source),
        );
        inventory.uses.extend(uses);
        inventory.settings.extend(settings);
    }
    let named: BTreeSet<String> = sv_scan::deps::read_in(listing)
        .into_iter()
        .map(|d| d.name.to_lowercase())
        .filter(|name| is_library(name))
        .collect();
    inventory.libraries = named.into_iter().collect();
    for list in [&mut inventory.uses, &mut inventory.settings] {
        inventory.more += list.len().saturating_sub(MOST_PLACES);
        list.truncate(MOST_PLACES);
    }
    inventory.more += inventory.key_files.len().saturating_sub(MOST_PLACES);
    inventory.key_files.truncate(MOST_PLACES);
    inventory
}

/// The first line of an import, in the languages whose calls are read.
static IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\s*(?:(?:import|using|use|pub use)\b\s*[^\s(=]|import\s*\($|from\s+[\w.]+\s+import\b|export\s*\{|(?:const|let|var)\s*\{[^}]*(?:$|\}\s*=\s*require\())",
    )
    .expect("the import pattern compiles")
});

/// The most lines one import is taken to run over.
const LONGEST_IMPORT: usize = 200;

/// The lines, counted from 1, that bring names in from elsewhere, each import with all of its lines. A name there is not a use
/// of what it names (backlog 1021).
pub(crate) fn import_lines(source: &str) -> BTreeSet<usize> {
    let lines: Vec<&str> = source.lines().collect();
    let mut out = BTreeSet::new();
    let mut at = 0;
    while at < lines.len() {
        if !IMPORT.is_match(lines[at]) {
            at += 1;
            continue;
        }
        let mut open = 0i32;
        let mut end = at;
        for (n, line) in lines.iter().enumerate().skip(at).take(LONGEST_IMPORT) {
            open += line.matches(['(', '{']).count() as i32;
            open -= line.matches([')', '}']).count() as i32;
            end = n;
            if open <= 0 {
                break;
            }
        }
        // A `{` that never closes, or that closes on something other than names from elsewhere, is not an import.
        let whole = lines[at..=end].join(" ");
        let first = lines[at].trim_start();
        let taken_apart = ["const", "let", "var"].iter().any(|w| first.starts_with(w));
        if open <= 0 && (!taken_apart || whole.contains("require(")) {
            out.extend(at + 1..=end + 1);
            at = end + 1;
        } else {
            at += 1;
        }
    }
    out
}

/// `source` with the lines Rust compiles only for its tests left empty, so every other line keeps its number (backlog 1021).
/// Read as findings are (`crate::finding::rust_test_lines`).
pub(crate) fn without_rust_tests<'a>(language: Option<&str>, source: &'a str) -> Cow<'a, str> {
    if language != Some("rust") || !source.contains("test") {
        return Cow::Borrowed(source);
    }
    let tests = crate::finding::rust_test_lines(source);
    if tests.is_empty() {
        return Cow::Borrowed(source);
    }
    let kept: Vec<&str> = source
        .lines()
        .enumerate()
        .map(|(n, line)| {
            let test = tests
                .iter()
                .any(|(first, last)| (*first..=*last).contains(&(n + 1)));
            if test { "" } else { line }
        })
        .collect();
    Cow::Owned(kept.join("\n"))
}

/// The uses and the secret settings in one file.
pub fn in_text(file: &str, source: &str) -> (Vec<Place>, Vec<Place>) {
    let mut uses = Vec::new();
    let mut settings = Vec::new();
    let imports = import_lines(source);
    for (n, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        if let Some((kind, m)) = USES
            .iter()
            .find_map(|(kind, re)| re.captures(line).map(|m| (kind, m)))
            .filter(|(_, m)| {
                let end = m.get(0).map_or(0, |whole| whole.end());
                // An import that calls something on the same line is still read.
                !imports.contains(&(n + 1))
                    || m[0].ends_with('(')
                    || line[end..].trim_start().starts_with('(')
            })
        {
            uses.push(Place {
                what: said![*kind, ", `", m[1].trim_end_matches('(').to_owned(), "`"],
                file: file.to_owned(),
                line: n + 1,
            });
        }
        for m in SETTING_READ.captures_iter(line) {
            let Some(name) = m.get(1).or(m.get(2)) else {
                continue;
            };
            if SECRET_NAME.is_match(name.as_str()) {
                settings.push(Place {
                    what: said!["the setting `", name.as_str().to_owned(), "`"],
                    file: file.to_owned(),
                    line: n + 1,
                });
            }
        }
    }
    (uses, settings)
}

#[cfg(test)]
mod tests;
