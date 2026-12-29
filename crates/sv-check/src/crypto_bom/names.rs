//! An algorithm's name, from what code writes (ADR-183): `aes-256-gcm`, `AES/GCM/NoPadding`, and `AES_256_GCM` are one.
//!
//! A name not known is not guessed at: `named` gives nothing, and the list says the call's algorithm could not be named.
//! Only what the text says is kept, so `AES/CBC/PKCS5Padding` has no key size.

use regex::Regex;
use std::sync::LazyLock;

/// The document the marks below come from.
pub const NIST_IR_8547: &str = "NIST IR 8547, Transition to Post-Quantum Cryptography Standards (final, October 2026), \
     https://doi.org/10.6028/NIST.IR.8547";

/// What NIST IR 8547's tables say of an algorithm against a large quantum computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Quantum {
    /// In Table 2 or 4, by the name it has there: broken by one, deprecated after 2030, and disallowed after 2035.
    Broken(&'static str),
    /// In Table 3, 5, or 6: its security category, 1 to 5.
    Category(u8),
    /// The tables do not settle it, which does not say it is safe.
    NotSettled,
}

/// One algorithm, as far as the code says which.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Algorithm {
    pub name: String,
    /// What kind it is, one of CycloneDX's `primitive` words.
    pub primitive: &'static str,
    /// A key or digest size, or a parameter set.
    pub parameter: Option<String>,
    pub mode: Option<&'static str>,
    pub padding: Option<&'static str>,
    pub curve: Option<&'static str>,
    pub quantum: Quantum,
}

impl Algorithm {
    fn new(name: impl Into<String>, primitive: &'static str) -> Algorithm {
        Algorithm {
            name: name.into(),
            primitive,
            parameter: None,
            mode: None,
            padding: None,
            curve: None,
            quantum: Quantum::NotSettled,
        }
    }

    fn broken(mut self, by_name: &'static str) -> Algorithm {
        self.quantum = Quantum::Broken(by_name);
        self
    }

    fn sized(mut self, size: impl Into<String>) -> Algorithm {
        self.parameter = Some(size.into());
        self
    }

    /// What tells it from every other in one list: its name, and the padding, which the name leaves out.
    pub fn key(&self) -> String {
        match self.padding {
            Some(padding) => format!("{}:{padding}", self.name),
            None => self.name.clone(),
        }
    }
}

/// `text` in small letters with nothing but letters and digits.
fn plain(text: &str) -> String {
    (text.chars())
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// A hash by any of its written names: its standard name.
pub fn hash_name(text: &str) -> Option<&'static str> {
    let key = plain(text);
    Some(match key.strip_prefix("hash").unwrap_or(&key) {
        "md5" => "MD5",
        "md4" => "MD4",
        "sha" | "sha1" => "SHA-1",
        "sha224" => "SHA-224",
        "sha256" => "SHA-256",
        "sha384" => "SHA-384",
        "sha512" => "SHA-512",
        "sha512224" => "SHA-512/224",
        "sha512256" => "SHA-512/256",
        "sha3224" => "SHA3-224",
        "sha3256" => "SHA3-256",
        "sha3384" => "SHA3-384",
        "sha3512" => "SHA3-512",
        "shake128" => "SHAKE128",
        "shake256" => "SHAKE256",
        "blake2b" | "blake2b512" => "BLAKE2b",
        "blake2s" | "blake2s256" => "BLAKE2s",
        "blake3" => "BLAKE3",
        "ripemd160" | "rmd160" => "RIPEMD-160",
        _ => return None,
    })
}

pub fn hash(text: &str) -> Option<Algorithm> {
    let name = hash_name(text)?;
    let primitive = if name.starts_with("SHAKE") {
        "xof"
    } else {
        "hash"
    };
    Some(Algorithm::new(name, primitive))
}

/// A hash used to build something else: `HMAC-SHA-256`, `PBKDF2-HMAC-SHA-256`. Without the hash, the outer name alone.
pub fn built_on(outer: &str, primitive: &'static str, inner: Option<&str>) -> Algorithm {
    match inner.and_then(hash_name) {
        Some(hash) => Algorithm::new(format!("{outer}-{hash}"), primitive),
        None => Algorithm::new(outer, primitive),
    }
}

