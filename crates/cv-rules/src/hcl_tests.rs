//! Terraform's language, read as far as it is written out (backlog 1039). The reader was compared with HashiCorp's own
//! parser on 694 files (ADR-157); these hold what that comparison held, and what no real file showed.

use crate::hcl::{Body, Item, Member, Value, json_in, parse};

fn read(text: &str) -> Body {
    parse(text).unwrap_or_else(|why| panic!("{why}\n{text}"))
}

/// The value of `a` in a file that sets nothing else.
fn value(written: &str) -> Value {
    let body = read(&format!("a = {written}\nafter = 1\n"));
    assert_eq!(
        body.attributes.len(),
        2,
        "what follows is still read: {written}"
    );
    body.attributes[0].value.clone()
}

fn text(written: &str) -> Value {
    Value::Text(written.to_owned())
}

#[test]
fn blocks_settings_and_their_lines() {
    let body = read(
        "\u{feff}# first\nresource \"aws_x\" \"y\" { // here\r\n  a = 1 /* so */\r\n\n  inner {\n    b = true\n  }\n}\n\
         variable name_only {}\nlocals { c = null }\nd = 2",
    );
    let resource = &body.blocks[0];
    assert_eq!((resource.kind.as_str(), resource.line), ("resource", 2));
    assert_eq!(resource.labels, ["aws_x", "y"]);
    assert_eq!(resource.body.attribute("a").unwrap().line, 3);
    assert_eq!(resource.body.blocks[0].line, 5);
    assert_eq!(
        resource.body.blocks[0].body.attributes[0].value,
        Value::Bool(true)
    );
    assert_eq!(body.blocks[1].labels, ["name_only"]);
    assert_eq!(body.blocks[2].body.attributes[0].value, Value::Null);
    assert_eq!(body.attribute("d").unwrap().line, 11);
}

#[test]
fn what_is_written_out_is_read() {
    assert_eq!(value("\"root\""), text("root"));
    assert_eq!(value("(\"root\")"), text("root"));
    assert_eq!(value("\"a\\tb\\\"c\\u0030\""), text("a\tb\"c0"));
    // `$${` is how a text says `${` itself.
    assert_eq!(value("\"$${x} %%{y}\""), text("${x} %{y}"));
    assert_eq!(value("1000"), Value::Number("1000".to_owned()));
    let Value::List(items) = value("[1,\n # one\n \"b\",\n]") else {
        panic!()
    };
    assert_eq!(items.iter().map(|i| i.line).collect::<Vec<_>>(), [1, 3]);
    let Value::Object(members) = value("{\n b = 1, \"c\" : 2\n (\"d\") = 3\n}") else {
        panic!()
    };
    let names: Vec<_> = members.iter().map(|m| (m.key.as_deref(), m.line)).collect();
    assert_eq!(names, [(Some("b"), 2), (Some("c"), 2), (Some("d"), 3)]);
    assert!(
        matches!(value("jsonencode([1])"), Value::Call { name, args } if name == "jsonencode" && args.len() == 1)
    );
}

#[test]
fn what_terraform_works_out_is_never_taken_for_written_out() {
    for written in [
        "var.user",
        "1.5",
        "1e3",
        "-1",
        "\"root\" == var.x ? \"app\" : \"root\"",
        "true ? \"app\" : \"root\"",
        "[\"app\"][0]",
        "{ a = \"app\" }.a",
        "[for u in [\"app\"] : u]",
        "{ for k, v in var.x : k => v }",
        "\"${var.user}\"",
        "\"app${\"}\"}\"",
        "\"%{ if var.x }root%{ endif }\"",
        "\"a\\qb\"",
        "<<EOF\napp\nEOF",
        "provider::aws::arn_parse(\"x\")",
        "upper(\"app\")",
    ] {
        let read = value(written);
        assert!(
            !matches!(read, Value::Text(_) | Value::Number(_)),
            "{written}: {read:?}"
        );
        assert!(
            read.written().contains('$'),
            "{written}: {}",
            read.written()
        );
    }
}

#[test]
fn a_name_that_terraform_works_out_is_no_name() {
    for written in [
        "{ (var.key) = 1 }",
        "{ \"${var.key}\" = 1 }",
        "{ var.key = 1 }",
        "{ m[\"=\"].b = 1 }",
    ] {
        let Value::Object(members) = value(written) else {
            panic!("{written}")
        };
        assert!(
            matches!(members.as_slice(), [Member { key: None, .. }]),
            "{written}: {members:?}"
        );
    }
}

#[test]
fn a_text_over_several_lines_ends_at_its_word() {
    let body = read("a = f(<<-EOT\n  one \"\n  EOT not yet\n  ${x}\n  EOT\n)\nb = 1\n");
    let Value::Call { args, .. } = &body.attributes[0].value else {
        panic!()
    };
    let [
        Item {
            value: Value::Heredoc { text, line },
            ..
        },
    ] = args.as_slice()
    else {
        panic!("{args:?}")
    };
    assert_eq!(
        (text.as_str(), *line),
        ("  one \"\n  EOT not yet\n  ${x}\n", 2)
    );
    assert_eq!(body.attributes[1].line, 7);
}

