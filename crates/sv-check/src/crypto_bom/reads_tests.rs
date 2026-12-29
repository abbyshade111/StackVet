//! What each language's calls are read as (ADR-183). Each line is `the call`, a tab, and what it is read as.

use super::*;

/// `name@line`, with `?kind@line` for a use not named and `random@line` for the system's random bytes.
fn read(language: &str, source: &str) -> Vec<String> {
    in_text(language, source)
        .into_iter()
        .map(|u| match u.said {
            Said::Named(a) => format!("{}@{}", a.key(), u.line),
            Said::SystemRandom => format!("random@{}", u.line),
            Said::NotNamed(kind) => format!("?{kind}@{}", u.line),
        })
        .collect()
}

/// Each call alone in a file reads as what is beside it.
fn each(language: &str, calls: &[(&str, &str)]) {
    for (call, is) in calls {
        let found: Vec<String> = read(language, call)
            .into_iter()
            .map(|f| f.rsplit_once('@').unwrap().0.to_owned())
            .collect();
        assert_eq!(found.join(" + "), *is, "{language}: {call}");
    }
}

#[test]
fn javascript() {
    each(
        "javascript",
        &[
            ("crypto.createHash('sha256').update(x)", "SHA-256"),
            ("createHmac(\"sha512\", key)", "HMAC-SHA-512"),
            (
                "crypto.createCipheriv('aes-256-gcm', key, iv)",
                "AES-256-GCM",
            ),
            ("crypto.createDecipheriv(ALGORITHM, key, iv)", "?decryption"),
            (
                "crypto.generateKeyPairSync('rsa', {\n  modulusLength: 3072,\n})",
                "RSA-3072",
            ),
            (
                "generateKeyPair('ec', { namedCurve: 'prime256v1' }, cb)",
                "EC P-256",
            ),
            ("generateKeyPairSync('ed25519')", "Ed25519"),
            ("crypto.createECDH('secp384r1')", "ECDH P-384"),
            ("crypto.getDiffieHellman('modp14')", "DH-2048"),
            (
                "crypto.pbkdf2Sync(pw, salt, 600000, 32, 'sha256')",
                "PBKDF2-HMAC-SHA-256",
            ),
            (
                "crypto.createSign('RSA-SHA256')",
                "RSA with SHA-256:pkcs1v15",
            ),
            ("crypto.createSign('SHA256')", "?signing with SHA-256"),
            ("await crypto.subtle.digest('SHA-384', data)", "SHA-384"),
            (
                "crypto.subtle.encrypt({ name: 'AES-GCM', iv }, key, data)",
                "AES-GCM",
            ),
            (
                "crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, true, u)",
                "AES-256-GCM",
            ),
            (
                "crypto.subtle.sign({ name: 'ECDSA', hash: { name: 'SHA-256' } }, k, d)",
                "ECDSA with SHA-256",
            ),
            ("crypto.subtle.encrypt(options, key, data)", "?encryption"),
            (
                "jwt.sign(claims, key, { algorithm: 'RS256' })",
                "RSA with SHA-256:pkcs1v15",
            ),
            (
                "jwt.verify(t, key, { algorithms: ['HS256', 'ES256'] })",
                "ECDSA P-256 with SHA-256 + HMAC-SHA-256",
            ),
            ("jwt.sign(claims, key)", "?signing"),
            ("CryptoJS.AES.encrypt(text, pass)", "AES"),
            ("bcrypt.hash(password, 12)", "bcrypt"),
            ("randomBytes(32)", "random"),
            ("const hash = render('sha256')", ""),
        ],
    );
}

