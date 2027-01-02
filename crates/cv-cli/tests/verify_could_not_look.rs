//! `cv verify` tells a report it could not look into from one that does not hold (backlog 0923): with this computer's
//! report key unreadable it ends with 3, as with no folder to look at, and nothing in a report can bring that about.

use std::path::Path;

fn cv(args: &[&dyn AsRef<std::ffi::OsStr>], state: &Path) -> (i32, String) {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_cv"))
        .args(args.iter().map(|a| a.as_ref()))
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("cv runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn a_key_that_cannot_be_read_is_not_a_seal_that_does_not_hold_and_no_report_can_ask_for_it() {
    let base = sv_frameworks::scratch::Scratch::new_canonical("cv-verify-could-not-look");
    let (app, state, out) = (base.join("app"), base.join("state"), base.join("report"));
    std::fs::create_dir_all(&app).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    std::fs::write(app.join("Dockerfile"), "FROM scratch\n").unwrap();
    cv(&[&"check", &app, &"--out", &out], &state);
    let (code, said) = cv(&[&"verify", &out], &state);
    assert_eq!(code, 0, "the setup: the seal holds: {said}");

    // A report made to look right, sealed with a key nobody here has: looked at, and not shown. Were this 3, whoever
    // wrote the report could choose "could not look" for it.
    let marker = out.join(".configvet-report");
    let sealed = std::fs::read_to_string(&marker).unwrap();
    let real = sealed
        .lines()
        .find_map(|l| l.split("v1:").nth(1))
        .expect("the setup: the marker holds a seal")
        .to_owned();
    for made_up in [
        sealed.replace(&real, &format!("{}:{}", "0".repeat(16), "a".repeat(64))),
        sealed.replace(&real, "nonsense"),
        "nothing in it\n".to_owned(),
    ] {
        std::fs::write(&marker, made_up).unwrap();
        let (code, said) = cv(&[&"verify", &out], &state);
        assert_eq!(code, 1, "{said}");
        assert!(
            said.contains("cv cannot show it wrote this report"),
            "{said}"
        );
    }
    std::fs::write(&marker, sealed).unwrap();

    // The same report, whole again, and this computer's key damaged.
    let key = state.join("stackvet").join(sv_check::seal::REPORT_KEY_FILE);
    let kept = std::fs::read(&key).expect("the setup: the report key is where this looks");
    std::fs::write(&key, "not a key\n").unwrap();
    let (code, said) = cv(&[&"verify", &out], &state);
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("does not hold a report key"), "{said}");
    std::fs::write(&key, kept).unwrap();
    assert_eq!(
        cv(&[&"verify", &out], &state).0,
        0,
        "and the key put back, it holds"
    );
}
