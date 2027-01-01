use super::*;

/// The strings and names of `text`, a string in quotes and one whose text is not known as `?`.
fn said(text: &str, lang: Lang) -> String {
    words(text, lang)
        .unwrap()
        .iter()
        .map(|t| match t.kind {
            Kind::Text => format!("'{}'", t.text),
            Kind::Unclear => "?".to_owned(),
            _ => t.text.clone(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn a_comment_holds_no_words_in_any_of_the_languages() {
    use Lang::{JavaScript, Php, Python, Ruby};
    for (text, lang) in [
        ("// gone\n/* gone\ngone */ a", JavaScript),
        ("#!/usr/bin/env node\na // gone", JavaScript),
        ("<b>gone</b><?php # gone\n// gone\n/* gone */ a", Php),
        ("# gone\na # gone", Python),
        ("=begin\ngone\n=end gone\na # gone", Ruby),
        ("a\n__END__\ngone", Ruby),
    ] {
        assert_eq!(said(text, lang), "a", "{text}");
    }
}

#[test]
fn a_comments_mark_inside_a_string_is_no_comment() {
    use Lang::{JavaScript, Php, Python, Ruby};
    for (text, lang, is) in [
        ("'https://a.test' b", JavaScript, "'https://a.test' b"),
        ("<?php 'a # b' c", Php, "'a # b' c"),
        ("'a # b' c", Python, "'a # b' c"),
        ("'''a\n# b''' c", Python, "'a\n# b' c"),
        ("'a # b' c", Ruby, "'a # b' c"),
        ("a = /\"#/ ; b", Ruby, "a = ? ; b"),
        ("a = /['\"/]/; b", JavaScript, "a = ? ; b"),
        ("a = b / 2 / c", JavaScript, "a = b / 2 / c"),
    ] {
        assert_eq!(said(text, lang), is, "{text}");
    }
}

#[test]
fn a_string_with_something_put_in_it_or_escaped_is_not_known() {
    use Lang::{JavaScript, Php, Python, Ruby};
    for (text, lang) in [
        ("`a${b(\"`\")}` c", JavaScript),
        ("'a\\'b' c", JavaScript),
        ("<?php \"a $b\" c", Php),
        ("f'a{b}' c", Python),
        ("\"a#{ENV[\"B\"]}\" c", Ruby),
        ("`hostname` c", Ruby),
    ] {
        assert_eq!(said(text, lang), "? c", "{text}");
    }
}

#[test]
fn what_cannot_be_followed_is_an_error_for_the_file() {
    use Lang::{JavaScript, Php, Python, Ruby};
    for (text, lang) in [
        ("'a", JavaScript),
        ("/* a", JavaScript),
        ("a = 'b\nc'", Python),
        ("a = <<~TEXT\nb\nTEXT", Ruby),
        ("=begin\na", Ruby),
        ("<?php a(<<<TEXT\nb\nTEXT);", Php),
        ("no program", Php),
    ] {
        assert!(words(text, lang).is_err(), "{text}");
    }
}

#[test]
fn each_word_knows_its_line_and_how_far_in_it_begins() {
    let all = words("a\n  '''b\nc''' d\n\te", Lang::Python).unwrap();
    let at: Vec<_> = all.iter().map(|t| (t.line, t.indent, t.first)).collect();
    assert_eq!(
        at,
        [(1, 0, true), (2, 2, true), (3, 2, false), (4, 8, true)]
    );
}

#[test]
fn a_bracket_is_matched_to_its_own() {
    let all = words("a(b, [c], ')') d", Lang::Python).unwrap();
    let end = close(&all, 1).unwrap();
    assert!(all[end + 1].is("d"));
    let c = all.iter().position(|t| t.is("c")).unwrap();
    assert!(all[opened(&all, c).unwrap()].is("["));
    assert_eq!(opened(&all, end + 1), None);
}

/// Asked of a place past the file's end, the answer is no (backlog 0883): it stopped `cv`.
#[test]
fn nothing_stands_before_or_at_a_place_past_the_end() {
    let all = words("a => b", Lang::Php).err();
    assert!(all.is_some(), "the setup: PHP needs its opening tag");
    let all = words("<?php a => b", Lang::Php).unwrap();
    assert_eq!(all.len(), 3);
    assert!(after(&all, 3, &["=>", "b"]) && is(&all, 2, "b"));
    assert!(!after(&all, 4, &["b"]) && !after(&all, 9, &[]) && !is(&all, 3, "b"));
    assert!(!after(&all, 1, &["a", "=>"]));
}
