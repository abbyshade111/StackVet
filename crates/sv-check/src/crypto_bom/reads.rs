//! Which algorithm each call names (ADR-183). A call is read with everything between its parentheses, over as many lines
//! as it takes, and only the words that name an algorithm, a size, a mode, or a curve are looked at. Nothing else a call
//! was given is kept, since it may be a key.

use super::names::{self, Algorithm};
use super::origins::{Origin, Origins};
use regex::{Captures, Regex};
use std::ops::Range;
use std::sync::LazyLock;

/// The languages whose calls are read for an algorithm's name. Code in any other is counted, and said not to be read.
pub const LANGUAGES: &[&str] = &[
    "javascript",
    "typescript",
    "python",
    "java",
    "kotlin",
    "go",
    "ruby",
    "php",
    "csharp",
    "rust",
];

/// What a call says of its algorithm.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Said {
    Named(Algorithm),
    /// Random bytes from the operating system, which chooses how they are made.
    SystemRandom,
    /// It uses cryptography, and its words do not say which: what it does, in words.
    NotNamed(String),
}

/// One use, on one line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Use {
    /// Counted from 1.
    pub line: usize,
    pub said: Said,
    /// What the call does: one of CycloneDX's `cryptoFunctions` words, or `cipher`, `signature`, or `agreement` for one
    /// that makes something its code may use either way.
    pub does: &'static str,
    /// The call's own name, without anything it was given.
    pub call: String,
    /// The libraries it comes from, each as everything the file says it could be. Empty when the file does not say.
    pub from: Vec<Vec<Origin>>,
}

/// The most of a call's text that is read, so one left open by mistake does not take in the rest of the file.
const LONGEST_CALL: usize = 1200;

struct Call<'a> {
    /// The word the pattern caught, when it catches one: `sha256` in `hashlib.sha256(`.
    word: &'a str,
    /// What is between the parentheses.
    given: &'a str,
    /// What follows it, for a size set on the next line.
    after: &'a str,
    does: &'static str,
}

type Resolve = fn(&Call) -> Vec<Said>;

struct Row {
    languages: &'static [&'static str],
    pattern: Regex,
    does: &'static str,
    resolve: Resolve,
}

const JS: &[&str] = &["javascript", "typescript"];
const PY: &[&str] = &["python"];
const JVM: &[&str] = &["java", "kotlin"];
const GO: &[&str] = &["go"];
const RB: &[&str] = &["ruby"];
const PHP: &[&str] = &["php"];
const CS: &[&str] = &["csharp"];
const RS: &[&str] = &["rust"];