#[test]
fn python() {
    each(
        "python",
        &[
            ("hashlib.sha256(data).hexdigest()", "SHA-256"),
            ("hashlib.new('md5')", "MD5"),
            ("hashlib.new(name)", "?hashing"),
            (
                "hashlib.pbkdf2_hmac('sha256', pw, salt, 600_000)",
                "PBKDF2-HMAC-SHA-256",
            ),
            ("hmac.new(key, msg, hashlib.sha512)", "HMAC-SHA-512"),
            ("hmac.new(key, msg, digestmod='sha256')", "HMAC-SHA-256"),
            (
                "hmac.new(key, text.encode('utf-8'), sha256)",
                "HMAC-SHA-256",
            ),
            ("KINDS = {\"MD5\": hashlib.md5}", "MD5"),
            ("Cipher(algorithms.AES(key), modes.GCM(iv))", "AES-GCM"),
            (
                "Cipher(algorithms.AES256(key), modes.CBC(iv))",
                "AES-256-CBC",
            ),
            ("AESGCM.generate_key(bit_length=256)", "AES-256-GCM"),
            ("Fernet(key)", "Fernet (AES-128-CBC with HMAC-SHA-256)"),
            (
                "rsa.generate_private_key(public_exponent=65537, key_size=2048)",
                "RSA-2048",
            ),
            ("ec.generate_private_key(ec.SECP256R1())", "EC P-256"),
            ("Ed25519PrivateKey.generate()", "Ed25519"),
            (
                "HKDF(algorithm=hashes.SHA256(), length=32, salt=None, info=b'')",
                "HKDF-SHA-256",
            ),
            ("AES.new(key, AES.MODE_CBC, iv)", "AES-CBC"),
            ("RSA.generate(4096)", "RSA-4096"),
            (
                "jwt.encode(claims, key, algorithm=\"HS256\")",
                "HMAC-SHA-256",
            ),
            (
                "jwt.decode(t, key, algorithms=[ALG])",
                "?checking a signature",
            ),
            ("bcrypt.hashpw(pw, salt)", "bcrypt"),
            ("secrets.token_urlsafe(32)", "random"),
            ("PasswordHasher()", "?password hashing"),
        ],
    );
}

#[test]
fn java_and_kotlin() {
    let calls = [
        ("MessageDigest.getInstance(\"SHA-1\")", "SHA-1"),
        ("Cipher.getInstance(\"AES/GCM/NoPadding\")", "AES-GCM"),
        (
            "Cipher.getInstance(\"AES/CBC/PKCS5Padding\")",
            "AES-CBC:pkcs5",
        ),
        (
            "Cipher.getInstance(TRANSFORMATION)",
            "?encryption or decryption",
        ),
        ("Mac.getInstance(\"HmacSHA256\")", "HMAC-SHA-256"),
        (
            "Signature.getInstance(\"SHA256withRSA\")",
            "RSA with SHA-256:pkcs1v15",
        ),
        (
            "KeyPairGenerator g = KeyPairGenerator.getInstance(\"RSA\");\ng.initialize(2048);",
            "RSA-2048",
        ),
        (
            "SecretKeyFactory.getInstance(\"PBKDF2WithHmacSHA512\")",
            "PBKDF2-HMAC-SHA-512",
        ),
        ("KeyAgreement.getInstance(\"X25519\")", "ECDH X25519"),
        ("new SecureRandom()", "random"),
    ];
    each("java", &calls);
    each("kotlin", &calls);
}

#[test]
fn go() {
    each(
        "go",
        &[
            ("sha256.Sum256(data)", "SHA-256"),
            ("sha512.New384()", "SHA-384"),
            ("md5.New()", "MD5"),
            ("sha3.New256()", "SHA3-256"),
            ("sha3.NewLegacyKeccak256()", "?hashing"),
            ("hmac.New(sha256.New, key)", "HMAC-SHA-256"),
            ("aes.NewCipher(key)", "AES"),
            ("rsa.GenerateKey(rand.Reader, 2048)", "RSA-2048"),
            (
                "ecdsa.GenerateKey(elliptic.P384(), rand.Reader)",
                "ECDSA P-384",
            ),
            ("ecdh.X25519()", "ECDH X25519"),
            ("mlkem.GenerateKey768()", "ML-KEM-768"),
            ("argon2.IDKey(pw, salt, 1, 65536, 4, 32)", "Argon2id"),
        ],
    );
}

#[test]
fn ruby_with_and_without_parentheses() {
    each(
        "ruby",
        &[
            ("Digest::SHA256.hexdigest(x)", "SHA-256"),
            ("OpenSSL::Digest.new('SHA512')", "SHA-512"),
            (
                "OpenSSL::HMAC.hexdigest('SHA256', key, data)",
                "HMAC-SHA-256",
            ),
            ("OpenSSL::Cipher.new('aes-256-gcm')", "AES-256-GCM"),
            ("OpenSSL::Cipher.new 'aes-256-gcm'", "AES-256-GCM"),
            ("OpenSSL::Cipher::AES.new(128, :CBC)", "AES-128-CBC"),
            ("OpenSSL::PKey::RSA.generate(2048)", "RSA-2048"),
            (
                "JWT.encode payload, key, 'RS256'",
                "RSA with SHA-256:pkcs1v15",
            ),
            ("BCrypt::Password.create(pw)", "bcrypt"),
            ("SecureRandom.hex(32)", "random"),
        ],
    );
}

