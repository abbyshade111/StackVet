//! `av checkpoint` holds the typed passphrase as `sv review` does: in `Zeroizing`, so it is wiped from memory when it
//! goes out of scope, with its line ending cut off in place rather than copied (backlog 0747; ADR-043).

use super::passphrase;
use zeroize::Zeroizing;

fn typed(text: &str) -> Option<Zeroizing<String>> {
    let mut out = Vec::new();
    passphrase(&mut text.as_bytes(), &mut out).unwrap()
}

#[test]
fn the_passphrase_is_held_where_it_is_wiped_and_its_line_ending_is_cut_in_place() {
    // The type is the guard: a passphrase handed back as a plain `String` does not compile here.
    let held: Zeroizing<String> = typed("correct horse\n").expect("a passphrase was read");
    assert_eq!(held.as_str(), "correct horse");
    assert_eq!(
        typed("battery staple\r\n").as_deref().map(String::as_str),
        Some("battery staple")
    );
    // Cut in place: the buffer that read the line, newline and all, is the one handed back and wiped.
    assert!(
        held.capacity() >= "correct horse\n".len(),
        "the line was copied, not cut"
    );
}

#[test]
fn nothing_typed_is_no_passphrase() {
    assert!(typed("").is_none());
}
