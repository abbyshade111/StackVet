//! Every crate's root refuses `unwrap()`, `dbg!`, `todo!`, and `unimplemented!` outside tests (the review of 23
//! December 2026). The refusal is a line at each root, so a new crate, or a root that loses the line, would go
//! unguarded without a word: this reads each root and fails when one does not say it.

use std::path::Path;

const REFUSED: [&str; 4] = [
    "clippy::unwrap_used",
    "clippy::dbg_macro",
    "clippy::todo",
    "clippy::unimplemented",
];

#[test]
fn every_crate_root_refuses_unwrap_and_its_kin_outside_tests() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut roots = Vec::new();
    for entry in std::fs::read_dir(crates).unwrap().flatten() {
        for name in ["lib.rs", "main.rs"] {
            let root = entry.path().join("src").join(name);
            if root.is_file() {
                roots.push(root);
            }
        }
    }
    assert!(
        roots.len() >= 15
            && roots
                .iter()
                .any(|r| r.ends_with("sv-frameworks/src/lib.rs")),
        "the setup: the crates' roots are found: {roots:?}"
    );
    for root in roots {
        let text = std::fs::read_to_string(&root).unwrap();
        // The attribute, however `cargo fmt` lays it out.
        let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let at = squeezed
            .find("#![cfg_attr(not(test),deny(")
            .unwrap_or_else(|| panic!("{} does not refuse them outside tests", root.display()));
        let end = squeezed[at..].find(")]").map_or(squeezed.len(), |n| at + n);
        for lint in REFUSED {
            assert!(
                squeezed[at..end].contains(lint),
                "{} does not refuse {lint}",
                root.display()
            );
        }
    }
}