static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    let row = |languages, pattern: &str, does, resolve: Resolve| Row {
        languages,
        pattern: Regex::new(pattern).expect("a call pattern compiles"),
        does,
        resolve,
    };
    vec![
        // JavaScript and TypeScript: Node's crypto, the browser's, and common packages.
        row(JS, r"\bcreateHash\s*\(", "digest", |c| {
            one(c, c.text(0).and_then(names::hash))
        }),
        row(JS, r"\bcreateHmac\s*\(", "tag", |c| keyed(c, c.text(0))),
        row(JS, r"\bcreateCipheriv\s*\(", "encrypt", |c| {
            one(c, c.text(0).and_then(names::cipher))
        }),
        row(JS, r"\bcreateDecipheriv\s*\(", "decrypt", |c| {
            one(c, c.text(0).and_then(names::cipher))
        }),
        row(JS, r"\b(?:createSign|crypto\.sign)\s*\(", "sign", signed),
        row(
            JS,
            r"\b(?:createVerify|crypto\.verify)\s*\(",
            "verify",
            signed,
        ),
        row(JS, r"\bgenerateKeyPair(?:Sync)?\s*\(", "keygen", |c| {
            let on = c.field("namedCurve").and_then(names::curve);
            one(
                c,
                c.text(0)
                    .and_then(|kind| names::key_kind(kind, c.number("modulusLength"), on)),
            )
        }),
        row(JS, r"\bcreateECDH\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::elliptic(
                    c.text(0).and_then(names::curve),
                    true,
                    false,
                )),
            )
        }),
        row(JS, r"\bcreateDiffieHellman\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::diffie_hellman(c.argument(0).and_then(whole_number))),
            )
        }),
        row(
            JS,
            r"\b(?:getDiffieHellman|createDiffieHellmanGroup)\s*\(",
            "keygen",
            |c| one(c, Some(names::diffie_hellman(c.text(0).and_then(modp)))),
        ),
        row(JS, r"\bpbkdf2(?:Sync)?\s*\(", "keyderive", |c| {
            derived(c, "PBKDF2", c.text(4))
        }),
        row(JS, r"\bscrypt(?:Sync)?\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("scrypt")))
        }),
        row(JS, r"\bhkdf(?:Sync)?\s*\(", "keyderive", |c| {
            derived(c, "HKDF", c.text(0))
        }),
        row(JS, r"\bsubtle\.digest\s*\(", "digest", |c| {
            one(c, c.text(0).or(c.field("name")).and_then(names::hash))
        }),
        row(JS, r"\bsubtle\.encrypt\s*\(", "encrypt", web),
        row(JS, r"\bsubtle\.decrypt\s*\(", "decrypt", web),
        row(JS, r"\bsubtle\.sign\s*\(", "sign", web),
        row(JS, r"\bsubtle\.verify\s*\(", "verify", web),
        row(JS, r"\bsubtle\.generateKey\s*\(", "keygen", web),
        row(
            JS,
            r"\bsubtle\.(?:deriveKey|deriveBits)\s*\(",
            "keyderive",
            web,
        ),
        row(JS, r"\bjwt\.sign\s*\(", "sign", tokens),
        row(JS, r"\bjwt\.verify\s*\(", "verify", tokens),
        row(JS, r"\bsetProtectedHeader\s*\(", "sign", |c| {
            one(c, c.field("alg").and_then(names::token))
        }),
        row(
            JS,
            r"\bCryptoJS\.(MD5|SHA1|SHA224|SHA256|SHA384|SHA512|RIPEMD160)\s*\(",
            "digest",
            |c| one(c, names::hash(c.word)),
        ),
        row(
            JS,
            r"\bCryptoJS\.Hmac(MD5|SHA1|SHA224|SHA256|SHA384|SHA512)\s*\(",
            "tag",
            |c| keyed(c, Some(c.word)),
        ),
        row(
            JS,
            r"\bCryptoJS\.(AES|DES|TripleDES|RC4)\.encrypt\s*\(",
            "encrypt",
            |c| one(c, names::cipher(c.word)),
        ),
        row(
            JS,
            r"\bCryptoJS\.(AES|DES|TripleDES|RC4)\.decrypt\s*\(",
            "decrypt",
            |c| one(c, names::cipher(c.word)),
        ),
        row(
            JS,
            r"\bbcrypt(?:js)?\.(?:hash|hashSync|genSalt|genSaltSync)\s*\(",
            "keyderive",
            |c| one(c, Some(names::derivation("bcrypt"))),
        ),
        row(JS, r"\bargon2\.hash\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("Argon2")))
        }),
        row(
            JS,
            r"\b(?:randomBytes|crypto\.getRandomValues|crypto\.randomUUID)\s*\(",
            "generate",
            random,
        ),
        row(JS, r"\bjwtVerify\s*\(", "verify", tokens),
        // Python: the standard library, cryptography, PyCryptodome, PyNaCl, PyJWT, and password hashing packages.
        row(
            PY,
            r"\bhashlib\.(md5|sha1|sha224|sha256|sha384|sha512|sha3_\d+|shake_\d+|blake2[bs])\s*\(",
            "digest",
            |c| one(c, names::hash(c.word)),
        ),
        row(PY, r"\bhashlib\.new\s*\(", "digest", |c| {
            one(c, c.text(0).and_then(names::hash))
        }),
        row(PY, r"\bhashlib\.pbkdf2_hmac\s*\(", "keyderive", |c| {
            derived(c, "PBKDF2", c.text(0))
        }),
        row(PY, r"\bhashlib\.scrypt\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("scrypt")))
        }),
        row(PY, r"\bhmac\.(?:new|digest)\s*\(", "tag", |c| {
            keyed(c, c.any_hash())
        }),
        row(PY, r"\bHMAC\.new\s*\(", "tag", |c| keyed(c, c.any_hash())),
        row(PY, r"\bhashes\.Hash\s*\(", "digest", |c| {
            one(c, c.any_hash().and_then(names::hash))
        }),
        row(PY, r"\bhmac\.HMAC\s*\(", "tag", |c| keyed(c, c.any_hash())),
        row(PY, r"\bCipher\s*\(", "cipher", |c| {
            let mode = c.found(&MODE).unwrap_or_default();
            one(
                c,
                c.found(&ALGORITHM).and_then(|a| {
                    names::cipher(&format!("{a}{mode}")).or_else(|| names::cipher(a))
                }),
            )
        }),
        row(
            PY,
            r"\b(AESGCM|AESCCM|ChaCha20Poly1305)\s*\(",
            "cipher",
            |c| one(c, names::cipher(c.word)),
        ),
        row(PY, r"\b(AESGCM|AESCCM)\.generate_key\s*\(", "keygen", |c| {
            let bits = c
                .number("bit_length")
                .or(c.argument(0).and_then(whole_number));
            let sized = c.word.replacen(
                "AES",
                &format!("AES{}", bits.map_or(String::new(), |b| b.to_string())),
                1,
            );
            one(c, names::cipher(&sized))
        }),
        row(PY, r"\bFernet(?:\.generate_key)?\s*\(", "cipher", |c| {
            // Its specification fixes both parts, and offers no other.
            one(
                c,
                Some(names::sealed_box("Fernet (AES-128-CBC with HMAC-SHA-256)")),
            )
        }),
        row(PY, r"\brsa\.generate_private_key\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::rsa(
                    c.number("key_size")
                        .or(c.argument(1).and_then(whole_number)),
                )),
            )
        }),
        row(PY, r"\bdsa\.generate_private_key\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::dsa(
                    c.number("key_size")
                        .or(c.argument(0).and_then(whole_number)),
                )),
            )
        }),
        row(PY, r"\bdh\.generate_parameters\s*\(", "keygen", |c| {
            one(c, Some(names::diffie_hellman(c.number("key_size"))))
        }),
        row(PY, r"\bec\.generate_private_key\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::elliptic(
                    c.found(&EC_CURVE).and_then(names::curve),
                    false,
                    false,
                )),
            )
        }),
        row(
            PY,
            r"\b(Ed25519|Ed448|X25519|X448)PrivateKey\.generate\s*\(",
            "keygen",
            |c| one(c, names::key_kind(c.word, None, None)),
        ),
        row(PY, r"\bPBKDF2HMAC\s*\(", "keyderive", |c| {
            derived(c, "PBKDF2", c.any_hash())
        }),
        row(PY, r"\bHKDF(?:Expand)?\s*\(", "keyderive", |c| {
            derived(c, "HKDF", c.any_hash())
        }),
        row(PY, r"\bScrypt\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("scrypt")))
        }),
        row(
            PY,
            r"\b(AES|DES3|DES|ARC2|ARC4|Blowfish|CAST|ChaCha20_Poly1305|ChaCha20|Salsa20)\.new\s*\(",
            "cipher",
            |c| {
                let name = if c.word == "CAST" { "CAST5" } else { c.word };
                let mode = c.found(&MODE_CONSTANT).unwrap_or_default();
                one(
                    c,
                    names::cipher(&format!("{name}{mode}")).or_else(|| names::cipher(name)),
                )
            },
        ),
        row(PY, r"\bRSA\.generate\s*\(", "keygen", |c| {
            one(c, Some(names::rsa(c.first_number("bits"))))
        }),
        row(PY, r"\bDSA\.generate\s*\(", "keygen", |c| {
            one(c, Some(names::dsa(c.first_number("bits"))))
        }),
        row(PY, r"\bECC\.generate\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::elliptic(
                    c.field("curve").and_then(names::curve),
                    false,
                    false,
                )),
            )
        }),
        row(PY, r"\bSecretBox\s*\(", "cipher", |c| {
            one(c, Some(names::sealed_box("XSalsa20-Poly1305")))
        }),
        row(PY, r"\bjwt\.encode\s*\(", "sign", tokens),
        row(PY, r"\bjwt\.decode\s*\(", "verify", tokens),
        row(PY, r"\bbcrypt\.(?:hashpw|gensalt)\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("bcrypt")))
        }),
        row(
            PY,
            r"\b(?:secrets\.\w+|os\.urandom)\s*\(",
            "generate",
            random,
        ),
        // Java and Kotlin: every one is asked for by name.
        row(JVM, r"\bMessageDigest\.getInstance\s*\(", "digest", |c| {
            one(c, c.text(0).and_then(names::hash))
        }),
        row(JVM, r"\bCipher\.getInstance\s*\(", "cipher", |c| {
            one(c, c.text(0).and_then(names::cipher))
        }),
        row(JVM, r"\bSignature\.getInstance\s*\(", "signature", |c| {
            one(c, c.text(0).and_then(names::signature))
        }),
        row(JVM, r"\bMac\.getInstance\s*\(", "tag", |c| {
            keyed(
                c,
                c.text(0).and_then(|t| {
                    t.get(..4)
                        .filter(|h| h.eq_ignore_ascii_case("hmac"))
                        .map(|_| &t[4..])
                }),
            )
        }),
        row(
            JVM,
            r"\bKeyPairGenerator\.getInstance\s*\(",
            "keygen",
            |c| {
                let bits = c.found_after(&INITIALIZE).and_then(whole_number);
                let on = c.found_after(&EC_SPEC).and_then(names::curve);
                one(
                    c,
                    c.text(0).and_then(|kind| names::key_kind(kind, bits, on)),
                )
            },
        ),
        row(JVM, r"\bKeyGenerator\.getInstance\s*\(", "keygen", |c| {
            let bits = c.found_after(&INIT).and_then(whole_number);
            one(
                c,
                c.text(0).and_then(|kind| match kind.get(..4) {
                    Some(h) if h.eq_ignore_ascii_case("hmac") => {
                        Some(names::built_on("HMAC", "mac", Some(&kind[4..])))
                    }
                    _ => names::key_kind(kind, bits, None),
                }),
            )
        }),
        row(JVM, r"\bKeyAgreement\.getInstance\s*\(", "agreement", |c| {
            one(
                c,
                c.text(0).and_then(|kind| names::key_kind(kind, None, None)),
            )
        }),
        row(
            JVM,
            r"\bSecretKeyFactory\.getInstance\s*\(",
            "keyderive",
            |c| match c.text(0).and_then(|t| t.strip_prefix("PBKDF2WithHmac")) {
                Some(hash) => derived(c, "PBKDF2", Some(hash)),
                None => one(c, None),
            },
        ),
        row(
            JVM,
            r"\bnew\s+BCryptPasswordEncoder\s*\(|\bBCryptPasswordEncoder\s*\(",
            "keyderive",
            |c| one(c, Some(names::derivation("bcrypt"))),
        ),
        row(
            JVM,
            r"\bSecureRandom\s*\(|\bSecureRandom\.getInstance\w*\s*\(",
            "generate",
            random,
        ),
        // Go: the package is the algorithm.
        row(
            GO,
            r"\b((?:md5|sha1|sha256|sha512|sha3)\.(?:New|Sum)\w*)\s*\(",
            "digest",
            |c| one(c, go_hash(c.word).as_deref().and_then(names::hash)),
        ),
        row(GO, r"\bhmac\.New\s*\(", "tag", |c| {
            keyed(c, c.found(&GO_HASH).and_then(go_hash).as_deref())
        }),
        row(GO, r"\baes\.NewCipher\s*\(", "cipher", |c| {
            one(c, names::cipher("aes"))
        }),
        row(GO, r"\bdes\.NewCipher\s*\(", "cipher", |c| {
            one(c, names::cipher("des"))
        }),
        row(GO, r"\bdes\.NewTripleDESCipher\s*\(", "cipher", |c| {
            one(c, names::cipher("3des"))
        }),
        row(GO, r"\brc4\.NewCipher\s*\(", "cipher", |c| {
            one(c, names::cipher("rc4"))
        }),
        row(GO, r"\bchacha20poly1305\.New(X?)\s*\(", "cipher", |c| {
            one(c, names::cipher(&format!("{}chacha20poly1305", c.word)))
        }),
        row(GO, r"\brsa\.GenerateKey\s*\(", "keygen", |c| {
            one(c, Some(names::rsa(c.argument(1).and_then(whole_number))))
        }),
        row(GO, r"\becdsa\.GenerateKey\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::elliptic(
                    c.found(&GO_CURVE).and_then(names::curve),
                    false,
                    true,
                )),
            )
        }),
        row(GO, r"\becdh\.(P256|P384|P521|X25519)\s*\(", "keygen", |c| {
            one(c, Some(names::elliptic(names::curve(c.word), true, false)))
        }),
        row(GO, r"\bed25519\.GenerateKey\s*\(", "keygen", |c| {
            one(c, names::key_kind("ed25519", None, None))
        }),
        row(GO, r"\bmlkem\.GenerateKey(768|1024)\s*\(", "keygen", |c| {
            one(c, names::post_quantum(&format!("mlkem{}", c.word)))
        }),
        row(
            GO,
            r"\bbcrypt\.GenerateFromPassword\s*\(",
            "keyderive",
            |c| one(c, Some(names::derivation("bcrypt"))),
        ),
        row(GO, r"\bargon2\.(IDKey|Key)\s*\(", "keyderive", |c| {
            one(
                c,
                Some(names::derivation(if c.word == "IDKey" {
                    "Argon2id"
                } else {
                    "Argon2i"
                })),
            )
        }),
        row(GO, r"\bscrypt\.Key\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("scrypt")))
        }),
        row(GO, r"\bpbkdf2\.Key\s*\(", "keyderive", |c| {
            derived(c, "PBKDF2", c.found(&GO_HASH).and_then(go_hash).as_deref())
        }),
        // Ruby.
        row(
            RB,
            r"\bDigest::(MD5|SHA1|SHA256|SHA384|SHA512)\b",
            "digest",
            |c| one(c, names::hash(c.word)),
        ),
        row(
            RB,
            r"\bOpenSSL::Digest(?:\.new)?(?:\s*\(| )",
            "digest",
            |c| one(c, c.text(0).and_then(names::hash)),
        ),
        row(RB, r"\bOpenSSL::HMAC\.\w+(?:\s*\(| )", "tag", |c| {
            keyed(c, c.any_hash())
        }),
        row(
            RB,
            r"\bOpenSSL::Cipher(?:\.new)?(?:\s*\(| )",
            "cipher",
            |c| one(c, c.text(0).and_then(names::cipher)),
        ),
        row(
            RB,
            r"\bOpenSSL::Cipher::AES(128|192|256)?\.new(?:\s*\(| )",
            "cipher",
            |c| {
                let size = Some(c.word)
                    .filter(|w| !w.is_empty())
                    .or(c.argument(0).filter(|a| whole_number(a).is_some()));
                let mode = c.found(&RUBY_MODE).unwrap_or_default();
                one(
                    c,
                    names::cipher(&format!("aes{}{mode}", size.unwrap_or_default())),
                )
            },
        ),
        row(
            RB,
            r"\bPKey::RSA\.(?:new|generate)(?:\s*\(| )",
            "keygen",
            |c| one(c, Some(names::rsa(c.argument(0).and_then(whole_number)))),
        ),
        row(
            RB,
            r"\bPKey::EC\.(?:new|generate)(?:\s*\(| )",
            "keygen",
            |c| {
                one(
                    c,
                    Some(names::elliptic(
                        c.text(0).and_then(names::curve),
                        false,
                        false,
                    )),
                )
            },
        ),
        row(
            RB,
            r"\bBCrypt::Password\.create(?:\s*\(| )",
            "keyderive",
            |c| one(c, Some(names::derivation("bcrypt"))),
        ),
        row(RB, r"\bJWT\.encode(?:\s*\(| )", "sign", tokens),
        row(RB, r"\bJWT\.decode(?:\s*\(| )", "verify", tokens),
        row(RB, r"\bSecureRandom\.\w+", "generate", random),
        // PHP.
        row(PHP, r"\b(md5|sha1)\s*\(", "digest", |c| {
            one(c, names::hash(c.word))
        }),
        row(PHP, r"\bhash\s*\(", "digest", |c| match c.argument(1) {
            Some(_) => one(c, c.text(0).and_then(names::hash)),
            // PHP's own takes two or more: this is the app's.
            None => Vec::new(),
        }),
        row(PHP, r"\bhash_hmac\s*\(", "tag", |c| keyed(c, c.text(0))),
        row(PHP, r"\bhash_pbkdf2\s*\(", "keyderive", |c| {
            derived(c, "PBKDF2", c.text(0))
        }),
        row(PHP, r"\bopenssl_encrypt\s*\(", "encrypt", |c| {
            one(c, c.text(1).and_then(names::cipher))
        }),
        row(PHP, r"\bopenssl_decrypt\s*\(", "decrypt", |c| {
            one(c, c.text(1).and_then(names::cipher))
        }),
        row(PHP, r"\bpassword_hash\s*\(", "keyderive", |c| {
            one(
                c,
                match c.argument(1) {
                    Some("PASSWORD_BCRYPT") => Some(names::derivation("bcrypt")),
                    Some("PASSWORD_ARGON2ID") => Some(names::derivation("Argon2id")),
                    Some("PASSWORD_ARGON2I") => Some(names::derivation("Argon2i")),
                    _ => None,
                },
            )
        }),
        row(PHP, r"\bJWT::encode\s*\(", "sign", tokens),
        row(PHP, r"\bJWT::decode\s*\(", "verify", tokens),
        row(
            PHP,
            r"\b(?:random_bytes|openssl_random_pseudo_bytes)\s*\(",
            "generate",
            random,
        ),
        // C#.
        row(
            CS,
            r"\b(MD5|SHA1|SHA256|SHA384|SHA512)\.(?:Create|HashData)\w*\s*\(",
            "digest",
            |c| one(c, names::hash(c.word)),
        ),
        row(
            CS,
            r"\bHMAC(MD5|SHA1|SHA256|SHA384|SHA512)(?:\.HashData)?\s*\(",
            "tag",
            |c| keyed(c, Some(c.word)),
        ),
        row(
            CS,
            r"\b(Aes|TripleDES|DES|RC2)\.Create\s*\(",
            "cipher",
            |c| one(c, names::cipher(c.word)),
        ),
        row(
            CS,
            r"\bnew\s+(AesGcm|AesCcm|ChaCha20Poly1305)\s*\(",
            "cipher",
            |c| one(c, names::cipher(c.word)),
        ),
        row(
            CS,
            r"\b(?:RSA\.Create|new\s+RSACryptoServiceProvider)\s*\(",
            "keygen",
            |c| one(c, Some(names::rsa(c.argument(0).and_then(whole_number)))),
        ),
        row(CS, r"\bECDsa\.Create\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::elliptic(
                    c.found(&NET_CURVE).and_then(names::curve),
                    false,
                    true,
                )),
            )
        }),
        row(CS, r"\bECDiffieHellman\.Create\s*\(", "keygen", |c| {
            one(
                c,
                Some(names::elliptic(
                    c.found(&NET_CURVE).and_then(names::curve),
                    true,
                    false,
                )),
            )
        }),
        row(
            CS,
            r"\bRfc2898DeriveBytes(?:\.Pbkdf2)?\s*\(",
            "keyderive",
            |c| derived(c, "PBKDF2", c.any_hash()),
        ),
        row(CS, r"\bRandomNumberGenerator\.\w+\s*\(", "generate", random),
        // Rust.
        row(
            RS,
            r"\b(Md5|Sha1|Sha224|Sha256|Sha384|Sha512|Sha3_\d+|Blake2b512|Blake2s256)::(?:new|digest)\s*\(",
            "digest",
            |c| one(c, names::hash(c.word)),
        ),
        row(RS, r"\bHmac(?:::)?<\s*(\w+)\s*>", "tag", |c| {
            keyed(c, Some(c.word))
        }),
        row(
            RS,
            r"\b(Aes128Gcm|Aes256Gcm|X?ChaCha20Poly1305)::new\w*\s*\(",
            "cipher",
            |c| one(c, names::cipher(c.word)),
        ),
        row(RS, r"\bRsaPrivateKey::new\s*\(", "keygen", |c| {
            one(c, Some(names::rsa(c.argument(1).and_then(whole_number))))
        }),
        // Where the package's own name, or a constant's, is the algorithm.
        row(RS, r"\b(ed25519|x25519)_dalek::", "signature", |c| {
            one(c, names::key_kind(c.word, None, None))
        }),
        row(RS, r"\b(p256|p384|p521|k256)::", "signature", |c| {
            let on = if c.word == "k256" {
                "secp256k1"
            } else {
                c.word
            };
            one(c, Some(names::elliptic(names::curve(on), false, false)))
        }),
        // The mode is the wrapper around the cipher.
        row(
            RS,
            r"\bCtr(?:32|64|128)[BL]E\s*(?:::)?\s*<\s*(?:aes::)?(Aes(?:128|192|256))\b",
            "cipher",
            |c| one(c, names::cipher(&format!("{}ctr", c.word))),
        ),
        row(
            RS,
            r"\bpbkdf2(?:_hmac)?::<\s*(?:Hmac\s*<\s*)?(\w+)\s*>{1,2}\s*\(",
            "keyderive",
            |c| derived(c, "PBKDF2", Some(c.word)),
        ),
        row(RS, r"\bbcrypt_pbkdf\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("bcrypt-pbkdf")))
        }),
        row(RS, r"\baes::(Aes(?:128|192|256))\b", "cipher", |c| {
            one(c, names::cipher(c.word))
        }),
        row(
            RS,
            r"\baead::(AES_128_GCM|AES_256_GCM|CHACHA20_POLY1305)\b",
            "cipher",
            |c| one(c, names::cipher(c.word)),
        ),
        row(
            RS,
            r"\bdigest::(SHA256|SHA384|SHA512|SHA512_256)\b",
            "digest",
            |c| one(c, names::hash(c.word)),
        ),
        row(RS, r"\bhmac::HMAC_(SHA256|SHA384|SHA512)\b", "tag", |c| {
            keyed(c, Some(c.word))
        }),
        row(
            RS,
            r"\bgetrandom::(?:fill|getrandom)\s*\(|\bOsRng\b",
            "generate",
            random,
        ),
        row(RS, r"\bArgon2::(?:default|new)\s*\(", "keyderive", |c| {
            one(c, Some(names::derivation("Argon2")))
        }),
    ]
});

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("a pattern compiles")
}

static MODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bmodes\.([A-Z]+)"));
static ALGORITHM: LazyLock<Regex> = LazyLock::new(|| pattern(r"\balgorithms\.(\w+)"));
static MODE_CONSTANT: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bMODE_([A-Z]+)"));
static RUBY_MODE: LazyLock<Regex> = LazyLock::new(|| pattern(r":(\w{3})\b"));
static EC_CURVE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bec\.(SEC\w+)"));
static INITIALIZE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.initialize\s*\(\s*([\d_]+)"));
static INIT: LazyLock<Regex> = LazyLock::new(|| pattern(r"\.init\s*\(\s*([\d_]+)"));
static EC_SPEC: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"ECGenParameterSpec\s*\(\s*"([\w-]+)""#));
static GO_HASH: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\b((?:md5|sha1|sha256|sha512|sha3)\.New\w*)"));
static GO_CURVE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\belliptic\.(P\d+)"));
static NET_CURVE: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bNamedCurves\.(\w+)"));
/// A hash named as a member, or given by name to a setting that takes one.
static MEMBER_HASH: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\b(?:hashlib|hashes|HashAlgorithmName)\.(\w+)|\bdigestmod\s*=\s*(\w+)")
});
/// `hash: { name: "SHA-256" }`, the longer way the browser's calls take a hash.
static HASH_OBJECT: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"\bhash["']?\s*:\s*\{\s*name\s*:\s*["']([\w-]+)["']"#));
static LITERAL: LazyLock<Regex> = LazyLock::new(|| pattern(r#"["'`]([^"'`\n]{1,80})["'`]"#));
/// The value of a setting that names a token's algorithm or algorithms, in any of these languages.
static TOKEN_ALGORITHMS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"\balgorithms?["']?\s*(?:=>|[:=])\s*(\[[^\]]*\]|["'][^"']+["'])"#));

impl<'a> Call<'a> {
    /// What it was given in place `n`, counted from 0.
    fn argument(&self, n: usize) -> Option<&'a str> {
        arguments(self.given).get(n).copied()
    }

    /// The same, when it is one piece of text written there and nothing else.
    fn text(&self, n: usize) -> Option<&'a str> {
        let given = self.argument(n)?;
        let m = LITERAL.captures(given)?;
        (m.get(0)?.as_str() == given).then(|| m.get(1).map(|t| t.as_str()))?
    }

    /// The text given to a setting by its name: `name: 'AES-GCM'`, `curve="P-256"`.
    fn field(&self, name: &str) -> Option<&'a str> {
        field(self.given, name)
    }

    /// The whole number given to a setting by its name.
    fn number(&self, name: &str) -> Option<u32> {
        number(self.given, name)
    }

    fn first_number(&self, name: &str) -> Option<u32> {
        (self.number(name)).or_else(|| self.argument(0).and_then(whole_number))
    }

    fn found(&self, pattern: &Regex) -> Option<&'a str> {
        pattern.captures(self.given)?.get(1).map(|m| m.as_str())
    }

    fn found_after(&self, pattern: &Regex) -> Option<&'a str> {
        pattern.captures(self.after)?.get(1).map(|m| m.as_str())
    }

    /// A hash named anywhere in what it was given.
    fn any_hash(&self) -> Option<&'a str> {
        let member = MEMBER_HASH.captures_iter(self.given).find_map(|m| {
            m.get(1)
                .or(m.get(2))
                .map(|t| t.as_str())
                .filter(|t| names::hash_name(t).is_some())
        });
        // One imported by its own name: `hmac.new(key, text, sha256)`.
        let bare = || {
            let given = arguments(self.given);
            given.into_iter().find(|a| names::hash_name(a).is_some())
        };
        member.or_else(bare).or_else(|| {
            LITERAL
                .captures_iter(self.given)
                .filter_map(|m| m.get(1).map(|t| t.as_str()))
                .find(|t| names::hash_name(t).is_some())
        })
    }
}

