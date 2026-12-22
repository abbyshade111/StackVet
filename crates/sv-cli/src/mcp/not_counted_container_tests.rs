//! In the container, a sealed review not counted for want of a list of trusted keys says once why and how to connect
//! with `--keys`, in place of advice that cannot help there (backlog 0831).

use super::check_text::not_counted_here;
use sv_check::seal::Unrecorded;

fn unchecked_line() -> String {
    format!(
        "`ast.sql-built-by-hand` in src/db.py: {}, so here it counts only as a proposal",
        Unrecorded::NoTrustedList.why()
    )
}

fn other_line() -> String {
    "`semgrep.x` in src/a.py: not looked for this time (outside tools left out with --no-tools)"
        .to_owned()
}

#[test]
fn in_the_container_the_reason_is_said_once_with_how_to_connect_with_keys() {
    let (top, lines) = not_counted_here(true, &[unchecked_line(), other_line(), unchecked_line()]);
    let top = top.expect("a line before the entries");
    assert!(top.contains("without `--keys`"), "{top}");
    assert!(top.contains("--keys \"$HOME/.config/stackvet\""), "{top}");
    assert!(top.contains("your own `sv report` counts them"), "{top}");
    assert_eq!(lines.len(), 3);
    for line in [&lines[0], &lines[2]] {
        assert!(
            !line.contains("run `sv review` once on this computer"),
            "{line}"
        );
        assert!(!line.contains("SV_TRUSTED_SEALS"), "{line}");
        assert!(line.contains("is said above"), "{line}");
        assert!(line.starts_with("`ast.sql-built-by-hand`"), "{line}");
        assert!(
            line.ends_with("so here it counts only as a proposal"),
            "{line}"
        );
    }
    assert_eq!(lines[1], other_line());
}

#[test]
fn outside_the_container_or_with_nothing_unchecked_the_lines_stand() {
    let lines = vec![unchecked_line(), other_line()];
    assert_eq!(not_counted_here(false, &lines), (None, lines.clone()));
    let others = vec![other_line()];
    assert_eq!(not_counted_here(true, &others), (None, others.clone()));
}

#[test]
fn the_reason_still_reads_as_it_did_where_the_advice_fits() {
    let why = Unrecorded::NoTrustedList.why();
    assert!(why.starts_with("it is signed, but this computer has no list of trusted keys to check the signature against, and a made-up one would look the same. To count it, run `sv review` once on this computer, or set SV_TRUSTED_SEALS"), "{why}");
}

#[test]
fn the_advice_names_the_variable_that_holds_the_list() {
    assert!(
        sv_check::seal::UNCHECKED_SIGNATURE_ADVICE.contains(sv_check::signed::TRUSTED_VARIABLE)
    );
}
