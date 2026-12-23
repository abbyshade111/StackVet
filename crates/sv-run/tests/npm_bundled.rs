//! A lockfile entry marked as bundled is passed over only where npm takes the mark that way (23 December 2026).
//! `not_from_the_registry` skipped any entry with `inBundle`, and npm honors it only for a package inside another:
//! a top-level entry with `"resolved": "git+https://…"` and `"inBundle": true` was read as clean and then cloned by
//! npm, which runs a cloned package's `prepare` script even under `--ignore-scripts`, in the one container of `sv`'s
//! that can reach the internet (ADR-052). The same file can carry clean `packages` beside something else under
//! `dependencies`, and `package.json` can ask for a git address outright; each is refused here before anything runs.

use sv_run::install::{NPM_REGISTRY, asked_for_elsewhere, not_from_the_registry, plan};

const NODE: &str = "node:22-alpine";

fn from_registry(name: &str) -> serde_json::Value {
    serde_json::json!({
        "version": "1.0.0",
        "resolved": format!("{NPM_REGISTRY}{name}/-/{name}-1.0.0.tgz"),
        "integrity": "sha512-AAAA",
    })
}

fn lock_v3(packages: &[(&str, serde_json::Value)]) -> String {
    let mut all = serde_json::Map::new();
    all.insert(
        String::new(),
        serde_json::json!({ "name": "app", "version": "1.0.0" }),
    );
    for (path, entry) in packages {
        all.insert((*path).to_owned(), entry.clone());
    }
    serde_json::json!({ "name": "app", "lockfileVersion": 3, "packages": all }).to_string()
}

fn app(tag: &str, package: &str, lock: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-npm-bundled-{tag}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("package.json"), package).unwrap();
    std::fs::write(dir.join("package-lock.json"), lock).unwrap();
    dir
}

const PLAIN: &str = r#"{"name":"app","version":"1.0.0"}"#;

#[test]
fn a_package_bundled_inside_another_with_no_address_of_its_own_is_still_passed_over() {
    // The control: what npm itself writes for a bundled package. Without it, every refusal below would pass on a
    // check that refuses everything.
    let lock = lock_v3(&[
        ("node_modules/outer", from_registry("outer")),
        (
            "node_modules/outer/node_modules/inner",
            serde_json::json!({ "version": "1.0.0", "inBundle": true }),
        ),
    ]);
    assert_eq!(not_from_the_registry(&lock).unwrap(), Vec::<String>::new());
    let dir = app("control", PLAIN, &lock);
    let planned = plan(&dir, NODE);
    std::fs::remove_dir_all(&dir).ok();
    assert!(planned.is_ok(), "{:?}", planned.err());
}

#[test]
fn the_bundled_mark_on_a_top_level_package_or_beside_an_address_is_refused() {
    #[rustfmt::skip]
    let cases: &[(&str, &str, serde_json::Value, &str)] = &[
        ("top-git", "node_modules/evil", serde_json::json!({ "version": "1.0.0", "resolved": "git+https://example.com/evil.git#abc", "inBundle": true }), "evil (marked as bundled inside another package, but it is inside none)"),
        ("top-bare", "node_modules/evil", serde_json::json!({ "version": "1.0.0", "inBundle": true }), "evil (marked as bundled inside another package, but it is inside none)"),
        ("nested-git", "node_modules/express/node_modules/evil", serde_json::json!({ "version": "1.0.0", "resolved": "git+ssh://git@example.com/evil.git#abc", "inBundle": true }), "evil (marked as bundled inside another package, but it names a download address of its own)"),
        ("scoped", "node_modules/@scope/evil", serde_json::json!({ "version": "1.0.0", "resolved": "https://example.com/evil.tgz", "inBundle": true }), "@scope/evil (marked as bundled inside another package, but it is inside none)"),
    ];
    for (tag, path, entry, said) in cases {
        let lock = lock_v3(&[
            ("node_modules/express", from_registry("express")),
            (path, entry.clone()),
        ]);
        assert_eq!(not_from_the_registry(&lock).unwrap(), [*said], "{tag}");
        let dir = app(tag, PLAIN, &lock);
        let refused = plan(&dir, NODE).unwrap_err();
        std::fs::remove_dir_all(&dir).ok();
        assert!(refused.contains(said), "{tag}: {refused}");
    }
}