#[test]
fn php_csharp_and_rust() {
    each(
        "php",
        &[
            ("md5($x)", "MD5"),
            ("hash('sha256', $x)", "SHA-256"),
            ("$hasher->hash($password)", ""),
            ("hash_hmac('sha256', $x, $key)", "HMAC-SHA-256"),
            (
                "openssl_encrypt($x, 'aes-256-cbc', $key, 0, $iv)",
                "AES-256-CBC",
            ),
            ("password_hash($pw, PASSWORD_ARGON2ID)", "Argon2id"),
            (
                "password_hash($pw, PASSWORD_DEFAULT)",
                "?making a key or a hash from a password or another key",
            ),
        ],
    );
    each(
        "csharp",
        &[
            ("SHA256.HashData(x)", "SHA-256"),
            ("new HMACSHA256(key)", "HMAC-SHA-256"),
            ("new AesGcm(key)", "AES-GCM"),
            ("RSA.Create(2048)", "RSA-2048"),
            ("ECDsa.Create(ECCurve.NamedCurves.nistP256)", "ECDSA P-256"),
            (
                "new Rfc2898DeriveBytes(pw, salt, 600000, HashAlgorithmName.SHA256)",
                "PBKDF2-HMAC-SHA-256",
            ),
        ],
    );
    each(
        "rust",
        &[
            ("Sha256::digest(x)", "SHA-256"),
            ("type H = Hmac<Sha256>;", "HMAC-SHA-256"),
            ("Aes256Gcm::new(&key)", "AES-256-GCM"),
            ("RsaPrivateKey::new(&mut rng, 2048)", "RSA-2048"),
            ("use ed25519_dalek::{Signature, VerifyingKey};", "Ed25519"),
            ("use p256::ecdsa::SigningKey;", "EC P-256"),
            ("type C = ctr::Ctr128BE<aes::Aes256>;", "AES-256-CTR"),
            (
                "let mut c = ctr::Ctr128BE::<Aes128>::new(&k, &n);",
                "AES-128-CTR",
            ),
            ("let c = aes::Aes256::new(&k);", "AES-256"),
            (
                "bcrypt_pbkdf::bcrypt_pbkdf(pass, salt, rounds, &mut out)",
                "bcrypt-pbkdf",
            ),
            (
                "pbkdf2::pbkdf2_hmac::<Sha256>(pw, salt, n, &mut k);",
                "PBKDF2-HMAC-SHA-256",
            ),
            (
                "pbkdf2::pbkdf2::<Hmac<Sha1>>(pw, salt, n, &mut k);",
                "PBKDF2-HMAC-SHA-1",
            ),
            (
                "LessSafeKey::new(UnboundKey::new(&aead::AES_256_GCM, k))",
                "AES-256-GCM",
            ),
            ("getrandom::fill(&mut bytes)", "random"),
        ],
    );
}

#[test]
fn a_comment_is_not_a_use_and_lines_are_counted_from_one() {
    let source = "# hashlib.md5(x)\n\nh = hashlib.sha256(x)\nh = hashlib.sha256(y)\n";
    assert_eq!(read("python", source), ["SHA-256@3", "SHA-256@4"]);
    assert!(read("java", " * Cipher.getInstance(\"DES\")\n").is_empty());
}

#[test]
fn a_language_not_read_still_has_its_uses_listed_without_a_name() {
    assert!(!LANGUAGES.contains(&"swift"));
    assert_eq!(read("swift", "x = createHash(\"sha256\")"), ["?hashing@1"]);
}

#[test]
fn a_call_left_open_does_not_take_in_the_rest_of_the_file() {
    let open = format!(
        "jwt.sign(claims, key,\n{}\n{{ algorithm: 'RS256' }}",
        "x, ".repeat(600)
    );
    assert_eq!(read("javascript", &open), ["?signing@1"]);
    // The setup: the same call, short enough, is read to its end.
    assert_eq!(
        read(
            "javascript",
            "jwt.sign(claims, key,\nx, { algorithm: 'RS256' }"
        ),
        ["RSA with SHA-256:pkcs1v15@1"]
    );
}

#[test]
fn an_algorithm_named_in_another_call_is_not_taken_for_this_one_s() {
    // The key call's own words end at its parenthesis; the next line's size belongs to something else.
    let source = "k = rsa.generate_private_key(65537, bits)\nother(key_size=1024)\n";
    assert_eq!(read("python", source), ["RSA@1"]);
    let two = "crypto.createCipheriv(alg, k, iv);\ncrypto.createHash('sha256');\n";
    assert_eq!(read("javascript", two), ["?encryption@1", "SHA-256@2"]);
}

