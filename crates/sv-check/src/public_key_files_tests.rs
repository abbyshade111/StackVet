//! Which public keys are read from the app's files, and in what form.

use super::*;

/// A key's shape with no key in it, put together so that this file holds none.
fn key(kind: &str, end_of_line: &str) -> String {
    let middle = "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8A+/09";
    format!(
        "-----BEGIN {kind}-----{end_of_line}{middle}{end_of_line}{middle}=={end_of_line}-----END {kind}-----"
    )
}

#[test]
fn a_public_key_is_read_from_a_file_of_its_own_and_from_a_setting_on_one_line() {
    for kind in ["PUBLIC KEY", "RSA PUBLIC KEY"] {
        let whole = key(kind, "\n");
        assert_eq!(keys_in(&format!("{whole}\n")), std::slice::from_ref(&whole));
        let one_line = format!("JWT_PUBLIC=\"{}\"\nPORT=1\n", key(kind, "\\n"));
        assert_eq!(keys_in(&one_line), [whole]);
    }
    let both = format!(
        "{}\n{}\n",
        key("PUBLIC KEY", "\n"),
        key("RSA PUBLIC KEY", "\n")
    );
    assert_eq!(keys_in(&both).len(), 2);
}

#[test]
fn a_private_key_and_what_only_speaks_of_a_key_are_not_read() {
    for text in [
        key("PRIVATE KEY", "\n"),
        key("RSA PRIVATE KEY", "\n"),
        "-----BEGIN PUBLIC KEY-----\n...\n-----END PUBLIC KEY-----".to_owned(),
        "-----BEGIN PUBLIC KEY-----\" + body + \"-----END PUBLIC KEY----- and more than forty letters".to_owned(),
        // As long as a key and not one, and made of a key's letters and too short to be one.
        "-----BEGIN PUBLIC KEY-----\nput the key your provider gave you here, on as many lines as it has\n-----END PUBLIC KEY-----".to_owned(),
        "-----BEGIN PUBLIC KEY-----\nMIIBIjANBg\n-----END PUBLIC KEY-----".to_owned(),
        key("PUBLIC KEY", "\n").replace("-----END PUBLIC KEY-----", ""),
        key("PUBLIC KEY", "\n").replace("END", "NED"),
    ] {
        assert!(keys_in(&text).is_empty(), "{text}");
    }
}

#[test]
fn each_key_in_the_app_s_folder_is_given_once() {
    let dir = sv_frameworks::scratch::Scratch::new("public-key-files");
    let one = key("PUBLIC KEY", "\n");
    std::fs::create_dir_all(dir.path().join("keys")).unwrap();
    std::fs::write(dir.path().join("keys/public.pem"), format!("{one}\n")).unwrap();
    std::fs::write(
        dir.path().join("config.js"),
        format!("const k = `{one}`;\n"),
    )
    .unwrap();
    std::fs::write(dir.path().join("app.js"), "listen()\n").unwrap();
    assert_eq!(keys(&Listing::of(dir.path())), [one]);
}
