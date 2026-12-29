//! One algorithm however it is written, and nothing for a name not known (ADR-183).

use super::*;

fn name(a: Option<Algorithm>) -> String {
    a.map_or("(not named)".to_owned(), |a| a.name)
}

#[test]
fn one_cipher_written_many_ways_is_one_name() {
    for written in [
        "aes-256-gcm",
        "AES_256_GCM",
        "AES256GCM",
        "Aes256Gcm",
        "id-aes256-GCM",
    ] {
        assert_eq!(name(cipher(written)), "AES-256-GCM", "{written}");
    }
    for (written, is) in [
        ("AES", "AES"),
        ("AES/GCM/NoPadding", "AES-GCM"),
        ("AES/CBC/PKCS5Padding", "AES-CBC"),
        ("aes-128-cbc", "AES-128-CBC"),
        ("DESede/ECB/PKCS5Padding", "3DES-ECB"),
        ("des-ede3-cbc", "3DES-CBC"),
        ("chacha20-poly1305", "ChaCha20-Poly1305"),
        ("RC4", "RC4"),
        ("RSA/ECB/OAEPWithSHA-256AndMGF1Padding", "RSA encryption"),
        ("rot13", "(not named)"),
        ("", "(not named)"),
        ("aes-257-gcm", "(not named)"),
        ("my-aes-256-gcm", "(not named)"),
    ] {
        assert_eq!(name(cipher(written)), is, "{written}");
    }
}

#[test]
fn a_part_the_text_does_not_give_is_not_filled_in() {
    let plain = cipher("AES").unwrap();
    assert_eq!(
        (plain.parameter, plain.mode, plain.padding),
        (None, None, None)
    );
    assert_eq!(
        plain.quantum,
        Quantum::NotSettled,
        "no key size, no category"
    );
    let java = cipher("AES/CBC/PKCS5Padding").unwrap();
    assert_eq!(
        (java.parameter, java.mode, java.padding),
        (None, Some("cbc"), Some("pkcs5"))
    );
    assert_eq!(name(Some(rsa(None))), "RSA");
    assert_eq!(rsa(Some(2048)).parameter.as_deref(), Some("2048"));
    assert_eq!(
        name(Some(built_on("HMAC", "mac", Some("whirlpool")))),
        "HMAC"
    );
}

#[test]
fn what_nist_says_of_each_is_kept() {
    for (a, is) in [
        (cipher("aes-128-gcm"), Quantum::Category(1)),
        (cipher("aes-192-cbc"), Quantum::Category(3)),
        (cipher("aes-256-ctr"), Quantum::Category(5)),
        (post_quantum("ML-KEM-768"), Quantum::Category(3)),
        (post_quantum("ML-DSA-44"), Quantum::Category(2)),
        (Some(rsa(Some(4096))), Quantum::Broken("RSA")),
        (
            Some(diffie_hellman(None)),
            Quantum::Broken("Finite Field DH and MQV"),
        ),
        (token("ES256"), Quantum::Broken("ECDSA")),
        (token("EdDSA"), Quantum::Broken("EdDSA")),
        (signature("Ed25519"), Quantum::Broken("EdDSA")),
        (
            key_kind("x25519", None, None),
            Quantum::Broken("Elliptic Curve DH and MQV"),
        ),
        (hash("sha256"), Quantum::NotSettled),
        (cipher("camellia-256-cbc"), Quantum::NotSettled),
    ] {
        let a = a.expect("each is named");
        assert_eq!(a.quantum, is, "{}", a.name);
    }
}

#[test]
fn a_token_s_algorithm_is_named_with_its_curve_and_hash_and_none_is_not_one() {
    for (written, is) in [
        ("HS256", "HMAC-SHA-256"),
        ("RS256", "RSA with SHA-256"),
        ("PS384", "RSA-PSS with SHA-384"),
        ("ES256", "ECDSA P-256 with SHA-256"),
        ("ES384", "ECDSA P-384 with SHA-384"),
        ("ES512", "ECDSA P-521 with SHA-512"),
        ("EdDSA", "EdDSA"),
        ("none", "(not named)"),
        ("HS25", "(not named)"),
        ("é", "(not named)"),
    ] {
        assert_eq!(name(token(written)), is, "{written}");
    }
}

#[test]
fn a_hash_and_a_curve_have_one_name_each() {
    for (written, is) in [
        ("sha256", "SHA-256"),
        ("SHA-256", "SHA-256"),
        ("sha3_512", "SHA3-512"),
        ("SHA512/256", "SHA-512/256"),
        ("SHA1", "SHA-1"),
    ] {
        assert_eq!(hash_name(written), Some(is), "{written}");
    }
    assert_eq!(hash_name("sha257"), None);
    for written in ["secp256r1", "prime256v1", "P-256", "nistP256"] {
        assert_eq!(curve(written), Some("P-256"), "{written}");
    }
}
