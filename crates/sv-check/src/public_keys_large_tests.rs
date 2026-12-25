//! Backlog 0876: a file over 2 MB is read a piece at a time, so a secret under a public name in one is found, once,
//! at its own line. Until 25 December 2026 such a file was passed over without a word.

use super::*;
use crate::test_support::scratch;

const NAME: &str = "NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY";
/// Eight bytes, so a line count is a byte count divided by eight.
const LINE: &str = "y = 22;\n";

fn found(text: &str) -> Vec<(usize, String)> {
    assert!(
        text.len() as u64 > sv_scan::files::MAX_FILE_BYTES,
        "the setup: the file is over the size read whole"
    );
    let dir = scratch("");
    std::fs::create_dir_all(dir.join("public")).unwrap();
    std::fs::write(dir.join("public/config.js"), text).unwrap();
    let mut report = ConfigReport::default();
    check(&Listing::of(&dir), &mut report);
    assert!(report.passed.is_empty(), "this check never credits");
    report
        .findings
        .into_iter()
        .map(|f| (f.location.line, f.description))
        .collect()
}

fn with_name_after(lines: usize, then: usize) -> String {
    let mut text = LINE.repeat(lines);
    text.push_str(&format!("const key = process.env.{NAME};\n"));
    text.push_str(&LINE.repeat(then));
    text
}

#[test]
fn a_name_deep_in_a_large_file_is_found_at_its_line() {
    let found = found(&with_name_after(300_000, 20_000));
    let [(line, description)] = found.as_slice() else {
        panic!("one finding: {found:?}");
    };
    assert_eq!(*line, 300_001);
    assert!(description.contains(NAME), "{description}");
}

#[test]
fn a_name_that_lies_across_the_end_of_a_piece_is_found_once() {
    // A piece is 1 MB. With 131,071 lines of eight bytes before it, the name's line starts eight bytes short of
    // 1 MB and the name itself runs past it; the same at 2 MB.
    for lines in [131_071, 262_143] {
        let found = found(&with_name_after(lines, 300_000 - lines));
        let lines_found: Vec<usize> = found.iter().map(|(line, _)| *line).collect();
        assert_eq!(lines_found, [lines + 1], "{found:?}");
    }
}

#[test]
fn a_name_written_twice_in_a_large_file_is_one_finding_at_the_first_place() {
    let mut text = with_name_after(10, 200_000);
    text.push_str(&with_name_after(5, 100_000));
    let found = found(&text);
    let lines_found: Vec<usize> = found.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines_found, [11], "{found:?}");
}

#[test]
fn a_large_file_with_no_such_name_draws_nothing() {
    assert!(found(&LINE.repeat(300_000)).is_empty());
}

#[test]
fn a_name_cut_short_by_the_end_of_a_piece_is_not_read_as_a_shorter_name() {
    // The setup: the name's first 24 characters say they hold a secret, and the whole name does not.
    let name = "NEXT_PUBLIC_ADMIN_SECRET_KEY_BACKUP";
    assert_eq!(
        findings_in("f", "k = process.env.NEXT_PUBLIC_ADMIN_SECRET;\n").len(),
        1
    );
    assert!(findings_in("f", &format!("k = process.env.{name};\n")).is_empty());

    // 131,066 lines of eight bytes, two spaces, and `const k = process.env.` put those 24 characters at the last
    // bytes of the first megabyte, where the first piece's text ends.
    let lead = "  const k = process.env.";
    let mut text = LINE.repeat(131_066);
    assert_eq!(text.len() + lead.len() + 24, 1024 * 1024);
    text.push_str(&format!("{lead}{name};\n"));
    text.push_str(&LINE.repeat(200_000));
    let found = found(&text);
    assert!(found.is_empty(), "{found:?}");
}
