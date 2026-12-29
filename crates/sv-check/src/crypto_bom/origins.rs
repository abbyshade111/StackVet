//! Which library a call comes from, as far as the file shows (ADR-183, backlog 1022). The name a call starts with is looked up
//! among the names the file brings in, and nothing else is used: two packages can offer one algorithm, so the
//! algorithm's own name ties it to neither.
//!
//! This says which module the code names. Which package and version that is comes from the app's lists of packages, and
//! is decided in `super::Packages`.

use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::LazyLock;

/// Cryptography that comes with a language or a browser. It is no package, and no lockfile has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BuiltIn {
    pub id: &'static str,
    pub name: &'static str,
    /// What does the work, and what decides its version.
    pub about: &'static str,
}

pub const NODE: BuiltIn = BuiltIn {
    id: "node",
    name: "Node.js crypto module",
    about: "It comes with Node.js, whose version decides which it is.",
};
pub const WEB: BuiltIn = BuiltIn {
    id: "web-crypto",
    name: "Web Crypto API",
    about: "It comes with the browser, or with the server's JavaScript runtime, whose version decides which it is.",
};
pub const PYTHON: BuiltIn = BuiltIn {
    id: "python",
    name: "Python standard library",
    about: "It comes with Python, which may hand the work to the OpenSSL it was built with.",
};
pub const GO: BuiltIn = BuiltIn {
    id: "go",
    name: "Go standard library",
    about: "It comes with Go, and the version of Go that builds the app decides which it is.",
};
pub const JAVA: BuiltIn = BuiltIn {
    id: "java",
    name: "Java cryptography API",
    about: "It comes with Java. The provider that does the work is chosen when the app runs, and can be another library.",
};
pub const DOTNET: BuiltIn = BuiltIn {
    id: "dotnet",
    name: ".NET cryptography (System.Security.Cryptography)",
    about: "It comes with .NET, which hands the work to the operating system's own library.",
};
pub const RUBY: BuiltIn = BuiltIn {
    id: "ruby",
    name: "Ruby standard library",
    about: "It comes with Ruby, which may hand the work to the OpenSSL it was built with.",
};
pub const PHP: BuiltIn = BuiltIn {
    id: "php",
    name: "PHP built-in functions",
    about: "They come with PHP, which may hand the work to the OpenSSL it was built with.",
};

/// Where a call comes from, in the code's words.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    BuiltIn(BuiltIn),
    /// One of these packages, by the names their own registry has them under. More than one when one module name belongs
    /// to several, as Python's `Crypto` does.
    Package {
        /// As `crate::sbom::Component` names it.
        ecosystem: &'static str,
        names: Vec<String>,
    },
}

/// The names a file brings in, each with the modules it can be. Two when a file tries one and falls back to another.
pub struct Origins<'a> {
    language: &'a str,
    source: &'a str,
    names: BTreeMap<String, BTreeSet<String>>,
}

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("an import pattern compiles")
}

