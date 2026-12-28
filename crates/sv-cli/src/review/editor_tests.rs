//! Fixing a typo before it is signed (backlog 0992): the keys, what is drawn, and the questions that offer it.

use super::super::tests::{HEAD, LINE, Scratch, WHY, proposal, with_app};
use super::*;

const LEFT: &str = "\x1b[D";

/// What the line says once `keys` are pressed, and all that was sent to the screen.
fn typed(start: &str, keys: &str, columns: usize) -> (Ended, String) {
    let mut bytes = std::collections::VecDeque::from(keys.as_bytes().to_vec());
    let mut screen = Vec::new();
    let ended = edited(start, &mut |_| Ok(bytes.pop_front()), &mut screen, &|| {
        columns
    })
    .unwrap();
    (ended, String::from_utf8(screen).unwrap())
}

fn kept(start: &str, keys: &str) -> String {
    match typed(start, &format!("{keys}\r"), 80).0 {
        Ended::Kept(words) => words,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_typo_is_put_right_where_it_is() {
    // `padlok`, six letters and a space back from the end.
    let back = LEFT.repeat(8);
    assert_eq!(
        kept("the padlok is green", &format!("{}c", LEFT.repeat(10))),
        "the padlock is green"
    );
    assert_eq!(
        kept(
            "the padlokc is green",
            &format!("{}\x7f\x7fck", LEFT.repeat(9))
        ),
        "the padlock is green"
    );
    assert_eq!(kept("abcdefghij", &format!("{back}\x1b[3~")), "abdefghij");
}

#[test]
fn every_key_does_what_it_says() {
    for (start, keys, words) in [
        ("one two", "", "one two"),
        ("one two", "\x1b[H>", ">one two"),
        ("one two", "\x01>\x05<", ">one two<"),
        ("one two", "\x1b[1~>\x1b[4~<", ">one two<"),
        ("one two", "\x1bb>", "one >two"),
        ("one two", "\x1b[1;5D>", "one >two"),
        ("one two", "\x1b[1;3D\x1b[1;3D>\x1b[1;3C<", ">one< two"),
        ("one two", "\x17", "one"),
        ("one two", "\x15new", "new"),
        ("one two", "\x01\x1b[C\x0b", "o"),
        ("one two", "\x01\x04", "ne two"),
        // Past either end, and keys with no meaning here, change nothing.
        (
            "ab",
            "\x1b[C\x1b[C\x01\x1b[D\x7f\x1b[5~\x1b[24~\x1bOP",
            "ab",
        ),
        ("", "caf\u{e9} \u{65e5}\u{672c}\x7f", "caf\u{e9} \u{65e5}"),
        ("", "a\tb", "a b"),
    ] {
        assert_eq!(kept(start, keys), words, "{start:?} {keys:?}");
    }
}

#[test]
fn a_character_that_hides_or_turns_round_words_is_not_taken() {
    let hidden = "\u{202e}";
    assert_ne!(
        sv_report::one_line(hidden),
        hidden,
        "the setup: one the report writes out"
    );
    assert_eq!(kept("", &format!("a{hidden}b\u{9b}c")), "abc");
}

#[test]
fn the_end_of_input_and_ctrl_c_keep_nothing() {
    assert_eq!(typed("", "\x04", 80).0, Ended::Input);
    assert_eq!(typed("words", "\x03", 80).0, Ended::Interrupted);
    // The terminal gone, with words on the line: they are never taken as kept.
    assert_eq!(typed("ab", "\x04\x15", 80).0, Ended::Input);
}

/// A small screen: what the terminal shows after what it was sent, with only the sequences `drawn` uses.
fn screen(sent: &str, columns: usize) -> (Vec<String>, usize, usize) {
    let mut rows: Vec<Vec<char>> = vec![Vec::new()];
    let (mut row, mut column) = (0usize, 0usize);
    let mut chars = sent.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => column = 0,
            '\n' => {
                row += 1;
                if rows.len() == row {
                    rows.push(Vec::new());
                }
            }
            '\x1b' => {
                assert_eq!(chars.next(), Some('['));
                let mut n = String::new();
                while chars.peek().is_some_and(char::is_ascii_digit) {
                    n.push(chars.next().unwrap());
                }
                let n: usize = n.parse().unwrap_or(1);
                match chars.next() {
                    Some('A') => row = row.checked_sub(n).expect("never above the first row"),
                    Some('C') => column += n,
                    Some('J') => {
                        rows.truncate(row + 1);
                        rows[row].truncate(column);
                    }
                    other => panic!("{other:?}"),
                }
            }
            c => {
                assert!(column < columns, "the terminal would break this row itself");
                let r = &mut rows[row];
                r.resize(r.len().max(column + 1), ' ');
                r[column] = c;
                column += 1;
            }
        }
    }
    (
        rows.into_iter().map(|r| r.into_iter().collect()).collect(),
        row,
        column,
    )
}

