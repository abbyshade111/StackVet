//! `sv doctor`'s answer about the hook record's hook (backlog 0818): the program it names, there or gone.

use super::State;
use super::hook::{first_word, hook_program};
use serde_json::json;
use std::path::Path;

fn app(name: &str) -> sv_frameworks::scratch::Scratch {
    sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-doctor-hook-{name}-{}",
        std::process::id()
    ))
}

/// The settings `sv connect claude --hook` prints, for `program`, written into the app's `file`.
fn settings(app: &Path, file: &str, program: &Path) {
    let block = crate::connect::hook_block(program, app);
    let at = app.join(file);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, serde_json::to_string_pretty(&block).unwrap()).unwrap();
}

#[test]
fn no_hook_no_answer() {
    let dir = app("none");
    assert!(hook_program(&dir).is_none());
    std::fs::create_dir_all(dir.join(".claude")).unwrap();
    std::fs::write(
        dir.join(".claude/settings.json"),
        json!({"hooks": {}}).to_string(),
    )
    .unwrap();
    assert!(hook_program(&dir).is_none());
}

#[test]
fn a_program_that_is_there_is_ready() {
    let dir = app("there");
    let program = dir.join("bin/it's sv");
    std::fs::create_dir_all(program.parent().unwrap()).unwrap();
    std::fs::write(&program, b"a program").unwrap();
    settings(&dir, ".claude/settings.local.json", &program);
    let answer = hook_program(&dir).expect("an answer");
    assert_eq!(answer.state, State::Ready, "{}", answer.said);
    assert!(
        answer.said.contains(&program.display().to_string()),
        "{}",
        answer.said
    );
    assert!(
        answer.said.quotes_app(),
        "the program's path is the settings' own text"
    );
}

#[test]
fn a_program_an_upgrade_removed_is_not_ready_and_says_how_to_mend_it() {
    let dir = app("gone");
    let program = dir.join("Cellar/sv/0.3.1/libexec/sv");
    settings(&dir, ".claude/settings.local.json", &program);
    assert!(
        !program.exists(),
        "the setup names a program that is not there"
    );
    let answer = hook_program(&dir).expect("an answer");
    assert_eq!(answer.state, State::NotReady, "{}", answer.said);
    assert!(answer.said.contains("not there"), "{}", answer.said);
    assert!(
        answer.said.contains("sv connect claude --hook"),
        "{}",
        answer.said
    );
}

#[cfg(unix)]
#[test]
fn a_program_in_a_version_folder_is_ready_but_warned_of() {
    let dir = app("versioned");
    let real = dir.join("Cellar/sv/0.4.0/libexec/sv");
    std::fs::create_dir_all(real.parent().unwrap()).unwrap();
    std::fs::write(&real, b"a program").unwrap();
    std::fs::create_dir_all(dir.join("opt")).unwrap();
    std::os::unix::fs::symlink("../Cellar/sv/0.4.0", dir.join("opt/sv")).unwrap();
    settings(&dir, ".claude/settings.json", &real);
    let answer = hook_program(&dir).expect("an answer");
    assert_eq!(answer.state, State::Ready, "{}", answer.said);
    assert!(
        answer.said.contains("next upgrade removes"),
        "{}",
        answer.said
    );
    assert!(answer.said.contains("opt/sv/libexec/sv"), "{}", answer.said);
}

#[test]
fn a_bare_name_cannot_be_told() {
    let dir = app("bare");
    std::fs::create_dir_all(dir.join(".claude")).unwrap();
    let hooks = json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "sv hook-record --app ."}]}]}});
    std::fs::write(dir.join(".claude/settings.local.json"), hooks.to_string()).unwrap();
    let answer = hook_program(&dir).expect("an answer");
    assert_eq!(answer.state, State::CannotTell, "{}", answer.said);
}

#[test]
fn the_first_word_is_read_as_a_shell_reads_it() {
    assert_eq!(
        first_word("'/a b/it'\\''s sv' hook-record --app '/x'").unwrap(),
        "/a b/it's sv"
    );
    assert_eq!(first_word("\"/a b/sv\" hook-record").unwrap(), "/a b/sv");
    assert_eq!(
        first_word("/opt/homebrew/bin/sv hook-record").unwrap(),
        "/opt/homebrew/bin/sv"
    );
    assert_eq!(first_word("'unclosed hook-record"), None);
}
