//! Backlog 1066: no test writes over a program it made, in its own process. `executable` has a child write a
//! program, so that no other test's child can hold it open when it is run; a test that then changed the program with
//! `std::fs::write` met that race all the same, and `main` went red on it on 30 December 2026 (backlog 1063). The
//! guard in `tests.rs` looks for a program made runnable, and one written over is runnable already.

use super::tests::workspace_files;
use std::collections::BTreeSet;
use tree_sitter::{Node, Parser};

/// What one file does with programs.
#[derive(Default)]
struct Programs {
    /// How many times it makes one with `executable`.
    made: usize,
    /// The line, and the text, of each write over one in the test's own process.
    rewritten: Vec<(usize, String)>,
}

/// The calls of one function: each program made, and each file written, by the text that names it.
#[derive(Default)]
struct Calls {
    made: Vec<String>,
    written: Vec<(usize, String, bool)>,
}

/// Reads `source` for each file written, copied to, or created with the standard library that is a program: one the
/// same function made with `executable`, named the same way, or the `command` of an adapter.
///
/// It does not see a program whose path reaches the write under another name or from another function, nor a call
/// inside a macro's own brackets, which the parser gives as loose words.
fn programs(source: &str) -> Programs {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .expect("the Rust grammar loads");
    let tree = parser.parse(source, None).expect("the file is parsed");
    let mut found = Programs::default();
    let mut outside = Calls::default();
    read(tree.root_node(), source, &mut outside, &mut found);
    settle(outside, &mut found);
    found
}

fn read(node: Node, source: &str, calls: &mut Calls, found: &mut Programs) {
    if node.kind() == "call_expression" {
        note(node, source, calls);
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "function_item" {
            // A function's names are its own.
            let mut own = Calls::default();
            read(child, source, &mut own, found);
            settle(own, found);
        } else {
            read(child, source, calls, found);
        }
    }
}

/// Adds `call` to `calls` when it makes a program or writes a file.
fn note(call: Node, source: &str, calls: &mut Calls) {
    let (Some(function), Some(arguments)) = (
        call.child_by_field_name("function"),
        call.child_by_field_name("arguments"),
    ) else {
        return;
    };
    let packed = |n: Node| -> String { source[n.byte_range()].split_whitespace().collect() };
    let mut cursor = arguments.walk();
    let given: Vec<Node> = arguments
        .named_children(&mut cursor)
        .filter(|n| !n.kind().ends_with("comment"))
        .collect();
    let name = packed(function);
    let is = |wanted: &str| name == wanted || name.ends_with(&format!("::{wanted}"));
    // `open` writes only where its options say so.
    let opened = name.ends_with(".open")
        && ["write(true)", "append(true)"]
            .iter()
            .any(|option| name.contains(option));
    let file = if is("executable") || is("fs::write") || is("File::create") || opened {
        given.first()
    } else if is("fs::copy") {
        given.get(1)
    } else {
        None
    };
    let Some(&file) = file else { return };
    let named = packed(file).trim_start_matches('&').to_owned();
    if is("executable") {
        calls.made.push(named);
    } else {
        let line = call.start_position().row + 1;
        calls
            .written
            .push((line, named, names_a_command(file, source)));
    }
}

/// Whether `node` reads a field called `command`, which is where an adapter names its program.
fn names_a_command(node: Node, source: &str) -> bool {
    let mut cursor = node.walk();
    (node.kind() == "field_expression"
        && node
            .child_by_field_name("field")
            .is_some_and(|f| &source[f.byte_range()] == "command"))
        || node
            .children(&mut cursor)
            .any(|child| names_a_command(child, source))
}

fn settle(calls: Calls, found: &mut Programs) {
    let made: BTreeSet<&String> = calls.made.iter().collect();
    for (line, named, command) in &calls.written {
        if *command || made.contains(named) {
            found.rewritten.push((*line, named.clone()));
        }
    }
    found.made += calls.made.len();
}

/// The lines of `source` that write over a program.
fn lines(source: &str) -> Vec<usize> {
    programs(source).rewritten.iter().map(|r| r.0).collect()
}

#[test]
fn no_test_here_writes_over_a_program_in_its_own_process() {
    let (mut made, mut offenders) = (0, Vec::new());
    for file in workspace_files() {
        let source = std::fs::read_to_string(&file).unwrap();
        if !source.contains("executable") && !source.contains("command") {
            continue;
        }
        let found = programs(&source);
        made += found.made;
        for (line, named) in found.rewritten {
            offenders.push(format!("{}:{line} writes {named}", file.display()));
        }
    }
    // The setup: the calls were read, so finding none written over means something. There were 72 on 30 December 2026.
    assert!(made >= 40, "only {made} programs were seen being made");
    assert!(
        offenders.is_empty(),
        "write the program again with sv_check::test_support::executable: {offenders:#?}"
    );
}

#[test]
fn a_program_written_over_is_found_however_it_is_written() {
    // The line that turned `main` red.
    assert_eq!(
        lines("fn t() {\n    std::fs::write(&tool.run.command, text).unwrap();\n}\n"),
        [2]
    );
    for write in [
        "std::fs::write(&tool, text).unwrap();",
        "fs::write(tool, text).unwrap();",
        "std::fs::write(\n        &tool,\n        text,\n    )\n    .unwrap();",
        "std::fs::copy(&other, &tool).unwrap();",
        "let mut f = std::fs::File::create(&tool).unwrap();",
        "let f = OpenOptions::new().write(true).open(&tool).unwrap();",
        "let f = OpenOptions::new().append(true).open(&tool).unwrap();",
        "let again = || std::fs::write(&tool, text).unwrap();",
    ] {
        let source =
            format!("fn t() {{\n    test_support::executable(&tool, A);\n    {write}\n}}\n");
        assert_eq!(lines(&source), [3], "{write}");
    }
    // The path spelled out, and not only a name.
    assert_eq!(
        lines(
            "fn t() {\n    executable(&bin.join(\"curl\"), A);\n    fs::write(bin.join(\"curl\"), B);\n}\n"
        ),
        [3]
    );
}

#[test]
fn what_only_looks_like_a_program_written_over_is_left_alone() {
    for (why, body) in [
        ("written again by a child", "executable(&tool, B);"),
        ("another file", "std::fs::write(&notes, B).unwrap();"),
        (
            "read, and not written",
            "std::fs::File::open(&tool); OpenOptions::new().read(true).open(&tool);",
        ),
        (
            "copied from, and not to",
            "std::fs::copy(&tool, &kept).unwrap();",
        ),
        ("a comment", "// std::fs::write(&tool, B)"),
        ("words in a string", "let s = \"std::fs::write(&tool, B)\";"),
        (
            "a command that is the text and not the file",
            "std::fs::write(&notes, &a.command).unwrap();",
        ),
    ] {
        let source = format!("fn t() {{\n    executable(&tool, A);\n    {body}\n}}\n");
        let found = programs(&source);
        assert!(
            found.made >= 1,
            "the setup: {why}: no program was seen made"
        );
        assert!(found.rewritten.is_empty(), "{why}: {:?}", found.rewritten);
    }
    // The same name in another function is another file, whether beside it or inside it.
    assert!(
        lines("fn a() { executable(&tool, A); }\nfn b() { fs::write(&tool, B); }\n").is_empty()
    );
    assert!(
        lines("fn a() {\n    executable(&tool, A);\n    fn b() { fs::write(&tool, B); }\n}\n")
            .is_empty()
    );
}
