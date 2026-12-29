//! What `cv mcp` tells an AI coding tool of a deployment file left out for being where test code is kept (backlog 1005).

use super::tests::checked_text;

const MANIFEST: (&str, &str) = (
    "examples/deploy.yaml",
    "apiVersion: v1\nkind: Pod\nmetadata:\n  name: x\nspec:\n  containers:\n    - name: x\n      image: nginx\n",
);

#[test]
fn a_file_left_out_is_named_with_what_was_not_examined() {
    let text = checked_text(
        "left-out",
        &[("Dockerfile", "FROM node:24\nUSER node\n"), MANIFEST],
    );
    let (_, not_examined) = text
        .split_once("Not examined:")
        .expect("the part that says what was not examined");
    assert!(not_examined.contains("left out: "), "{text}");
    assert!(not_examined.contains("examples/deploy.yaml"), "{text}");
}

#[test]
fn a_folder_with_nothing_else_is_not_said_to_hold_no_deployment_file() {
    let text = checked_text("all-left-out", &[MANIFEST]);
    assert!(!text.contains("It found no Dockerfile"), "{text}");
    assert!(
        text.contains("Every deployment file it found was left out"),
        "{text}"
    );
}