/// A named curve: its standard name.
pub fn curve(text: &str) -> Option<&'static str> {
    Some(match plain(text).as_str() {
        "p256" | "secp256r1" | "prime256v1" | "nistp256" => "P-256",
        "p384" | "secp384r1" | "nistp384" => "P-384",
        "p521" | "secp521r1" | "nistp521" => "P-521",
        "p224" | "secp224r1" | "nistp224" => "P-224",
        "p192" | "secp192r1" | "prime192v1" | "nistp192" => "P-192",
        "secp256k1" | "p256k" | "p256k1" => "secp256k1",
        "ed25519" | "curveed25519" => "Ed25519",
        "ed448" => "Ed448",
        "x25519" | "curve25519" => "X25519",
        "x448" => "X448",
        _ => return None,
    })
}

/// An elliptic-curve key or exchange. `exchange` when the call says it is for agreeing on a key, and `signs` when it says
/// it is for signatures; a key made on a curve can be for either, and is named by its curve alone.
pub fn elliptic(on: Option<&'static str>, exchange: bool, signs: bool) -> Algorithm {
    if let Some(on @ ("Ed25519" | "Ed448")) = on {
        let mut a = Algorithm::new(on, "signature").broken("EdDSA");
        a.curve = Some(on);
        return a;
    }
    let exchange = exchange || matches!(on, Some("X25519" | "X448"));
    let (word, primitive, family) = match (exchange, signs) {
        (true, _) => ("ECDH", "key-agree", "Elliptic Curve DH and MQV"),
        (_, true) => ("ECDSA", "signature", "ECDSA"),
        _ => ("EC", "unknown", "ECDSA, or Elliptic Curve DH and MQV"),
    };
    let mut a = Algorithm::new(
        on.map_or(word.to_owned(), |on| format!("{word} {on}")),
        primitive,
    )
    .broken(family);
    a.curve = on;
    a
}

/// An RSA key, of `bits` when the code says.
pub fn rsa(bits: Option<u32>) -> Algorithm {
    match bits {
        Some(bits) => Algorithm::new(format!("RSA-{bits}"), "unknown")
            .sized(bits.to_string())
            .broken("RSA"),
        None => Algorithm::new("RSA", "unknown").broken("RSA"),
    }
}

/// Diffie-Hellman over a finite field, with a prime of `bits` when the code says.
pub fn diffie_hellman(bits: Option<u32>) -> Algorithm {
    let a = Algorithm::new(
        bits.map_or("DH".to_owned(), |bits| format!("DH-{bits}")),
        "key-agree",
    )
    .broken("Finite Field DH and MQV");
    match bits {
        Some(bits) => a.sized(bits.to_string()),
        None => a,
    }
}

pub fn dsa(bits: Option<u32>) -> Algorithm {
    match bits {
        Some(bits) => Algorithm::new(format!("DSA-{bits}"), "signature").sized(bits.to_string()),
        None => Algorithm::new("DSA", "signature"),
    }
}

/// A key derivation or password hash named by itself.
pub fn derivation(name: &str) -> Algorithm {
    Algorithm::new(name, "kdf")
}

/// One of a library's whole constructions, whose own specification fixes its parts.
pub fn sealed_box(name: &str) -> Algorithm {
    Algorithm::new(name, "ae")
}

static CIPHER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:id)?(aes|aria|camellia|des3|desede3|desede|tripledes|3des|des|blowfish|bf|cast5|rc4|arc4|arcfour|rc2|arc2|xchacha20poly1305|chacha20poly1305|chachapoly|chacha20|chacha|xsalsa20poly1305|salsa20)(128|192|256)?(gcm|cbc|ctr|ccm|ecb|cfb|ofb)?(?:8|128)?(nopadding|pkcs5padding|pkcs7padding)?$",
    )
    .expect("the cipher pattern compiles")
});

