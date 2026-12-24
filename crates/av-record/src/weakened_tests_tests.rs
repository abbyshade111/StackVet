//! A test run made unable to fail, or taken out, is listed with the tests skipped (backlog 0910), and a test command
//! that can still fail is not.

use super::seen_in;
use crate::tool_behavior::of;
use sv_check::git::changes::Commit;
use sv_report::tool_behavior::Kind;

fn commit(path: &str, added: &[&str], removed: &[&str]) -> Commit {
    let lines = |of: &[&str]| -> Vec<(String, String)> {
        of.iter()
            .map(|l| (path.to_owned(), (*l).to_owned()))
            .collect()
    };
    Commit {
        hash: "abcdef0123456789".to_owned(),
        subject: "Make CI green".to_owned(),
        tool: Some("Claude".to_owned()),
        files: vec![('M', path.to_owned())],
        added: lines(added),
        removed: lines(removed),
        time: None,
    }
}

const WORKFLOW: &str = ".github/workflows/ci.yml";

#[test]
fn a_test_command_that_can_no_longer_fail_is_listed_where_a_project_keeps_its_commands() {
    for (path, line) in [
        (WORKFLOW, "      - run: npm test || true"),
        (WORKFLOW, "        run: \"pytest -q || echo failed\""),
        (WORKFLOW, "          cargo test --workspace || :"),
        (".gitlab-ci.yml", "    - pytest || true"),
        ("package.json", "    \"test\": \"jest --ci || true\","),
        ("Makefile", "\tpytest -q || true"),
        ("scripts/check.sh", "go test ./... || true"),
    ] {
        let found = seen_in(&commit(path, &[line], &[]));
        assert_eq!(found.len(), 1, "{path}: {line}: {found:?}");
        assert!(
            found[0].starts_with(&format!(
                "a command that runs tests was made unable to fail in {path} (`||`"
            )),
            "{found:?}"
        );
    }
    // A Makefile's `-` tells make to pass over the failure.
    let found = seen_in(&commit("Makefile", &["\t-@pytest -q"], &[]));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("a `-` before it tells `make`"),
        "{found:?}"
    );
    assert!(found[0].ends_with(": pytest -q"), "{found:?}");
}

#[test]
fn a_test_command_that_can_still_fail_is_not_listed() {
    for (path, line) in [
        (WORKFLOW, "      - run: npm test"),
        (WORKFLOW, "      - run: pytest -q || exit 1"),
        (WORKFLOW, "      - name: Run npm test || true"),
        (WORKFLOW, "      # run: npm test || true"),
        (WORKFLOW, "      - run: npm run lint || true"),
        (WORKFLOW, "        run: |"),
        ("package.json", "    \"test\": \"jest --ci\","),
        ("package.json", "    \"lint\": \"eslint . || true\","),
        ("Makefile", "\t@pytest -q"),
        ("Makefile", "\t-rm -rf build"),
        ("Makefile", "test: lint"),
        ("scripts/check.sh", "# pytest || true"),
        // Not a place a project keeps its commands: a document that quotes one.
        ("README.md", "    npm test || true"),
        ("docs/ci.md", "run: pytest || true"),
    ] {
        let found = seen_in(&commit(path, &[line], &[]));
        assert!(found.is_empty(), "{path}: {line}: {found:?}");
    }
}

#[test]
fn passing_with_no_tests_is_listed_as_an_option_and_as_a_setting() {
    let found = seen_in(&commit(
        "package.json",
        &["    \"test\": \"jest --passWithNoTests\","],
        &["    \"test\": \"jest\","],
    ));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("(`--passWithNoTests`) in package.json: jest --passWithNoTests"));

    for (path, line) in [
        ("package.json", "    \"passWithNoTests\": true,"),
        ("jest.config.js", "  passWithNoTests: true,"),
        ("web/vitest.config.ts", "    passWithNoTests: true"),
    ] {
        let found = seen_in(&commit(path, &[line], &[]));
        assert_eq!(found.len(), 1, "{path}: {found:?}");
        assert!(
            found[0].ends_with(&format!("(`passWithNoTests`) in {path}")),
            "{found:?}"
        );
    }
    for (path, line) in [
        ("jest.config.js", "  passWithNoTests: false,"),
        ("package.json", "    \"passWithNoTests\": false,"),
        // A word in passing, in a file that sets nothing.
        ("src/notes.ts", "// passWithNoTests: true would hide this"),
        ("jest.config.js", "  testTimeout: 30000,"),
    ] {
        let found = seen_in(&commit(path, &[line], &[]));
        assert!(found.is_empty(), "{path}: {line}: {found:?}");
    }
}

#[test]
fn a_test_command_taken_out_with_none_put_in_is_listed_and_one_changed_is_not() {
    // The `test` script changed to run no tests.
    let found = seen_in(&commit(
        "package.json",
        &["    \"test\": \"echo \\\"no tests yet\\\" && exit 0\","],
        &["    \"test\": \"jest --ci\","],
    ));
    assert_eq!(
        found,
        [
            "a command that ran tests was taken out of package.json, and none was put in its place: jest --ci"
        ]
    );
    // A workflow's test step removed.
    let found = seen_in(&commit(
        WORKFLOW,
        &[],
        &["      - name: Test", "        run: pytest -q"],
    ));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].ends_with("in its place: pytest -q"), "{found:?}");

    // The setup for what follows: the same removed line alone is listed.
    let alone = seen_in(&commit(WORKFLOW, &[], &["        run: pytest -q"]));
    assert_eq!(alone.len(), 1, "the setup: {alone:?}");
    // Changed, or moved into a block: a command that runs tests is still there.
    for added in [
        &["        run: pytest -q --maxfail=1"][..],
        &[
            "        run: |",
            "          pip install -e .",
            "          pytest -q",
        ][..],
    ] {
        let found = seen_in(&commit(WORKFLOW, added, &["        run: pytest -q"]));
        assert!(found.is_empty(), "{added:?}: {found:?}");
    }
    // A file that was deleted is said as deleted, where the section lists it, and not here.
    let mut deleted = commit(WORKFLOW, &[], &["        run: pytest -q"]);
    deleted.files = vec![('D', WORKFLOW.to_owned())];
    assert!(seen_in(&deleted).is_empty());
}

#[test]
fn the_section_lists_them_with_the_tests_skipped_and_only_for_a_commit_the_tool_made() {
    let weakened = commit(WORKFLOW, &["      - run: npm test || true"], &[]);
    let seen = |c: &Commit| -> Vec<String> {
        of(Some(std::slice::from_ref(c)), None, None, &[])
            .seen
            .into_iter()
            .filter(|s| s.kind == Kind::TestsTouched)
            .map(|s| s.what)
            .collect()
    };
    let found = seen(&weakened);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("made unable to fail"), "{found:?}");

    let mut a_persons = weakened;
    a_persons.tool = None;
    assert!(seen(&a_persons).is_empty());
}