fn field<'a>(given: &'a str, name: &str) -> Option<&'a str> {
    let at = Regex::new(&format!(
        r#"\b{name}["']?\s*[:=]\s*["'`]([^"'`\n]{{1,80}})["'`]"#
    ))
    .ok()?;
    at.captures(given)?.get(1).map(|m| m.as_str())
}

fn number(given: &str, name: &str) -> Option<u32> {
    let at = Regex::new(&format!(r"\b{name}\s*[:=]\s*([\d_]+)")).ok()?;
    whole_number(at.captures(given)?.get(1)?.as_str())
}

fn whole_number(text: &str) -> Option<u32> {
    text.trim().replace('_', "").parse().ok()
}

/// The size of the prime in one of Node's built-in groups (RFC 2409 and RFC 3526).
fn modp(group: &str) -> Option<u32> {
    Some(match group {
        "modp1" => 768,
        "modp2" => 1024,
        "modp5" => 1536,
        "modp14" => 2048,
        "modp15" => 3072,
        "modp16" => 4096,
        "modp17" => 6144,
        "modp18" => 8192,
        _ => return None,
    })
}

/// `sha512.Sum384` is SHA-384: the package, unless the function names a size of its own.
fn go_hash(call: &str) -> Option<String> {
    let (package, function) = call.split_once('.')?;
    // Not the SHA-3 or the SHAKE their sizes would name them as.
    if function.contains("Keccak") || function.contains("CShake") {
        return None;
    }
    let size: String = function
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .to_owned();
    Some(match (package, size.as_str()) {
        (_, "") => package.to_owned(),
        ("sha3", size) if function.contains("Shake") => format!("shake{size}"),
        ("sha3", size) => format!("sha3{size}"),
        (_, size) => format!("sha{size}"),
    })
}