#[test]
fn a_line_longer_than_the_screen_is_shown_whole_and_put_right_near_its_start() {
    let words = "Opened the live site in a private window and the padlok names our own domain, valid to December.";
    let fixed = words.replace("padlok", "padlock");
    let back = LEFT.repeat(words.len() - words.find("padlok").unwrap() - 5);
    for columns in [30, 40, 97, 98, 99, 100, 200] {
        let (ended, sent) = typed(words, &format!("{back}c\r"), columns);
        assert_eq!(ended, Ended::Kept(fixed.clone()));
        let (rows, row, column) = screen(&sent, columns);
        let shown: String = rows.iter().map(|r| r.get(2..).unwrap_or("")).collect();
        assert_eq!(shown, fixed, "{columns} columns: {rows:#?}");
        // What `sv` prints next starts below it.
        assert_eq!((row, column), (rows.len() - 1, 0), "{columns}");
        assert_eq!(rows.last().map(String::as_str), Some(""));
    }
}

#[test]
fn each_question_shows_the_words_there_now_and_enter_keeps_them() {
    let s = Scratch::new("editor-keeps");
    with_app(&s, &format!("{HEAD}{}", proposal(WHY)));
    let (result, out) = s.run("edit\n\nowner\n");
    result.unwrap();
    assert!(
        out.contains(LINE),
        "the setup: the finding was asked about: {out}"
    );
    assert!(out.contains(&format!("It says now: \"{WHY}\"")), "{out}");
    // What is then signed is shown before the question comes again.
    assert!(out.contains(&format!("The reason now: \"{WHY}\"")), "{out}");
    let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
    assert_eq!(m.finding_review[0].why, WHY);
    assert_eq!(m.finding_review[0].by.as_deref(), Some("owner"));
}

#[test]
fn a_name_is_signed_only_once_it_is_seen_as_typed() {
    let with = |name: &str, typed: &str| {
        let s = Scratch::new(name);
        with_app(&s, &format!("{HEAD}{}", proposal(WHY)));
        let (result, out) = s.run(typed);
        result.unwrap();
        let m = sv_manifest::Manifest::load(&s.app().join("stackvet.toml")).unwrap();
        (m.finding_review[0].by.clone().unwrap(), out)
    };
    // `onwer` once signed, at once, as a person of that name.
    let (by, out) = with("name-typo", "onwer\n");
    assert_eq!(by, "ai-tool", "{out}");
    assert!(out.contains("To be signed by \"onwer\", as typed"), "{out}");
    assert_eq!(with("name-owner", "onwer\nowner\n").0, "owner");
    assert_eq!(with("name-again", "Sma Lee\nSam Lee\nyes\n").0, "Sam Lee");
    assert_eq!(with("name-back", "Sma Lee\n\n\n").0, "ai-tool");
    assert_eq!(with("name-tool", "Sam\nai-tool\n\n").0, "ai-tool");
    assert_eq!(with("name-arrow", "Sma\x1b[D\nyes\n\n").0, "ai-tool");
}

/// An answer in `security-notes.md`, the owner's or the tool's: its words are put right, shown again, and then signed.
#[test]
fn the_words_of_a_notes_answer_can_be_put_right_before_it_is_signed() {
    for (n, (writer, word)) in [("owner", "owner"), ("AI coding tool", "mine")]
        .into_iter()
        .enumerate()
    {
        let s = Scratch::new(&format!("editor-notes-{n}"));
        with_app(&s, HEAD);
        let notes = s.app().join("security-notes.md");
        std::fs::write(
            &notes,
            format!(
                "# Security notes\n\n## V6.1.1 — Sign-in\n\n> How is sign-in protected?\n\nWritten by: {writer}\n\n\
                 Five faild sign-ins in fifteen minutes lock the account for an hour.\n\nThe owner is told by email.\n"
            ),
        )
        .unwrap();
        let right = "Five failed sign-ins in fifteen minutes lock the account for an hour.";
        let (result, out) = s.run(&format!("edit\n{right}\n\n{word}\n"));
        result.unwrap();
        assert!(
            out.contains("Line 1 of 2.") && out.contains("Line 2 of 2."),
            "{out}"
        );
        let text = std::fs::read_to_string(&notes).unwrap();
        assert!(text.contains(right) && !text.contains("faild"), "{text}");
        assert!(text.contains("The owner is told by email."), "{text}");
        let catalog = sv_check::notes::Catalog::load(&crate::notes_path()).unwrap();
        assert!(
            sv_check::notes::read_answers(&catalog, &text)
                .recorded("V6.1.1", &s.checker())
                .is_ok(),
            "{writer}: {out}"
        );
    }
}
