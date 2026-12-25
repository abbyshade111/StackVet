//! `av report` lists an entry the owner sealed through `sv review`, which the tool only committed, once as the owner's,
//! never as written in their name (backlog 0839). A seal counts only when it holds for the file as that commit left it,
//! against the owner's list of trusted keys, and was not in the file before that commit.

use std::path::Path;
use std::process::Command;

fn folder(test: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "av-owner-sealed-{test}-{}",
        std::process::id()
    ))
}

fn av(app: &Path, state: &Path) -> String {
    let out = sv_frameworks::test_home::command(env!("CARGO_BIN_EXE_av"))
        .args(["report", app.to_str().unwrap()])
        .env("XDG_STATE_HOME", state)
        .env("XDG_CONFIG_HOME", state)
        .env_remove("SV_TRUSTED_SEALS")
        .output()
        .expect("av runs");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn tool_commit(app: &Path, text: &str) {
    std::fs::write(app.join("stackvet.toml"), text).unwrap();
    git(app, &["add", "-A"]);
    git(
        app,
        &[
            "commit",
            "-qm",
            "more\n\nCo-Authored-By: Claude <noreply@anthropic.com>",
        ],
    );
}

/// The lines under "Written in your name", up to the next empty line.
fn written(out: &str) -> String {
    out.lines()
        .skip_while(|line| !line.trim_start().starts_with("Written in your name"))
        .take_while(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// An app in git with a key this computer trusts for it, and the seal that key makes for a design answer.
fn app(
    test: &str,
) -> (
    sv_frameworks::scratch::Scratch,
    sv_frameworks::scratch::Scratch,
    String,
) {
    let (app, state) = (folder(test), folder(&format!("{test}-state")));
    let keys = state.join("stackvet");
    let key = sv_check::signed::SigningKey::make_in(&keys, None).unwrap();
    let id = sv_check::seal::App::of(&app).unwrap();
    assert!(
        sv_check::signed::trust_here(&keys, &key, &id).unwrap(),
        "the setup"
    );
    // The fields `sv review` seals a design answer over (`sv_check::seal::design_answer_fields`): its kind, the
    // requirement, the answer, where, and who.
    let fields = ["design-answer", "V8.3.1", "yes", "", "owner"];
    let seal = key.for_app(&id).seal(&fields).unwrap();
    git(&app, &["init", "-q", "-b", "main"]);
    std::fs::write(app.join("app.py"), "print(1)\n").unwrap();
    git(&app, &["add", "-A"]);
    git(&app, &["commit", "-qm", "by hand"]);
    (app, state, seal)
}

fn answer(id: &str, answer: &str, seal: Option<&str>) -> String {
    let seal = seal
        .map(|s| format!("seal = \"{s}\"\n"))
        .unwrap_or_default();
    format!("[design.\"{id}\"]\nanswer = \"{answer}\"\nby = \"owner\"\n{seal}")
}

#[test]
fn an_entry_the_owner_sealed_and_the_tool_committed_is_listed_once_as_theirs() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return;
    }
    let (app, state, seal) = app("theirs");
    tool_commit(
        &app,
        &format!(
            "manifest-version = 1\n{}",
            answer("V8.3.1", "yes", Some(&seal))
        ),
    );
    let said = written(&av(&app, &state));
    assert!(
        said.trim_start()
            .starts_with("Written in your name: 1 line"),
        "{said}"
    );
    assert!(
        said.contains("in stackvet.toml, 2 lines in your name, on entries you sealed through `sv review`: each seal holds"),
        "{said}"
    );
    assert!(!said.contains("a seal was written"), "{said}");
    assert!(!said.contains("an entry was given as yours"), "{said}");
}

#[test]
fn a_seal_copied_onto_another_entry_or_an_unsealed_entry_beside_it_is_still_listed() {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        sv_check::test_support::git_may_be_absent();
        return;
    }
    let (app, state, seal) = app("copied");
    // The owner's sealed answer, and in the same commit an answer given as the owner's with no seal.
    tool_commit(
        &app,
        &format!(
            "manifest-version = 1\n{}{}",
            answer("V8.3.1", "yes", Some(&seal)),
            answer("V1.2.3", "no", None)
        ),
    );
    let said = written(&av(&app, &state));
    // The seal holds, so its line is the owner's; but a `by = "owner"` on an unsealed entry leaves every such line
    // listed, since a line cut from a commit does not say which entry it is on.
    assert!(
        said.contains("1 line in your name, on entries you sealed"),
        "{said}"
    );
    assert_eq!(
        said.matches("an entry was given as yours").count(),
        2,
        "{said}"
    );

    // A later commit copies that seal onto a new entry: it was in the file before, so it is not counted as the owner's.
    tool_commit(
        &app,
        &format!(
            "manifest-version = 1\n{}{}",
            answer("V8.3.1", "yes", Some(&seal)),
            answer("V2.1.1", "yes", Some(&seal))
        ),
    );
    let said = written(&av(&app, &state));
    assert!(
        said.contains("a seal was written, which only `sv review` at your own terminal makes"),
        "{said}"
    );
}