/// What a call does, in words, for one whose algorithm is not named.
fn in_words(does: &str) -> &'static str {
    match does {
        "digest" => "hashing",
        "encrypt" => "encryption",
        "decrypt" => "decryption",
        "sign" => "signing",
        "verify" => "checking a signature",
        "tag" => "a keyed hash (HMAC)",
        "keygen" => "key generation",
        "keyderive" => "making a key or a hash from a password or another key",
        "cipher" => "encryption or decryption",
        "signature" => "signing, or checking a signature",
        "agreement" => "agreeing on a key",
        _ => "random bytes for a secret",
    }
}

fn one(call: &Call, algorithm: Option<Algorithm>) -> Vec<Said> {
    vec![algorithm.map_or_else(
        || Said::NotNamed(in_words(call.does).to_owned()),
        Said::Named,
    )]
}

/// HMAC is named by the call itself, whether or not its hash is.
fn keyed(call: &Call, hash: Option<&str>) -> Vec<Said> {
    one(call, Some(names::built_on("HMAC", "mac", hash)))
}

fn derived(call: &Call, name: &str, hash: Option<&str>) -> Vec<Said> {
    let outer = if name == "PBKDF2" && hash.and_then(names::hash_name).is_some() {
        "PBKDF2-HMAC"
    } else {
        name
    };
    one(call, Some(names::built_on(outer, "kdf", hash)))
}