/// `import a, { b as c } from 'm'` and `import * as a from 'm'`.
static JS_IMPORT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?m)^\s*import\s+([^'";]+?)\s+from\s*["']([^"']+)["']"#));
/// `const a = require('m')`, `const { a: b } = require('m')`, and the same with `await import('m')`.
static JS_REQUIRE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?m)^\s*(?:const|let|var)\s+(\w+|\{[^}]*\})\s*=\s*(?:require|await\s+import)\s*\(\s*["']([^"']+)["']\s*\)"#,
    )
});
static PY_FROM: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*from\s+([\w.]+)\s+import\s+(\([^)]*\)|[^\n(#]+)"));
static PY_IMPORT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^\s*import\s+([^\n#;]+)"));
static GO_BLOCK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?m)^import\s*(?:\(([^)]*)\)|([^\n(]+))"#));
static GO_ONE: LazyLock<Regex> = LazyLock::new(|| pattern(r#"(?m)^\s*(\w+)?\s*"([^"]+)""#));
static RUST_USE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+(?:::)?([^;]+);"));
static JVM_IMPORT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*import\s+(?:static\s+)?([\w.]+)\.(\w+|\*)"));
static PHP_USE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*use\s+\\?([\w\\]+?)(?:\s+as\s+(\w+))?\s*;"));
/// `a`, `a as b`, and `a: b`, in a list of names.
static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"(\w+)(?:\s+as\s+(\w+)|\s*:\s*(\w+))?"));
/// A path in Rust, such as `aes::Aes256` or `Sha256`.
static RUST_PATH: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z_]\w*(?:::[A-Za-z_]\w*)*"));

impl<'a> Origins<'a> {
    pub fn of(language: &'a str, source: &'a str) -> Origins<'a> {
        let mut out = Origins {
            language,
            source,
            names: BTreeMap::new(),
        };
        match language {
            "javascript" | "typescript" => out.javascript(),
            "python" => out.python(),
            "go" => out.go(),
            "rust" => {
                for m in RUST_USE.captures_iter(source) {
                    out.rust_tree("", m.get(1).map_or("", |t| t.as_str()));
                }
            }
            "java" | "kotlin" => {
                for m in JVM_IMPORT.captures_iter(source) {
                    out.bring(&m[2], &m[1]);
                }
            }
            "php" => {
                for m in PHP_USE.captures_iter(source) {
                    let last = m[1].rsplit('\\').next().unwrap_or_default().to_owned();
                    out.bring(m.get(2).map_or(&last, |n| n.as_str()), &m[1]);
                }
            }
            _ => {}
        }
        out
    }

    fn bring(&mut self, name: &str, module: &str) {
        self.names
            .entry(name.to_owned())
            .or_default()
            .insert(module.to_owned());
    }

    fn javascript(&mut self) {
        let source = self.source;
        for m in (JS_IMPORT.captures_iter(source)).chain(JS_REQUIRE.captures_iter(source)) {
            // What is outside the braces is the whole module, by a name of the file's own.
            let (before, inside) = m[1].split_once('{').unwrap_or((&m[1], ""));
            for whole in before.split(',') {
                let name = whole.trim().trim_start_matches("* as ").trim();
                if !name.is_empty() && !name.starts_with("type ") {
                    self.bring(name, &m[2]);
                }
            }
            self.listed(inside, &m[2]);
        }
    }

    /// Names in a list, each with the one the file calls it by.
    fn listed(&mut self, names: &str, module: &str) {
        for m in NAME.captures_iter(names) {
            let here = m.get(2).or(m.get(3)).or(m.get(1));
            self.bring(here.map_or("", |n| n.as_str()), module);
        }
    }

    fn python(&mut self) {
        let source = self.source;
        for m in PY_FROM.captures_iter(source) {
            self.listed(&m[2], &m[1]);
        }
        for m in PY_IMPORT.captures_iter(source) {
            for one in m[1].split(',') {
                let mut words = one.split_whitespace();
                let module = words.next().unwrap_or_default();
                let here = match (words.next(), words.next()) {
                    (Some("as"), Some(name)) => name,
                    _ => module.split('.').next().unwrap_or_default(),
                };
                self.bring(here, module);
            }
        }
    }

    fn go(&mut self) {
        let source = self.source;
        for block in GO_BLOCK.captures_iter(source) {
            let text = block.get(1).or(block.get(2)).map_or("", |t| t.as_str());
            for m in GO_ONE.captures_iter(text) {
                let path = &m[2];
                // `/v5` at the end is a version and not the package's name.
                let last = (path.rsplit('/'))
                    .find(|part| !is_go_version(part))
                    .unwrap_or_default();
                self.bring(m.get(1).map_or(last, |n| n.as_str()), path);
            }
        }
    }

    /// `aes::{Aes256, cipher::KeyInit as K}`: each name, with the crate it comes from.
    fn rust_tree(&mut self, before: &str, tree: &str) {
        let tree = tree.trim();
        let at = tree.find('{');
        let (path, inside) = at.map_or((tree, None), |i| {
            let end = tree.rfind('}').unwrap_or(tree.len()).max(i + 1);
            (&tree[..i], Some(&tree[i + 1..end]))
        });
        let path = format!("{before}{}", path.trim());
        if let Some(inside) = inside {
            let (mut depth, mut start) = (0i32, 0);
            for (i, c) in inside.char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    ',' if depth == 0 => {
                        self.rust_tree(&path, &inside[start..i]);
                        start = i + 1;
                    }
                    _ => {}
                }
            }
            if !inside[start..].trim().is_empty() {
                self.rust_tree(&path, &inside[start..]);
            }
            return;
        }
        let (path, here) = path
            .split_once(" as ")
            .map_or((path.as_str(), None), |(p, n)| (p.trim(), Some(n.trim())));
        let mut parts = path.rsplit("::");
        let mut last = parts.next().unwrap_or_default();
        if last == "self" {
            last = parts.next().unwrap_or_default();
        }
        let root = path.split("::").next().unwrap_or_default();
        self.bring(here.unwrap_or(last), root);
    }

    /// Where the call at `at` comes from. Each entry is one library it uses, given as everything the file says it could be;
    /// none when the file does not say.
    pub fn at(&self, at: &Range<usize>) -> Vec<Vec<Origin>> {
        let written = &self.source[at.clone()];
        let one = |origin: Option<Origin>| origin.map(|o| vec![o]).into_iter().collect();
        match self.language {
            "rust" => return self.rust(at),
            "ruby" => return one(ruby(written)),
            "php" => return one(self.php(written)),
            "csharp" => {
                let ours = ["System.Security.Cryptography", "Org.BouncyCastle"]
                    .map(|name| self.source.contains(name));
                return one((ours == [true, false]).then_some(Origin::BuiltIn(DOTNET)));
            }
            _ => {}
        }
        let path = self.path(at);
        // `new SignJWT(x).setProtectedHeader(`: what it is called on is a call itself, so the name is looked for by itself.
        let root = if written.starts_with("setProtectedHeader") {
            "SignJWT"
        } else {
            root_of(&path)
        };
        let Some(modules) = self.names.get(root) else {
            return one(match self.language {
                "javascript" | "typescript" => web(&path),
                "java" | "kotlin" => self.java_by_star(root),
                _ => None,
            });
        };
        let could_be: Option<Vec<Origin>> = modules.iter().map(|m| self.origin(root, m)).collect();
        // One the file may take from a module `sv` cannot place is not placed.
        could_be.filter(|all| !all.is_empty()).into_iter().collect()
    }

    /// The whole of the name a call is made by, with what comes before the part a pattern matched: `crypto.createHash`.
    fn path(&self, at: &Range<usize>) -> String {
        let mut start = at.start;
        let mut after = self.source[at.clone()].chars().next().unwrap_or(' ');
        for (i, c) in self.source[..at.start].char_indices().rev() {
            // `a?.b` and `a!.b` are one name. `!a.b` is the opposite of one, and `x ?a.b` a choice of one.
            let joins = matches!(c, '?' | '!') && after == '.';
            if !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.') || joins) {
                break;
            }
            (start, after) = (i, c);
        }
        let whole = &self.source[start..at.end];
        whole.strip_prefix("new ").unwrap_or(whole).to_owned()
    }

    fn origin(&self, name: &str, module: &str) -> Option<Origin> {
        match self.language {
            "javascript" | "typescript" => javascript_module(module),
            "python" => python_module(module, name),
            "go" => Some(go_module(module)),
            _ => java_module(module),
        }
    }

    fn java_by_star(&self, root: &str) -> Option<Origin> {
        // Every name these patterns look for that Java's own packages have.
        const OURS: &[&str] = &[
            "MessageDigest",
            "Cipher",
            "Signature",
            "Mac",
            "KeyPairGenerator",
            "KeyGenerator",
            "KeyAgreement",
            "SecretKeyFactory",
            "SecureRandom",
        ];
        let stars = self.names.get("*")?;
        // With another package brought in whole, the name could be from there.
        let all_ours = stars.iter().all(|m| java_module(m).is_some());
        (OURS.contains(&root) && all_ours).then_some(Origin::BuiltIn(JAVA))
    }

    fn php(&self, written: &str) -> Option<Origin> {
        if let Some((class, _)) = written.split_once("::") {
            let from = self.names.get(class)?;
            return (from.iter().all(|m| m.starts_with("Firebase\\JWT")))
                .then(|| package("PHP", &["firebase/php-jwt"]));
        }
        Some(Origin::BuiltIn(PHP))
    }

    /// Rust writes a type inside another, `Hmac<Sha256>`, so one use can come from two crates.
    fn rust(&self, at: &Range<usize>) -> Vec<Vec<Origin>> {
        let mut out = Vec::new();
        let written = &self.source[self.rust_start(at)..at.end];
        for path in RUST_PATH.find_iter(written) {
            let root = path.as_str().split("::").next().unwrap_or_default();
            let modules = self.names.get(root);
            // A path written out in full starts with the crate's own name. A single word that no `use` brings in does not.
            let crates: Vec<&str> = match modules {
                Some(found) => found.iter().map(String::as_str).collect(),
                None if path.as_str().contains("::") || written[path.end()..].starts_with("::") => {
                    vec![root]
                }
                None => continue,
            };
            let ours = ["crate", "self", "super", "std", "core", "alloc"];
            if crates.iter().any(|c| ours.contains(c)) {
                continue;
            }
            let origins: Vec<Origin> = crates.iter().map(|c| package("Rust", &[c])).collect();
            if !out.contains(&origins) {
                out.push(origins);
            }
        }
        out
    }

    fn rust_start(&self, at: &Range<usize>) -> usize {
        self.source[..at.start]
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphanumeric() || matches!(c, '_' | ':'))
            .last()
            .map_or(at.start, |(i, _)| i)
    }
}

