//! Which library a call comes from, one whole file at a time.

use super::*;

/// Where the first `call` in `source` comes from, in short words. The setup is checked: the call has to be there.
fn from(language: &str, source: &str, call: &str) -> Vec<String> {
    let start = source.find(call).expect("the call is in the file");
    let origins = Origins::of(language, source);
    (origins.at(&(start..start + call.len())).iter())
        .map(|could_be| {
            let all: Vec<String> = (could_be.iter())
                .map(|o| match o {
                    Origin::BuiltIn(b) => b.id.to_owned(),
                    Origin::Package { names, .. } => names.join("/"),
                })
                .collect();
            all.join(" or ")
        })
        .collect()
}

#[test]
fn a_call_is_from_what_the_file_imports_its_name_from() {
    for (language, source, call, is) in [
        (
            "javascript",
            "import { createHash } from 'node:crypto';\ncreateHash('md5')",
            "createHash(",
            "node",
        ),
        (
            "javascript",
            "import * as c from 'crypto';\nc.createHash('md5')",
            "createHash(",
            "node",
        ),
        (
            "javascript",
            "const { createHash: h, createHmac } = require('crypto');\ncreateHmac('md5')",
            "createHmac('",
            "node",
        ),
        (
            "typescript",
            "import jwt, { type A } from 'jsonwebtoken';\njwt.sign(a)",
            "jwt.sign(",
            "jsonwebtoken",
        ),
        (
            "typescript",
            "import {\n  sha256,\n} from '@noble/hashes/sha256';\nsha256(a)",
            "sha256(",
            "@noble/hashes",
        ),
        (
            "javascript",
            "import { SignJWT } from 'jose';\nnew SignJWT(a).setProtectedHeader({})",
            "setProtectedHeader(",
            "jose",
        ),
        (
            "javascript",
            "const h = crypto.subtle.digest('SHA-256', a)",
            "subtle.digest(",
            "web-crypto",
        ),
        (
            "javascript",
            "import { webcrypto } from 'crypto';\nwebcrypto.subtle.digest(a)",
            "subtle.digest(",
            "node",
        ),
        (
            "python",
            "import hashlib\nhashlib.md5(a)",
            "hashlib.md5(",
            "python",
        ),
        (
            "python",
            "from Crypto.Cipher import AES\nAES.new(k)",
            "AES.new(",
            "pycryptodome/pycrypto",
        ),
        (
            "python",
            "from cryptography.hazmat.primitives.ciphers.aead import (\n    AESGCM,\n)\nx = AESGCM(k)",
            "AESGCM(k",
            "cryptography",
        ),
        (
            "python",
            "import os, sys\nos.urandom(8)",
            "os.urandom(",
            "python",
        ),
        (
            "go",
            "import (\n\t\"crypto/sha256\"\n\tb \"golang.org/x/crypto/bcrypt\"\n)\nfunc a() { sha256.New() }",
            "sha256.New(",
            "go",
        ),
        (
            "go",
            "import (\n\tbcrypt \"golang.org/x/crypto/bcrypt\"\n)\nfunc a() { bcrypt.GenerateFromPassword(p) }",
            "bcrypt.GenerateFromPassword(",
            "golang.org/x/crypto/bcrypt",
        ),
        (
            "java",
            "import java.security.MessageDigest;\nMessageDigest.getInstance(a)",
            "MessageDigest.getInstance(",
            "java",
        ),
        (
            "kotlin",
            "import javax.crypto.*\nval c = Cipher.getInstance(a)",
            "Cipher.getInstance(",
            "java",
        ),
        (
            "csharp",
            "using System.Security.Cryptography;\nSHA256.HashData(a)",
            "SHA256.HashData(",
            "dotnet",
        ),
        (
            "php",
            "<?php\nuse Firebase\\JWT\\JWT;\nJWT::encode($a)",
            "JWT::encode(",
            "firebase/php-jwt",
        ),
        ("php", "<?php hash('md5', $a)", "hash(", "php"),
        (
            "ruby",
            "OpenSSL::HMAC.digest(a)",
            "OpenSSL::HMAC.digest(",
            "ruby",
        ),
        (
            "ruby",
            "BCrypt::Password.create(a)",
            "BCrypt::Password.create(",
            "bcrypt",
        ),
        (
            "rust",
            "use sha2::{Digest, Sha256};\nfn a() { Sha256::digest(b); }",
            "Sha256::digest(",
            "sha2",
        ),
        (
            "rust",
            "fn a() { sha2::Sha256::digest(b); }",
            "Sha256::digest(",
            "sha2",
        ),
        (
            "rust",
            "use ring::{digest, hmac};\nfn a() { hmac::HMAC_SHA256; }",
            "hmac::HMAC_SHA256",
            "ring",
        ),
        (
            "rust",
            "fn a() { ed25519_dalek::SigningKey::x(); }",
            "ed25519_dalek::",
            "ed25519_dalek",
        ),
        (
            "rust",
            "use aes::{cipher::{KeyInit as K, self}, Aes256};\nfn a() { Aes256::new(b); }",
            "Aes256::new(",
            "aes",
        ),
        (
            "javascript",
            "const crypto = require('crypto');\nif (!crypto.verify('sha256', d, k, s)) no();",
            "crypto.verify(",
            "node",
        ),
        (
            "typescript",
            "import * as c from 'crypto';\nconst h = on ?c.createHash('md5') : 0;",
            "createHash(",
            "node",
        ),
        (
            "typescript",
            "import * as c from 'crypto';\nc!.createHash('md5');",
            "createHash(",
            "node",
        ),
    ] {
        assert_eq!(from(language, source, call), [is], "{language}: {source}");
    }
}