fn random(_: &Call) -> Vec<Said> {
    vec![Said::SystemRandom]
}

/// Node's signing calls take the hash, and the key decides the rest, unless the name gives both (`RSA-SHA256`).
fn signed(call: &Call) -> Vec<Said> {
    let Some(text) = call.text(0) else {
        return one(call, None);
    };
    match (names::signature(text), names::hash(text)) {
        (Some(whole), _) => one(call, Some(whole)),
        // One use, not two: the hash is part of the signature, and does not sign by itself (backlog 1021).
        (None, Some(hash)) => vec![Said::NotNamed(format!(
            "{} with {}",
            in_words(call.does),
            hash.name
        ))],
        _ => one(call, None),
    }
}

/// The browser's calls take the algorithm as an object, or as its name alone.
fn web(call: &Call) -> Vec<Said> {
    let Some(asked) = call.argument(0) else {
        return one(call, None);
    };
    let Some(name) = field(asked, "name").or(call.text(0)) else {
        return one(call, None);
    };
    let hash = field(asked, "hash").or_else(|| Some(HASH_OBJECT.captures(asked)?.get(1)?.as_str()));
    let on = field(asked, "namedCurve").and_then(names::curve);
    let bits = number(asked, "modulusLength").or(number(asked, "length"));
    one(
        call,
        match name {
            "HMAC" => Some(names::built_on("HMAC", "mac", hash)),
            "PBKDF2" => return derived(call, "PBKDF2", hash),
            "HKDF" => return derived(call, "HKDF", hash),
            "RSA-OAEP" if call.does != "keygen" => names::cipher(name),
            "ECDSA" if hash.is_some() && on.is_none() => {
                names::signature(&format!("ecdsa{}", hash.unwrap_or_default()))
            }
            _ => match (name.strip_prefix("AES-"), bits) {
                (Some(mode), Some(bits)) => names::cipher(&format!("aes{bits}{mode}")),
                _ => names::key_kind(name, bits, on),
            },
        },
    )
}