fn root_of(path: &str) -> &str {
    path.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
        .next()
        .unwrap_or_default()
}

fn package(ecosystem: &'static str, names: &[&str]) -> Origin {
    Origin::Package {
        ecosystem,
        names: names.iter().map(|n| (*n).to_owned()).collect(),
    }
}

fn is_go_version(part: &str) -> bool {
    part.strip_prefix('v')
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// The browser's own `crypto`, which no file imports.
fn web(path: &str) -> Option<Origin> {
    let path = ["window.", "self.", "globalThis."]
        .iter()
        .find_map(|p| path.strip_prefix(p))
        .unwrap_or(path);
    let of = path.strip_prefix("crypto.")?;
    ["subtle.", "getRandomValues", "randomUUID"]
        .iter()
        .any(|p| of.starts_with(p))
        .then_some(Origin::BuiltIn(WEB))
}

fn javascript_module(module: &str) -> Option<Origin> {
    let name = module.strip_prefix("node:").unwrap_or(module);
    if name == "crypto" || name.starts_with("crypto/") {
        return Some(Origin::BuiltIn(NODE));
    }
    // A file of the app's own, or a short name its build gives one.
    if name.starts_with(['.', '/', '~', '#']) || name.starts_with("@/") {
        return None;
    }
    let parts = if name.starts_with('@') { 2 } else { 1 };
    let whole: Vec<&str> = name.split('/').take(parts).collect();
    Some(package("npm", &[&whole.join("/")]))
}

/// Python's modules and packages have names of their own, so only those known are placed.
fn python_module(module: &str, name: &str) -> Option<Origin> {
    let packages: &[&str] = match module.split('.').next()? {
        "hashlib" | "hmac" | "secrets" => return Some(Origin::BuiltIn(PYTHON)),
        "os" if name == "os" || name == "urandom" => return Some(Origin::BuiltIn(PYTHON)),
        "cryptography" => &["cryptography"],
        "Crypto" => &["pycryptodome", "pycrypto"],
        "Cryptodome" => &["pycryptodomex"],
        "jwt" => &["pyjwt", "jwt"],
        "jose" => &["python-jose", "jose"],
        "nacl" => &["pynacl"],
        "bcrypt" => &["bcrypt"],
        "argon2" => &["argon2-cffi"],
        _ => return None,
    };
    Some(package("Python", packages))
}

fn go_module(path: &str) -> Origin {
    // Only a package from elsewhere starts with a host's name.
    if path
        .split('/')
        .next()
        .is_some_and(|host| host.contains('.'))
    {
        package("Go", &[path])
    } else {
        Origin::BuiltIn(GO)
    }
}

fn java_module(module: &str) -> Option<Origin> {
    ["java.security", "javax.crypto"]
        .iter()
        .any(|p| module == *p || module.starts_with(&format!("{p}.")))
        .then_some(Origin::BuiltIn(JAVA))
}

/// Ruby has no names of a file's own for these: the constant is the library's.
fn ruby(written: &str) -> Option<Origin> {
    Some(match root_of(written) {
        "BCrypt" => package("Ruby", &["bcrypt"]),
        "JWT" => package("Ruby", &["jwt"]),
        "OpenSSL" | "Digest" | "SecureRandom" | "PKey" => Origin::BuiltIn(RUBY),
        _ => return None,
    })
}

#[cfg(test)]
#[path = "origins_tests.rs"]
mod tests;