#[test]
fn a_rust_type_inside_another_is_from_two_crates() {
    let source = "use hmac::Hmac;\nuse sha2::Sha256;\ntype M = Hmac<Sha256>;";
    assert_eq!(from("rust", source, "Hmac<Sha256>"), ["hmac", "sha2"]);
    let source = "fn a() { ctr::Ctr128BE::<aes::Aes256>::new(k); }";
    assert_eq!(
        from("rust", source, "Ctr128BE::<aes::Aes256"),
        ["ctr", "aes"]
    );
}

/// The other half of the claim: each of these looks like a library's call, and the file does not say it is.
#[test]
fn a_call_the_file_does_not_place_is_not_tied_to_a_likely_library() {
    for (language, source, call) in [
        ("javascript", "createHash('md5')", "createHash("),
        (
            "javascript",
            "import { createHash } from './crypto';\ncreateHash('md5')",
            "createHash(",
        ),
        (
            "typescript",
            "import { createHash } from '@/lib/crypto';\ncreateHash('md5')",
            "createHash(",
        ),
        (
            "javascript",
            "// import { createHash } from 'crypto';\ncreateHash('md5')",
            "createHash(",
        ),
        (
            "javascript",
            "import crypto from 'crypto';\nthis.vault.createHash('md5')",
            "createHash(",
        ),
        ("javascript", "crypto.createHash('md5')", "createHash("),
        (
            "python",
            "from app.words import sha256\nsha256(a)",
            "sha256(",
        ),
        (
            "python",
            "from .hashlib import sha256\nsha256(a)",
            "sha256(",
        ),
        ("python", "AES.new(k)", "AES.new("),
        (
            "go",
            "func a() { bcrypt.GenerateFromPassword(p) }",
            "bcrypt.GenerateFromPassword(",
        ),
        ("java", "Cipher.getInstance(a)", "Cipher.getInstance("),
        (
            "java",
            "import javax.crypto.*;\nimport org.other.*;\nCipher.getInstance(a)",
            "Cipher.getInstance(",
        ),
        (
            "java",
            "import org.other.Cipher;\nCipher.getInstance(a)",
            "Cipher.getInstance(",
        ),
        (
            "csharp",
            "using System.Security.Cryptography;\nusing Org.BouncyCastle.Crypto;\nSHA256.Create(a)",
            "SHA256.Create(",
        ),
        (
            "php",
            "<?php\nuse App\\JWT;\nJWT::encode($a)",
            "JWT::encode(",
        ),
        (
            "rust",
            "use crate::words::Sha256;\nfn a() { Sha256::digest(b); }",
            "Sha256::digest(",
        ),
        ("rust", "fn a() { Sha256::digest(b); }", "Sha256::digest("),
        (
            "javascript",
            "import { createHash } from 'crypto';\nvault.createHash('md5')",
            "createHash(",
        ),
        (
            "javascript",
            "import { createHash } from 'crypto';\nvault().createHash('md5')",
            "createHash(",
        ),
        // Taken from a library, or from the app's own code when that is not there.
        (
            "python",
            "try:\n    from hashlib import sha256\nexcept ImportError:\n    from app.words import sha256\nsha256(a)",
            "sha256(a",
        ),
    ] {
        let said = from(language, source, call);
        // A bare Rust path is taken for a crate's name here, and is placed only when the app has such a crate.
        assert!(
            said.is_empty() || said == ["Sha256"],
            "{language}: {source}: {said:?}"
        );
    }
}

#[test]
fn a_name_brought_in_two_ways_is_either() {
    let source = "try:\n    from Cryptodome.Cipher import AES\nexcept ImportError:\n    from Crypto.Cipher import AES\nAES.new(k)";
    assert_eq!(
        from("python", source, "AES.new("),
        ["pycryptodome/pycrypto or pycryptodomex"]
    );
}