/// A cipher by its written name.
pub fn cipher(text: &str) -> Option<Algorithm> {
    let key = plain(text);
    if let Some(rest) = key.strip_prefix("rsa") {
        return rsa_encryption(rest);
    }
    let m = CIPHER.captures(&key)?;
    let (name, stream) = match &m[1] {
        "aes" => ("AES", false),
        "aria" => ("ARIA", false),
        "camellia" => ("Camellia", false),
        "des" => ("DES", false),
        "des3" | "desede3" | "desede" | "tripledes" | "3des" => ("3DES", false),
        "blowfish" | "bf" => ("Blowfish", false),
        "cast5" => ("CAST5", false),
        "rc2" | "arc2" => ("RC2", false),
        "rc4" | "arc4" | "arcfour" => ("RC4", true),
        "chacha20" | "chacha" => ("ChaCha20", true),
        "salsa20" => ("Salsa20", true),
        "chacha20poly1305" | "chachapoly" => return Some(sealed_box("ChaCha20-Poly1305")),
        "xchacha20poly1305" => return Some(sealed_box("XChaCha20-Poly1305")),
        _ => return Some(sealed_box("XSalsa20-Poly1305")),
    };
    let size = m.get(2).map(|s| s.as_str());
    let mode = m.get(3).map(|s| match s.as_str() {
        "gcm" => "gcm",
        "cbc" => "cbc",
        "ctr" => "ctr",
        "ccm" => "ccm",
        "ecb" => "ecb",
        "cfb" => "cfb",
        _ => "ofb",
    });
    let mut whole = name.to_owned();
    for part in [size.map(str::to_owned), mode.map(str::to_uppercase)]
        .into_iter()
        .flatten()
    {
        whole = format!("{whole}-{part}");
    }
    let mut a = Algorithm::new(
        whole,
        match mode {
            Some("gcm" | "ccm") => "ae",
            _ if stream => "stream-cipher",
            _ => "block-cipher",
        },
    );
    a.parameter = size.map(str::to_owned);
    a.mode = mode;
    a.padding = match m.get(4).map(|s| s.as_str()) {
        Some("pkcs5padding") => Some("pkcs5"),
        Some("pkcs7padding") => Some("pkcs7"),
        _ => None,
    };
    // Table 6 names AES by its key size, and no other block cipher.
    a.quantum = match (name, size) {
        ("AES", Some("128")) => Quantum::Category(1),
        ("AES", Some("192")) => Quantum::Category(3),
        ("AES", Some("256")) => Quantum::Category(5),
        _ => Quantum::NotSettled,
    };
    Some(a)
}

/// RSA used to encrypt, by what follows its name: Java's `RSA/ECB/OAEPWithSHA-256AndMGF1Padding`.
fn rsa_encryption(rest: &str) -> Option<Algorithm> {
    let padding = match rest
        .strip_prefix("ecb")
        .or(rest.strip_prefix("none"))
        .unwrap_or(rest)
    {
        "" => None,
        "pkcs1padding" | "pkcs1v15" => Some("pkcs1v15"),
        "nopadding" => Some("raw"),
        p if p.starts_with("oaep") => Some("oaep"),
        _ => return None,
    };
    let mut a = Algorithm::new("RSA encryption", "pke").broken("RSA");
    a.padding = padding;
    Some(a)
}

/// A signature that names its hash: `SHA256withRSA`, `RSA-SHA256`, `SHA256withECDSA`.
pub fn signature(text: &str) -> Option<Algorithm> {
    let key = plain(text);
    if let Some(c @ ("Ed25519" | "Ed448")) = curve(&key) {
        return Some(elliptic(Some(c), false, true));
    }
    if key == "eddsa" {
        return Some(Algorithm::new("EdDSA", "signature").broken("EdDSA"));
    }
    let (hash, with) = match key.split_once("with") {
        Some(halves) => halves,
        None => match (key.strip_prefix("rsa"), key.strip_prefix("ecdsa")) {
            (Some(hash), _) => (hash, "rsa"),
            (_, Some(hash)) => (hash, "ecdsa"),
            _ => return None,
        },
    };
    let hash = hash_name(hash)?;
    Some(match with {
        "rsa" | "rsaencryption" => {
            let mut a = Algorithm::new(format!("RSA with {hash}"), "signature").broken("RSA");
            a.padding = Some("pkcs1v15");
            a
        }
        "rsapss" | "rsaandmgf1" => {
            Algorithm::new(format!("RSA-PSS with {hash}"), "signature").broken("RSA")
        }
        "ecdsa" => Algorithm::new(format!("ECDSA with {hash}"), "signature").broken("ECDSA"),
        "dsa" => Algorithm::new(format!("DSA with {hash}"), "signature"),
        _ => return None,
    })
}

