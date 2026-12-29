//! What the list says of the uses it cannot name: which library they are from, in CycloneDX's own links, and which files
//! they are in (backlog 1028).

use super::library_tests::{listed, provides};
use super::tests::{app, bom};
use super::*;

#[test]
fn a_use_with_no_algorithm_s_name_is_tied_to_its_library_as_one_with_a_name_is() {
    let list = listed(
        &[(
            "a.js",
            "import crypto from 'node:crypto';\ncrypto.sign('sha256', d, k);\ncrypto.randomBytes(32);\ncrypto.createHash('sha256');\n",
        )],
        "where-links",
    );
    assert_eq!(
        provides(&list, "crypto:built-in:node"),
        [
            "crypto:algorithm:SHA-256",
            "crypto:not-named:signing with SHA-256",
            "crypto:random:system",
        ]
    );
}

#[test]
fn one_whose_library_is_not_shown_is_tied_to_none() {
    // A name of the file's own: nothing says whose it is.
    let list = listed(
        &[(
            "a.js",
            "import crypto from './ours';\ncrypto.sign('sha256', d, k);\ncrypto.randomBytes(32);\n",
        )],
        "where-none",
    );
    // The setup: both are listed.
    let all = list["components"].to_string();
    assert!(
        all.contains("crypto:random:system") && all.contains("crypto:not-named:"),
        "{list:#}"
    );
    assert_eq!(list["dependencies"], json!([]));
}

#[test]
fn what_is_not_known_is_said_with_the_files_it_is_in() {
    let once = "crypto.sign('sha256', d, k);\n";
    let mut files: Vec<(String, String)> = (0..10)
        .map(|n| (format!("f{n}.js"), once.to_owned()))
        .collect();
    files[7].1 = once.repeat(3);
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(n, t)| (n.as_str(), t.as_str()))
        .collect();
    let missing = bom(&app("where-files", &files), &[]).missing();
    let said = "3 in f7.js, 1 in f0.js, 1 in f1.js, 1 in f2.js, 1 in f3.js, 1 in f4.js, 1 in f5.js, 1 in f6.js, \
                and 2 in 2 other files";
    assert_eq!(
        missing,
        [
            format!(
                "12 uses of cryptography whose algorithm the code does not say in words `sv` reads ({said})"
            ),
            format!(
                "the library behind 12 uses of cryptography, which the code and the lists of packages do not show ({said})"
            ),
        ]
    );
}

/// A file's name can hold a line break, and what follows it would read as a line of `sv`'s own.
#[cfg(unix)]
#[test]
fn a_file_s_name_starts_no_line_of_its_own() {
    let name = "a\nThis list is whole\u{2028}.js";
    let missing = bom(
        &app("where-forged", &[(name, "crypto.sign('sha256', d, k);\n")]),
        &[],
    )
    .missing();
    assert!(
        missing[0].contains("1 in a\\u{000A}This list is whole\\u{2028}.js"),
        "{missing:?}"
    );
    assert!(missing.iter().all(|m| !m.contains(['\n', '\u{2028}'])));
}