#[test]
fn nothing_a_call_was_given_is_kept() {
    let key = ["correct", "horse", "battery"].join("-");
    let source = format!(
        "createHmac('sha256', '{key}')\njwt.sign(claims, '{key}', {{ algorithm: '{key}' }})\ncreateHash('{key}')\n"
    );
    let found = in_text("javascript", &source);
    assert_eq!(found.len(), 3, "the setup: all three are read: {found:?}");
    assert!(!format!("{found:?}").contains(&key), "{found:?}");
}

// Backlog 1021: whole files, imports and all. Every test above gives one call at a time, which hid what follows.

#[test]
fn a_whole_javascript_file_lists_its_calls_and_not_its_imports() {
    let source = "\
import {
  createHash,
  createCipheriv,
} from 'node:crypto';
import jwt, { sign as signToken, verify } from 'jsonwebtoken';
const { createHmac, sign } = require('crypto');
const h = createHash('sha256').update(x).digest('hex');
const t = signToken(claims, key, { algorithm: 'RS256' });
const c = createCipheriv(name, k, iv);
const m = createHmac('sha256', k);
const s = sign('sha256', data, key);
const same = jwt.signature === other.signature;
app.verify(t);
if (verify(t, key, { algorithms: ['ES256'] })) go();
";
    assert_eq!(
        read("javascript", source),
        [
            "SHA-256@7",
            "RSA with SHA-256:pkcs1v15@8",
            "?encryption@9",
            "HMAC-SHA-256@10",
            "?signing with SHA-256@11",
            "ECDSA P-256 with SHA-256@14",
        ]
    );
}

#[test]
fn a_whole_python_file_reads_the_names_it_imported() {
    let source = "\
from hashlib import (
    sha256,
    md5 as quick,
    pbkdf2_hmac,
)
from secrets import token_hex
from app.words import sha512
a = sha256(b'x').hexdigest()
b = quick(b'x')
c = pbkdf2_hmac('sha512', pw, salt, 600000)
d = other.sha256(b'x')
# sha256(b'x') in a comment
";
    assert_eq!(
        read("python", source),
        ["SHA-256@8", "MD5@9", "PBKDF2-HMAC-SHA-512@10"]
    );
    // The setup's other half: with no import, a function of the app's own named `sha256` is not hashlib's.
    assert!(read("python", "a = sha256(b'x')\n").is_empty());
}

#[test]
fn a_whole_java_go_and_rust_file() {
    let java = "import java.security.SecureRandom;\nimport javax.crypto.Cipher;\nclass A {\n  \
                SecureRandom r = new SecureRandom();\n}\n";
    assert_eq!(read("java", java), ["random@4"]);
    let go = "import (\n\t\"crypto/rand\"\n\t\"crypto/sha256\"\n)\nfunc a() { sha256.Sum256(x) }\n";
    assert_eq!(read("go", go), ["SHA-256@5"]);
    // In Rust the import can be the only place that names the algorithm, so it is kept.
    let rust = "use ed25519_dalek::{\n    Signature, VerifyingKey,\n};\nuse rand::rngs::OsRng;\n\
                fn a() { VerifyingKey::from_bytes(k); }\n";
    assert_eq!(read("rust", rust), ["Ed25519@1"]);
}

#[test]
fn an_import_does_not_hide_a_call_beside_it_or_after_it() {
    for (source, is) in [
        (
            "import x from 'x'; const h = createHash(which);\n",
            "?hashing@1",
        ),
        (
            "import x from 'x';\nconst h = createHash(which);\n",
            "?hashing@2",
        ),
        // Not an import: braces that hold code.
        (
            "const { a } = f(() => {\n  createHash(which);\n});\n",
            "?hashing@2",
        ),
        (
            "const options = {\n  hash: createHash(which),\n};\n",
            "?hashing@2",
        ),
        // An import left open does not take in the file.
        (
            "import {\n  a,\nconst h = createHash(which);\n",
            "?hashing@3",
        ),
        ("const handler = createHash;\n", "?hashing@1"),
        // The same two, handed on and not called: a call is read even on an import's line, so only these show the limits.
        (
            "import {\n  a,\nconst handler = createHash;\n",
            "?hashing@3",
        ),
        (
            "const {\n  make = createHash,\n} = options;\n",
            "?hashing@2",
        ),
    ] {
        assert_eq!(read("javascript", source), [is], "{source}");
    }
}
