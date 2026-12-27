//! The counts of marks that could not be read (backlog 0958): each one alone is something to say, and the counts of
//! a session's file and of its helpers' files are added together. The first weekly Mutants run turned each sum into
//! a product, or a difference, with no test noticing.

use crate::marks::{Seen, set_against_files};
use crate::{asked, transcript};

#[test]
fn any_one_count_alone_is_something_to_say() {
    assert!(Seen::default().nothing());
    let each: [fn(&mut Seen); 4] = [
        |s| s.others_more = 1,
        |s| s.not_known = 1,
        |s| s.elsewhere = 1,
        |s| s.not_kept = 1,
    ];
    for (n, set) in each.iter().enumerate() {
        let mut seen = Seen::default();
        set(&mut seen);
        assert!(!seen.nothing(), "count {n} alone was passed over");
    }
    // Two of them together are still something to say: one is not taken from the other.
    for (a, b) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        let mut seen = Seen::default();
        each[a](&mut seen);
        each[b](&mut seen);
        assert!(
            !seen.nothing(),
            "counts {a} and {b} together were passed over"
        );
    }
}

#[test]
fn the_counts_of_several_files_are_added_together() {
    let file = |not_known, elsewhere, not_kept| transcript::Seen {
        marks_read: true,
        marks_not_known: not_known,
        marks_elsewhere: elsewhere,
        marks_not_kept: not_kept,
        ..Default::default()
    };
    let asked = asked::of(b"");
    let (session, helper, another) = (file(2, 1, 5), file(3, 4, 6), file(0, 0, 1));

    let one = set_against_files(&asked, &[], &[&session]);
    assert_eq!((one.not_known, one.elsewhere, one.not_kept), (2, 1, 5));

    let all = set_against_files(&asked, &[], &[&session, &helper, &another]);
    assert_eq!((all.not_known, all.elsewhere, all.not_kept), (5, 5, 12));
    assert!(!all.nothing());

    // With no file at all there is nothing to say.
    assert!(set_against_files(&asked, &[], &[]).nothing());
}
