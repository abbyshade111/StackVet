//! Every heading a design-time prompt tells the AI coding tool to write in security-notes.md is one the notes reader
//! counts (backlog 0825). The prompts name sections by their titles alone ("Business limits", "What the app logs");
//! the reader found a section only by a heading starting with its `V` id, so a tool that followed a prompt word for
//! word got no credit for its answer.

use std::path::PathBuf;

fn data(file: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../data")
        .join(file)
}

/// The headings a prompt names for security-notes.md: each `"…"` after `security-notes.md under`, joined by "and".
fn named_headings(prompt: &str) -> Vec<String> {
    let flat = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    for (at, _) in flat.match_indices("security-notes.md under") {
        let rest = &flat[at + "security-notes.md under".len()..];
        // The quoted names that follow, while they are joined by "and" or a comma.
        let mut rest = rest.trim_start();
        while let Some(after) = rest.strip_prefix('"') {
            let Some(end) = after.find('"') else { break };
            out.push(after[..end].to_owned());
            rest = after[end + 1..].trim_start();
            rest = rest
                .strip_prefix("and ")
                .or_else(|| rest.strip_prefix(", and "))
                .or_else(|| rest.strip_prefix(", "))
                .unwrap_or("");
        }
    }
    out
}

/// What the reader makes of a notes file holding `heading` with an answer under it.
fn counted(catalog: &sv_check::notes::Catalog, heading: &str) -> Vec<String> {
    let answer = "Written by: owner\n\nFive wrong passwords in fifteen minutes lock the account for fifteen minutes, \
                  counted per account, and the app answers 429 until then.\n";
    let text = format!("# Security notes\n\n## {heading}\n\n{answer}");
    let answers = sv_check::notes::read_answers(catalog, &text);
    answers.answered().into_iter().map(|(id, _)| id).collect()
}

#[test]
fn every_heading_a_design_prompt_names_is_counted_by_the_notes_reader() {
    let catalog = sv_check::notes::Catalog::load(&data("security-notes.json")).unwrap();
    let prompts: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(data("design-prompts.json")).unwrap())
            .unwrap();
    let mut seen = 0;
    for p in prompts["prompts"].as_array().unwrap() {
        let id = p["id"].as_str().unwrap();
        for heading in named_headings(p["prompt"].as_str().unwrap()) {
            seen += 1;
            let ids = counted(&catalog, &heading);
            assert_eq!(ids.len(), 1, "{id}: \"{heading}\" is counted as {ids:?}");
        }
    }
    // The setup: the prompts the item names, at least ("Every way to sign in", "How long someone stays signed in",
    // "Business limits", "How sign-in is protected against guessing", "What the app logs").
    assert!(seen >= 5, "only {seen} headings were found in the prompts");
}

#[test]
fn a_title_heading_counts_for_its_own_section_and_an_id_heading_still_does() {
    let catalog = sv_check::notes::Catalog::load(&data("security-notes.json")).unwrap();
    assert_eq!(counted(&catalog, "Business limits"), ["V2.1.3"]);
    assert_eq!(counted(&catalog, "what the app logs:"), ["V16.1.1"]);
    assert_eq!(counted(&catalog, "V2.1.3 — Business limits"), ["V2.1.3"]);
    // A heading of the owner's own that is no section's title still counts for nothing.
    assert!(counted(&catalog, "Our business").is_empty());
}
