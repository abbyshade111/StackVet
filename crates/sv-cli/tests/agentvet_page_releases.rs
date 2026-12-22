//! Each dated change on the AgentVet page names the release that first has it (backlog 0830), as the guide's hook
//! paragraphs do (backlog 0819): the page said "Since 11 December 2026 five more things are set beside an asking", work
//! that merged after `v0.4.0` was cut, so a reader with the newest release did not get it. Now each "since <date>" is
//! followed by "(first in av X.Y.Z)" or "(after av X.Y.Z: ...)", and the version in `Cargo.toml` moving past X.Y.Z makes
//! this test fail until the page says which release has it.

#[path = "releases/mod.rs"]
mod releases;

fn page() -> String {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/website/agentvet-page.md");
    let text = std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn each_dated_change_on_the_agentvet_page_names_its_release() {
    let page = page();
    let (wrong, dated) = releases::problems(&page, env!("CARGO_PKG_VERSION"), "av");
    // The setup: the page's dated changes were found, or this test would pass on nothing.
    assert!(
        dated >= 2,
        "read {dated} dated changes on the AgentVet page; expected at least 2"
    );
    assert!(
        wrong.is_empty(),
        "docs/website/agentvet-page.md:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn the_page_says_plainly_that_the_newest_release_has_less() {
    let page = page();
    assert!(
        page.contains("**The newest release has less than this page describes.**"),
        "{page}"
    );
}

#[test]
fn a_date_with_no_release_or_another_programs_is_caught() {
    let (wrong, dated) = releases::problems(
        "Since 11 December 2026 five more things are set",
        "0.4.0",
        "av",
    );
    assert_eq!(dated, 1);
    assert!(wrong[0].contains("(first in av X.Y.Z)"), "{wrong:?}");
    let (wrong, _) = releases::problems(
        "Since 11 December 2026 (after sv 0.4.0: in a copy) one.",
        "0.4.0",
        "av",
    );
    assert_eq!(
        wrong.len(),
        1,
        "an `sv` release named on the AgentVet page is not read as `av`'s: {wrong:?}"
    );
}