/// The algorithms a token call names, each one it accepts. One it leaves to the library's default is not named.
fn tokens(call: &Call) -> Vec<Said> {
    let set = TOKEN_ALGORITHMS
        .captures(call.given)
        .and_then(|m| m.get(1))
        .map(|m| m.as_str())
        .or_else(|| call.argument(2));
    let named: Vec<Said> = set
        .into_iter()
        .flat_map(|set| LITERAL.captures_iter(set))
        .filter_map(|m| m.get(1).and_then(|t| names::token(t.as_str())))
        .map(Said::Named)
        .collect();
    if named.is_empty() {
        one(call, None)
    } else {
        named
    }
}

/// The text up to the parenthesis that closes the one just before `source`, or as much as is read of a longer call.
fn inside(source: &str) -> &str {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, c) in source.char_indices() {
        if at > LONGEST_CALL {
            return &source[..at];
        }
        match quote {
            Some(_) if escaped => escaped = false,
            Some(_) if c == '\\' => escaped = true,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                '"' | '\'' | '`' => quote = Some(c),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' if depth == 0 => return &source[..at],
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            },
        }
    }
    source
}

/// What a call was given, split at its own commas and not at those inside a list, an object, or text.
fn arguments(given: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, c) in given.char_indices() {
        match quote {
            Some(_) if escaped => escaped = false,
            Some(_) if c == '\\' => escaped = true,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                '"' | '\'' | '`' => quote = Some(c),
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    out.push(given[start..at].trim());
                    start = at + 1;
                }
                _ => {}
            },
        }
    }
    out.push(given[start..].trim());
    out
}

fn up_to(text: &str, most: usize) -> &str {
    text.char_indices()
        .nth(most)
        .map_or(text, |(at, _)| &text[..at])
}

/// Every use of cryptography in one file's `source`, in the order of its lines.
pub fn in_text(language: &str, source: &str) -> Vec<Use> {
    // Each with the bytes of its call, so one written inside another is not a second use.
    let mut found: Vec<(Range<usize>, Use)> = Vec::new();
    let imports = crate::crypto_inventory::import_lines(source);
    let origins = Origins::of(language, source);
    for row in ROWS.iter().filter(|r| r.languages.contains(&language)) {
        for m in row.pattern.captures_iter(source) {
            let whole = m.get(0).expect("a match has its whole");
            let line_start = source[..whole.start()].rfind('\n').map_or(0, |i| i + 1);
            if crate::cert_checks::commented(&source[line_start..]) {
                continue;
            }
            let rest = &source[whole.end()..];
            let given = match whole.as_str().chars().next_back() {
                Some('(') => inside(rest),
                // Ruby may leave the parentheses out: the rest of the line.
                Some(' ') => rest.lines().next().unwrap_or(""),
                _ => "",
            };
            let call = Call {
                word: word(&m),
                given,
                after: up_to(&rest[given.len()..], 400),
                does: row.does,
            };
            let line = line_of(source, whole.start());
            for said in (row.resolve)(&call) {
                // An import that names an algorithm says which one the file uses. Any other name brought in is not a use.
                let called = whole.as_str().ends_with('(');
                if imports.contains(&line) && !called && !matches!(said, Said::Named(_)) {
                    continue;
                }
                found.push((
                    whole.range(),
                    Use {
                        line,
                        said,
                        does: row.does,
                        call: whole.as_str().trim_end_matches('(').trim_end().to_owned(),
                        from: origins.at(&whole.range()),
                    },
                ));
            }
        }
    }
    found.extend(by_imported_name(language, source, &origins));
    let spans: Vec<Range<usize>> = found.iter().map(|(span, _)| span.clone()).collect();
    let mut out: Vec<Use> = (found.into_iter())
        .filter(|(span, _)| {
            !(spans.iter()).any(|s| s != span && s.start <= span.start && span.end <= s.end)
        })
        .map(|(_, one)| one)
        .collect();
    // What the draft beside the key questions takes as a use, and no call above read: listed, with its algorithm not named.
    let lines: Vec<&str> = source.lines().collect();
    for place in crate::crypto_inventory::in_text("", source).0 {
        let comment = (lines.get(place.line - 1)).is_some_and(|l| crate::cert_checks::commented(l));
        if !comment && !out.iter().any(|u| u.line == place.line) {
            let (kind, call) = place.what.split_once(", ").unwrap_or((&place.what, ""));
            let call = call.trim_matches('`').to_owned();
            // A hash handed on without being called, `{"MD5": hashlib.md5}`, is named all the same.
            let hash = call.rsplit(['.', ':']).next().and_then(names::hash);
            let line_start: usize = (source.split_inclusive('\n').take(place.line - 1))
                .map(str::len)
                .sum();
            let at = (source[line_start..].find(&call)).map(|i| line_start + i);
            out.push(Use {
                line: place.line,
                does: if hash.is_some() { "digest" } else { "unknown" },
                said: hash.map_or_else(|| Said::NotNamed(kind.to_owned()), Said::Named),
                from: at.map_or_else(Vec::new, |at| origins.at(&(at..at + call.len()))),
                call,
            });
        }
    }
    out.sort();
    out.dedup();
    out
}

