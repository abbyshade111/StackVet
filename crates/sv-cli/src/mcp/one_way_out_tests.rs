//! Each kind of thing the server hands over is written in one place, from an answer built in pieces (ADR-197): a second
//! place could be handed any string, and the compiler would say nothing (backlog 0924, part 3).

/// A source file with its tests cut off.
fn program(source: &str) -> &str {
    source
        .split_once("\n#[cfg(test)]\nmod tests {")
        .map_or(source, |(program, _)| program)
}

#[test]
fn a_result_a_refusal_and_a_prompt_are_each_written_once() {
    let files = [
        ("parts.rs", program(include_str!("../parts.rs")), 1),
        ("protocol.rs", include_str!("protocol.rs"), 1),
        // The prompt that asks for a report, whose text is fixed, and StackVet's own prompts.
        ("catalog.rs", include_str!("catalog.rs"), 2),
        ("mod.rs", include_str!("mod.rs"), 0),
        ("tools.rs", include_str!("tools.rs"), 0),
        ("check_text.rs", include_str!("check_text.rs"), 0),
        ("report_writing.rs", include_str!("report_writing.rs"), 0),
    ];
    for (name, source, times) in files {
        assert_eq!(
            source.matches("\"type\": \"text\"").count(),
            times,
            "{name}"
        );
        // The one way to call a string made while the program runs its own.
        assert!(!source.contains("leak("), "{name}");
    }
}
