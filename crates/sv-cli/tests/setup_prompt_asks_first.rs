//! The setup prompts say at the start what `sv` itself says later (backlogs 0828 and 0833).
//!
//! The build prompt asks for `docs/ai-tools.md` before any code is written, in `sv doctor`'s words, so an AI coding
//! tool does not first learn of the file partway through a build, when the rule that names it stops the tool. And
//! each prompt that runs `sv connect` has the tool read what it prints on standard error, and keep what a `stackvet`
//! entry already in the settings file has that the printed one does not, naming the kinds `sv connect` names.

use std::path::Path;

fn read(relative: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join(relative)).unwrap()
}

/// Words on one line, the quote marks and the line breaks gone.
fn flat(text: &str) -> String {
    text.lines()
        .map(|l| l.trim_start_matches('>').trim())
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// One prompt of the setup page, between its markers, as one line of words. The setup is asserted: a marker renamed
/// would otherwise leave a test reading nothing.
fn prompt(name: &str) -> String {
    let page = read("docs/prompts/setup.md");
    let start = page
        .find(&format!("<!-- {name}:start -->"))
        .unwrap_or_else(|| panic!("{name}: start marker"));
    let end = page
        .find(&format!("<!-- {name}:end -->"))
        .unwrap_or_else(|| panic!("{name}: end marker"));
    assert!(start < end, "{name}: markers in order");
    let text = flat(&page[start..end]);
    assert!(text.contains("Step 1."), "{name}: a prompt with steps");
    text
}

fn sv(folder: &Path, args: &[&str]) -> std::process::Output {
    sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .current_dir(folder)
        .args(args)
        .output()
        .expect("sv runs")
}

#[test]
fn the_build_prompt_asks_for_the_list_of_ai_tools_before_any_code_in_sv_doctors_words() {
    // What `sv doctor` says to write, when the app's rules name the file and it is missing.
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-prompt-ai-tools-{}",
        std::process::id()
    ));
    std::fs::write(
        dir.join("AGENTS.md"),
        format!(
            "{}\n- Use only the AI tools that `docs/ai-tools.md` names.\n{}\n",
            sv_frameworks::names::RULES_BEGIN,
            sv_frameworks::names::RULES_END
        ),
    )
    .unwrap();
    let out = sv(&dir, &["doctor", "."]);
    let doctor = flat(&String::from_utf8_lossy(&out.stdout));
    let what_to_write =
        "which AI tools may be used on this app, and what kinds of data each may be given";
    // The setup: `sv doctor` did ask for the file, in these words.
    assert!(doctor.contains("list of AI tools:"), "{doctor}");
    assert!(doctor.contains(what_to_write), "{doctor}");

    let build = prompt("setup-step-5");
    let asked = build
        .find("`docs/ai-tools.md`")
        .expect("the build prompt names docs/ai-tools.md");
    let building = build
        .find("Then, as we build:")
        .expect("where the build starts");
    assert!(
        asked < building,
        "the file is asked for before the build starts: {build}"
    );
    for said in [
        what_to_write,
        "to stop and ask me when it is missing",
        "write the file from my answers",
    ] {
        assert!(build.contains(said), "{said}: {build}");
    }
}

#[test]
fn each_prompt_that_runs_sv_connect_keeps_a_stackvet_entry_already_there() {
    // What `sv connect` names, for a tool whose settings file already has an entry with more in it.
    let dir = sv_frameworks::scratch::Scratch::new_canonical(format!(
        "sv-prompt-entry-{}",
        std::process::id()
    ));
    let docker = "/usr/local/bin/docker";
    let there = serde_json::json!({
        "mcpServers": { "stackvet": {
            "command": "/opt/homebrew/bin/av",
            "args": ["proxy", "--", docker, "run", "--rm", "-i", "-v", "/Users/me/notes:/sv-state/notes",
                     "-e", "XDG_STATE_HOME=/sv-state", "ghcr.io/abbyshade111/stackvet-sv", "mcp"],
        } }
    });
    std::fs::write(
        dir.join(".mcp.json"),
        serde_json::to_string_pretty(&there).unwrap(),
    )
    .unwrap();
    let out = sv(&dir, &["connect", "claude", "--docker", docker]);
    let said = flat(&String::from_utf8_lossy(&out.stderr));
    // The setup: it said so on standard error, and named all three kinds.
    assert!(said.contains("already has a `stackvet` entry"), "{said}");
    for kind in ["`av proxy`", "the mount", "the environment variable"] {
        assert!(said.contains(kind), "{kind}: {said}");
    }

    for (name, kinds) in [
        (
            "setup-prompt",
            &["`av proxy`", "a mount", "an environment variable"][..],
        ),
        // On Windows StackVet is not run in Docker, so the prompt names no mount.
        ("setup-windows", &["`av proxy`", "environment variable"][..]),
    ] {
        let text = prompt(name);
        assert!(text.contains(" connect"), "{name} runs connect: {text}");
        let over = "If the file already has an entry named `stackvet`, don't write the printed one over it";
        for said in [
            "Read what it prints on standard error too",
            over,
            "Tell me what it has that the printed one does not, and keep those",
            "change only what needs changing in the entry that is there",
        ] {
            assert!(text.contains(said), "{name}: {said}");
        }
        for kind in kinds {
            assert!(text.contains(kind), "{name}: {kind}");
        }
        // Said before the tool is told it may write.
        assert!(
            text.find(over) < text.find("Write it only after I say yes"),
            "{name}: {text}"
        );
    }
}