fn line_of(source: &str, at: usize) -> usize {
    source[..at].matches('\n').count() + 1
}

/// `from hashlib import sha256`, and the names it brings in.
static HASHLIB_NAMES: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*from\s+(hashlib)\s+import\s+(\([^)]*\)|[^\n(]+)"));
/// `import { sign } from 'jsonwebtoken'` and `const { sign } = require('crypto')`: the package, and the names.
static NAMED_IMPORT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"\bimport\s*(?:\w+\s*,\s*)?\{([^}]*)\}\s*from\s*["'](?:node:)?(jsonwebtoken|crypto)["']"#,
    )
});
static NAMED_REQUIRE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r#"\{([^}]*)\}\s*=\s*require\(\s*["'](?:node:)?(jsonwebtoken|crypto)["']"#)
});
/// One name brought in, with the name the file gives it: `sign`, `sign as signToken`, `sign: signToken`.
static ONE_NAME: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(\w+)(?:\s+as\s+(\w+)|\s*:\s*(\w+))?"));

/// Calls by a short name the file imported, which no pattern above can tell from a function of the app's own: `sha256(x)`
/// after `from hashlib import sha256` (backlog 1021).
fn by_imported_name(language: &str, source: &str, origins: &Origins) -> Vec<(Range<usize>, Use)> {
    let mut brought: Vec<(&str, &str)> = Vec::new();
    if language == "python" {
        for m in HASHLIB_NAMES.captures_iter(source) {
            brought.push((text_of(m.get(1)), text_of(m.get(2))));
        }
    } else if JS.contains(&language) {
        for m in (NAMED_IMPORT.captures_iter(source)).chain(NAMED_REQUIRE.captures_iter(source)) {
            brought.push((text_of(m.get(2)), text_of(m.get(1))));
        }
    }
    let mut out = Vec::new();
    for (package, names_in) in brought {
        for one_name in ONE_NAME.captures_iter(names_in) {
            let real = text_of(one_name.get(1));
            let Some((does, resolve)) = by_name(package, real) else {
                continue;
            };
            let here = text_of(one_name.get(2).or(one_name.get(3)).or(one_name.get(1)));
            let Ok(calls) = Regex::new(&format!(r"(?:^|[^.\w$])({here})\s*\(")) else {
                continue;
            };
            for m in calls.captures_iter(source) {
                let (Some(whole), Some(name)) = (m.get(0), m.get(1)) else {
                    continue;
                };
                let line_start = source[..name.start()].rfind('\n').map_or(0, |i| i + 1);
                if crate::cert_checks::commented(&source[line_start..]) {
                    continue;
                }
                let rest = &source[whole.end()..];
                let call = Call {
                    word: real,
                    given: inside(rest),
                    after: "",
                    does,
                };
                out.extend(resolve(&call).into_iter().map(|said| {
                    (
                        name.start()..whole.end(),
                        Use {
                            line: line_of(source, name.start()),
                            said,
                            does,
                            call: format!("{real} from {package}"),
                            from: origins.at(&(name.start()..whole.end())),
                        },
                    )
                }));
            }
        }
    }
    out
}

/// What a name means when it was brought in from `package`. Node's other names have patterns of their own.
fn by_name(package: &str, name: &str) -> Option<(&'static str, Resolve)> {
    Some(match (package, name) {
        ("hashlib", "new") => ("digest", |c| one(c, c.text(0).and_then(names::hash))),
        ("hashlib", "pbkdf2_hmac") => ("keyderive", |c| derived(c, "PBKDF2", c.text(0))),
        ("hashlib", "scrypt") => ("keyderive", |c| one(c, Some(names::derivation("scrypt")))),
        ("hashlib", hash) if names::hash_name(hash).is_some() => {
            ("digest", |c| one(c, names::hash(c.word)))
        }
        ("jsonwebtoken", "sign") => ("sign", tokens),
        ("jsonwebtoken", "verify") => ("verify", tokens),
        ("crypto", "sign") => ("sign", signed),
        ("crypto", "verify") => ("verify", signed),
        _ => return None,
    })
}

fn text_of(m: Option<regex::Match<'_>>) -> &str {
    m.map_or("", |m| m.as_str())
}

fn word<'a>(m: &Captures<'a>) -> &'a str {
    m.get(1).map_or("", |w| w.as_str())
}

#[cfg(test)]
#[path = "reads_tests.rs"]
mod tests;
