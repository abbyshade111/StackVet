//! `sv doctor` (and so `stackvet_status`, which gives the same answers) says "not ready" when the app's rules ask for
//! `docs/ai-tools.md` and it is missing (backlog 0828): the rule `ai-tools-are-named-first` stops the AI coding tool
//! and has it ask the owner then, and nothing said so before the tool met it partway through a build.

use std::path::Path;

fn doctor(dir: &Path) -> String {
    let run = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .arg("doctor")
        .arg(dir)
        .output()
        .expect("sv runs");
    String::from_utf8_lossy(&run.stdout).into_owned()
}

/// How the line about the list of AI tools starts (`ready`, `not ready`), if there is one.
fn state(said: &str) -> Option<String> {
    let line = said.lines().find(|l| l.contains("list of AI tools:"))?;
    Some(
        line.split("list of AI tools:")
            .next()
            .unwrap()
            .trim()
            .to_owned(),
    )
}

fn agents(dir: &Path, rules: &str) {
    std::fs::write(
        dir.join("AGENTS.md"),
        format!(
            "# Notes\n\n{}\n{rules}\n{}\n",
            sv_frameworks::names::RULES_BEGIN,
            sv_frameworks::names::RULES_END
        ),
    )
    .unwrap();
}

#[test]
fn the_list_of_ai_tools_is_asked_for_only_when_the_rules_name_it() {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-doctor-ai-tools-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();

    // The rules name the file and it is missing: not ready, saying what to write.
    agents(
        &dir,
        "- Use only the AI tools that `docs/ai-tools.md` names.",
    );
    let said = doctor(&dir);
    assert_eq!(state(&said).as_deref(), Some("not ready"), "{said}");
    assert!(said.contains("which AI tools may be used"), "{said}");

    // Written: ready.
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(
        dir.join("docs/ai-tools.md"),
        "Claude Code, for code only.\n",
    )
    .unwrap();
    let said = doctor(&dir);
    assert_eq!(state(&said).as_deref(), Some("ready"), "{said}");

    // Rules that do not name it, or a file named only outside StackVet's section: nothing to say.
    std::fs::remove_file(dir.join("docs/ai-tools.md")).unwrap();
    agents(&dir, "- Keep keys out of the code.");
    std::fs::write(
        dir.join("AGENTS.md"),
        format!(
            "We keep docs/ai-tools.md one day.\n{}\n- Keep keys out of the code.\n{}\n",
            sv_frameworks::names::RULES_BEGIN,
            sv_frameworks::names::RULES_END
        ),
    )
    .unwrap();
    let said = doctor(&dir);
    assert_eq!(state(&said), None, "{said}");
}