#[test]
fn json_in_a_text_is_read_with_the_lines_it_is_on() {
    let body = read(
        "a = <<EOF\n[\n  {\"user\": \"a\\/b\", \"cpu\": ${var.cpu},\n   \"env\": null}\n]\nEOF\n",
    );
    let Some(Value::List(items)) = json_in(&body.attributes[0].value, 1) else {
        panic!()
    };
    let Value::Object(members) = &items[0].value else {
        panic!()
    };
    assert_eq!((items[0].line, members[0].line, members[2].line), (3, 3, 4));
    assert_eq!(members[0].value, text("a/b"));
    assert!(matches!(members[1].value, Value::Unread(_)));

    let quoted = json_in(&text("[\n{\"user\": \"root\"}]"), 7).unwrap();
    assert!(
        matches!(quoted, Value::List(items) if items[0].line == 7),
        "a quoted text is on one line"
    );

    for (what, not_one_value) in [
        (
            "a loop writes what it likes",
            "[%{ for x in y }{},%{ endfor }]",
        ),
        ("two values", "[] []"),
        ("no end", "[{]"),
        ("nothing", ""),
    ] {
        assert_eq!(json_in(&text(not_one_value), 1), None, "{what}");
    }
}

#[test]
fn a_file_that_cannot_be_read_says_where() {
    for (written, why) in [
        ("a = 1\nb = \"x\n", "line 3: a quoted text is never closed"),
        ("resource \"a\" \"b\" {\n", "line 2: a `{` is never closed"),
        ("a = [1, 2\n", "line 2: cv expected `,` or `]`"),
        ("a =\n", "line 1: a value is missing"),
        ("a = <<EOF\nx\n", "line 3: `<<EOF` is never closed"),
        ("a = (b]\n", "line 1: cv expected `,` or `)`"),
        (
            "a \"${b}\" {}\n",
            "line 1: a block's label is not plain text",
        ),
        (
            "}\n",
            "line 1: cv expected the name of a setting or a block",
        ),
        ("a b\n", "line 1: cv expected `=` or `{`"),
        ("a = { b }\n", "line 1: cv expected `=` or `:` after a name"),
    ] {
        assert_eq!(parse(written).unwrap_err(), why, "{written}");
    }
}

/// A file made to go deep is refused, and does not end `cv`.
#[test]
fn a_file_that_goes_too_deep_is_refused() {
    for (open, close) in [
        ("[", "]"),
        ("(", ")"),
        ("{ a = ", "}"),
        ("f(", ")"),
        ("\"${", "}\""),
    ] {
        let text = format!("a = {}1{}\n", open.repeat(50_000), close.repeat(50_000));
        let why = parse(&text).unwrap_err();
        assert!(why.contains("deeper than cv reads"), "{open}: {why}");
    }
    let blocks = format!("{}{}", "a {\n".repeat(50_000), "}\n".repeat(50_000));
    assert!(parse(&blocks).unwrap_err().contains("deeper than cv reads"));
    // The setup: a file that goes as deep as people write is read.
    assert!(parse(&format!("a = {}1{}\n", "[".repeat(20), "]".repeat(20))).is_ok());
}

/// Cut short anywhere, a file is read or refused, and never ends `cv`.
#[test]
fn a_file_cut_short_anywhere_is_read_or_refused() {
    let whole = "r \"é\" \"y\" {\n  a = jsonencode([{ (\"n\") : \"${f(\"}\")}é\", b = <<-E\n x\n E\n }])\n  /* c */ # é\n}\n";
    assert!(parse(whole).is_ok());
    let mut refused = 0;
    for (at, _) in whole.char_indices() {
        refused += usize::from(parse(&whole[..at]).is_err());
        let _ = parse(&whole[at..]);
        let _ = json_in(&text(&whole[at..]), 1);
    }
    assert!(refused > 40, "{refused}");
}

/// A name with a bracket after it that the file ends inside (backlog 0883): `cv` went one letter past the end, and ended.
#[test]
fn a_name_whose_bracket_the_file_ends_in_is_said_to_be_open() {
    for text in ["a = { b(", "a = { b[", "a = { b.c[\"d\"", "a = { b(c, d"] {
        let why = parse(text).unwrap_err();
        assert!(!why.is_empty(), "{text}");
    }
    let why = parse("a = { b(").unwrap_err();
    assert!(why.contains("a bracket is never closed"), "{why}");
    // The setup: closed, the same name is gone past, and what follows is read.
    assert!(parse("a = { b(c) = 1 }\n").is_ok());
}
