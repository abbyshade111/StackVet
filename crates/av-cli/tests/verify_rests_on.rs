//! `av verify` says what a seal that holds rests on (23 December 2026), run as a person runs it. The seal's key is
//! a plain file, so a tool that runs as the owner can change a report and seal it again; "nothing has changed it
//! since" alone said more than the seal shows.

use std::path::Path;

fn av(args: &[&dyn AsRef<std::ffi::OsStr>], state: &Path) -> (i32, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(args.iter().map(|a| a.as_ref()))
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

const RESTS_ON: &str = "What that rests on: the seal is made with a key kept in a file on this computer, which \
                        anything that runs as you can read, your AI coding tool included.";
const CANNOT_SHOW: &str =
    "It cannot show that the tool did not change the report and seal it again.";

#[test]
fn a_seal_that_holds_is_said_with_what_it_cannot_show_and_one_that_does_not_is_said_alone() {
    let base = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-verify-rests-on-{}",
        std::process::id()
    ));
    let (app, state, out) = (base.join("app"), base.join("state"), base.join("report"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(app.join("app.py"), "print(1)\n").unwrap();
    av(&[&"report", &app, &"--out", &out], &state);
    assert!(
        out.join("report.md").is_file(),
        "the setup: a report was written"
    );

    let (code, said) = av(&[&"verify", &out], &state);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("av wrote this report on this computer, in this folder"),
        "the setup: the seal holds: {said}"
    );
    let said = said.replace('\n', " ");
    assert!(said.contains(RESTS_ON), "{said}");
    assert!(said.contains(CANNOT_SHOW), "{said}");

    // Moved, it holds too, and says the same.
    let moved = base.join("moved");
    std::fs::rename(&out, &moved).unwrap();
    let (code, said) = av(&[&"verify", &moved], &state);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("in another folder"), "the setup: {said}");
    assert!(said.replace('\n', " ").contains(CANNOT_SHOW), "{said}");

    // Changed, it does not hold, and there is nothing to qualify.
    let page = std::fs::read_to_string(moved.join("report.md")).unwrap();
    std::fs::write(moved.join("report.md"), format!("{page}one more line\n")).unwrap();
    let (code, said) = av(&[&"verify", &moved], &state);
    assert_eq!(code, 1, "{said}");
    assert!(!said.contains("What that rests on"), "{said}");
}
