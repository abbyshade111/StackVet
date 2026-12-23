//! `av verify` says when a report is an earlier one put back over a newer one (the review of 23 December 2026), run as
//! a person runs it. Its seal holds, since `av` wrote it and nothing changed it, and it is not what `av` last found.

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

/// Every file in `dir`, by name.
fn files(dir: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| (e.file_name(), std::fs::read(e.path()).unwrap()))
        .collect()
}

#[test]
fn an_earlier_report_put_back_is_said_to_be_earlier_and_does_not_hold() {
    let base = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-verify-earlier-{}",
        std::process::id()
    ));
    let (state, out) = (base.join("state"), base.join("report"));
    std::fs::create_dir_all(&state).unwrap();
    // Two apps, so the two reports written into the one folder differ.
    for app in ["one", "two"] {
        std::fs::create_dir_all(base.join(app)).unwrap();
        std::fs::write(base.join(app).join("app.py"), "print(1)\n").unwrap();
    }
    av(&[&"report", &base.join("one"), &"--out", &out], &state);
    let first = files(&out);
    let (code, said) = av(&[&"verify", &out], &state);
    assert_eq!(code, 0, "the setup: the first report verifies: {said}");

    av(&[&"report", &base.join("two"), &"--out", &out], &state);
    assert_ne!(first, files(&out), "the setup: the second report differs");
    let (code, said) = av(&[&"verify", &out], &state);
    assert_eq!(code, 0, "the newest report verifies: {said}");

    for (name, bytes) in &first {
        std::fs::write(out.join(name), bytes).unwrap();
    }
    let (code, said) = av(&[&"verify", &out], &state);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("it is not the newest"), "{said}");
    assert!(said.contains("this earlier one was put back"), "{said}");
}
