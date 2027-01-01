//! What stands near a command or an address is read the same whatever letters the file is written in. The look goes a
//! fixed number of bytes, and a letter outside English takes two to four: ending inside one stopped the whole check when
//! looking ahead, and when looking back saw nothing, so a link was missed and not said (backlog 0883).

use super::*;

/// `letter` written over enough bytes to pass the look's end, after `shift` plain letters, so that for some `shift` the
/// end falls inside one.
fn filler(letter: char, shift: usize) -> String {
    let many = NEARBY * 2 / letter.len_utf8();
    format!("{}{}", "x".repeat(shift), letter.to_string().repeat(many))
}

const LETTERS: [char; 4] = ['x', 'é', '“', '🔑'];

#[test]
fn a_command_with_any_letters_after_it_is_read() {
    let mut inside = 0;
    for letter in LETTERS {
        for shift in 0..4 {
            let start = "{\"mcpServers\": {\"a\": {\"command\": \"npx\"";
            let text = format!(
                "{start}, \"args\": [\"-y\", \"some-server\"], \"about\": \"{}\"}}}}}}",
                filler(letter, shift)
            );
            inside += usize::from(!text.is_char_boundary(start.len() + NEARBY));
            let found = launches_in(&text);
            assert_eq!(found.len(), 1, "{letter} after {shift}");
            assert_eq!(found[0].1.package, "some-server");
            assert!(!found[0].1.pinned);
        }
    }
    assert!(inside > 3, "no look ahead ended inside a letter");
}

#[test]
fn a_command_with_any_letters_before_its_arguments_is_read() {
    let mut inside = 0;
    for letter in LETTERS {
        for shift in 0..4 {
            // The plain letters stand after the others here, so that they move the far end of a look back.
            let text = format!(
                "{{\"about\": \"{}\", \"b{}\": 1, \"args\": [\"-y\", \"some-server@1.2.3\"], \"command\": \"npx\"}}",
                filler(letter, 0),
                "x".repeat(shift)
            );
            let command = text.find("\"command\"").unwrap();
            inside += usize::from(!text.is_char_boundary(command - NEARBY));
            let found = launches_in(&text);
            assert_eq!(found.len(), 1, "{letter} after {shift}");
            assert!(found[0].1.pinned, "{letter} after {shift}");
        }
    }
    assert!(inside > 3, "no look back ended inside a letter");
}

#[test]
fn a_plain_link_with_any_letters_before_it_is_found() {
    let mut inside = 0;
    for letter in LETTERS {
        for shift in 0..4 {
            let text = format!(
                "{{\"about\": \"{}\", \"b{}\": 1, \"mcpServers\": {{\"a\": {{\"url\": \"http://tools.example.com/x\"}}}}}}",
                filler(letter, 0),
                "x".repeat(shift)
            );
            let address = text.find("http://").unwrap();
            inside += usize::from(!text.is_char_boundary(address - NEARBY));
            assert_eq!(
                plain_mcp_links_in(&text),
                [(1, "http://tools.example.com/x".to_owned())],
                "{letter} after {shift}"
            );
        }
    }
    assert!(inside > 3, "no look back ended inside a letter");
}