#[test]
fn version_1s_bundled_mark_is_honored_only_below_the_top() {
    let lock = |top: serde_json::Value, inner: serde_json::Value| {
        serde_json::json!({
            "name": "app", "lockfileVersion": 1,
            "dependencies": {
                "express": {
                    "version": "4.0.0",
                    "resolved": format!("{NPM_REGISTRY}express/-/express-4.0.0.tgz"),
                    "integrity": "sha512-AAAA",
                    "dependencies": { "inner": inner }
                },
                "top": top,
            }
        })
        .to_string()
    };
    let bundled = serde_json::json!({ "version": "1.0.0", "bundled": true });
    assert_eq!(
        not_from_the_registry(&lock(from_registry("top"), bundled.clone())).unwrap(),
        Vec::<String>::new(),
        "the control: a bundled package below the top"
    );
    assert_eq!(
        not_from_the_registry(&lock(
            serde_json::json!({ "version": "git+https://example.com/top.git#abc", "bundled": true }),
            bundled
        ))
        .unwrap(),
        ["top (marked as bundled inside another package, but it is inside none)"]
    );
}

#[test]
fn a_lockfile_with_both_halves_is_read_in_both() {
    // npm reads `dependencies` when the file says version 1, whatever `packages` holds.
    let lock = serde_json::json!({
        "name": "app", "lockfileVersion": 1,
        "packages": {
            "": { "name": "app", "version": "1.0.0" },
            "node_modules/express": from_registry("express"),
        },
        "dependencies": {
            "express": { "version": "git+https://example.com/express.git#abc" }
        }
    })
    .to_string();
    assert_eq!(
        not_from_the_registry(&lock).unwrap(),
        ["express (no download address)"]
    );
    // The control: version 2 as npm writes it, the same packages in both halves.
    let lock = serde_json::json!({
        "name": "app", "lockfileVersion": 2,
        "packages": {
            "": { "name": "app", "version": "1.0.0" },
            "node_modules/express": from_registry("express"),
        },
        "dependencies": { "express": from_registry("express") }
    })
    .to_string();
    assert_eq!(not_from_the_registry(&lock).unwrap(), Vec::<String>::new());
}

#[test]
fn package_json_asking_for_anything_but_a_registry_version_is_refused() {
    let lock = lock_v3(&[("node_modules/express", from_registry("express"))]);
    for (tag, asked) in [
        ("git", "git+https://example.com/evil.git"),
        ("ssh", "git@example.com:someone/evil.git"),
        ("github", "someone/evil"),
        ("github-prefix", "github:someone/evil"),
        ("tarball", "https://example.com/evil.tgz"),
        ("file", "file:../evil"),
        ("folder", "../evil"),
        ("alias-git", "npm:evil@git+https://example.com/evil.git"),
    ] {
        let package = serde_json::json!({
            "name": "app", "version": "1.0.0",
            "dependencies": { "express": "^4.0.0" },
            "devDependencies": { "evil": asked },
        })
        .to_string();
        let found = asked_for_elsewhere(&package).unwrap();
        assert_eq!(found.len(), 1, "{tag}: {found:?}");
        assert!(found[0].starts_with("evil (asks for "), "{tag}: {found:?}");
        let dir = app(tag, &package, &lock);
        let refused = plan(&dir, NODE).unwrap_err();
        std::fs::remove_dir_all(&dir).ok();
        assert!(
            refused.contains("package.json") && refused.contains("evil (asks for"),
            "{tag}: {refused}"
        );
    }
    // The control: every form the registry's own packages are asked for in.
    let package = serde_json::json!({
        "name": "app", "version": "1.0.0",
        "dependencies": {
            "a": "1.2.3", "b": "^1.2.3", "c": "~1.2", "d": ">=1.0.0 <2.0.0", "e": "1.x || 2.x", "f": "*",
            "g": "latest", "h": "", "i": "npm:other@^1.0.0", "j": "npm:@scope/other@2.0.0", "k": "1.0.0 - 2.0.0",
            "@scope/l": "^3.0.0-beta.1"
        },
    })
    .to_string();
    assert_eq!(asked_for_elsewhere(&package).unwrap(), Vec::<String>::new());
    let dir = app("registry-forms", &package, &lock);
    let planned = plan(&dir, NODE);
    std::fs::remove_dir_all(&dir).ok();
    assert!(planned.is_ok(), "{:?}", planned.err());
}
