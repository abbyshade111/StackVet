//! `stackvet_check` reads a file nested as deep as long real code on a thread whose stack holds it (23 December
//! 2026). The check runs on a thread of its own, and a thread starts with two megabytes, which in a build made for
//! tests holds far fewer levels of a file's tree than the limit allows (`sv_yaml::depth`): without the stack the
//! server asks for (`sv_frameworks::deep_stack::SIZE`), this test ends the whole run of tests with "stack overflow".

use super::tests::{call, scratch_app, text};
use super::*;

#[test]
fn a_check_over_a_file_nested_nine_hundred_levels_deep_is_answered() {
    let root = scratch_app("deep-file", "flask-booking");
    // Nine hundred values joined with `+`: within the limit of a thousand levels, and deeper than two megabytes hold.
    std::fs::write(
        root.join("app/chain.py"),
        format!("x = {}\n", vec!["a"; 900].join(" + ")),
    )
    .unwrap();
    // And one far past the limit, which is said to be not read.
    std::fs::write(
        root.join("app/deep.py"),
        format!("x = {}1{}\n", "(".repeat(20_000), ")".repeat(20_000)),
    )
    .unwrap();
    let server = Server::new(&root).unwrap();
    let check = call(&server, "stackvet_check", json!({ "path": "app" }));
    assert_eq!(check["isError"], false, "{}", text(&check));
    let said = text(&check);
    assert!(
        said.contains("deep.py") && said.contains("levels deep"),
        "the file past the limit is not said to be unread: {said}"
    );
    assert!(
        !said.contains("chain.py"),
        "the file within the limit was not read: {said}"
    );
    std::fs::remove_dir_all(&root).ok();
}