/// A token's algorithm, by the names RFC 7518 and RFC 8037 give them. `none` is not an algorithm.
pub fn token(text: &str) -> Option<Algorithm> {
    let size = |n: &str| match n {
        "256" => Some("SHA-256"),
        "384" => Some("SHA-384"),
        "512" => Some("SHA-512"),
        _ => None,
    };
    if text == "EdDSA" {
        return signature("eddsa");
    }
    let (word, bits) = text.split_at_checked(2)?;
    let hash = size(bits)?;
    Some(match word {
        "HS" => Algorithm::new(format!("HMAC-{hash}"), "mac"),
        "RS" => signature(&format!("rsa{hash}"))?,
        "PS" => signature(&format!("{hash}withrsapss"))?,
        "ES" => {
            // Each of the three has its curve fixed by RFC 7518, ES512's being P-521.
            let mut a = signature(&format!("ecdsa{hash}"))?;
            let on = curve(if bits == "512" {
                "p521"
            } else {
                bits_curve(bits)
            })?;
            a.name = format!("ECDSA {on} with {hash}");
            a.curve = Some(on);
            a
        }
        _ => return None,
    })
}

fn bits_curve(bits: &str) -> &'static str {
    if bits == "256" { "p256" } else { "p384" }
}

/// One of NIST's post-quantum algorithms, by its parameter set.
pub fn post_quantum(text: &str) -> Option<Algorithm> {
    let (name, primitive, set, category) = match plain(text).as_str() {
        "mlkem512" => ("ML-KEM-512", "kem", "512", 1),
        "mlkem768" => ("ML-KEM-768", "kem", "768", 3),
        "mlkem1024" => ("ML-KEM-1024", "kem", "1024", 5),
        "mldsa44" => ("ML-DSA-44", "signature", "44", 2),
        "mldsa65" => ("ML-DSA-65", "signature", "65", 3),
        "mldsa87" => ("ML-DSA-87", "signature", "87", 5),
        _ => return None,
    };
    let mut a = Algorithm::new(name, primitive).sized(set);
    a.quantum = Quantum::Category(category);
    Some(a)
}

/// A kind of key, by the name a key generator is asked for it: `rsa`, `EC`, `ed25519`, `x25519`, `ML-KEM-768`.
pub fn key_kind(text: &str, bits: Option<u32>, on: Option<&'static str>) -> Option<Algorithm> {
    match plain(text).as_str() {
        "rsa" | "rsapss" | "rsaoaep" | "rsassapkcs1v15" => Some(rsa(bits)),
        "ec" => Some(elliptic(on, false, false)),
        "ecdsa" => Some(elliptic(on, false, true)),
        "ecdh" | "ecdhp256" | "ecdhp384" | "ecdhp521" => Some(elliptic(on, true, false)),
        "dh" | "diffiehellman" => Some(diffie_hellman(bits)),
        "dsa" => Some(dsa(bits)),
        "hmac" => Some(built_on("HMAC", "mac", None)),
        _ => match curve(text) {
            Some(on @ ("Ed25519" | "Ed448" | "X25519" | "X448")) => {
                Some(elliptic(Some(on), false, false))
            }
            _ => post_quantum(text).or_else(|| {
                let sized = bits.map(|b| cipher(&format!("{text}{b}")));
                sized.flatten().or_else(|| cipher(text))
            }),
        },
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
