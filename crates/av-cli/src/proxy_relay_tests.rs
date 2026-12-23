//! The relay holds no more of a line than `av` reads (23 December 2026), and passes on every byte all the same. A
//! line with no end was held until memory ran out.

use super::*;
use av_record::passthrough::MAX_LINE;

/// What the relay handed to `seen`: each whole line's length, or how long a line too long to read was.
fn relayed(input: &[u8]) -> (Vec<u8>, Vec<Result<Vec<u8>, usize>>) {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    relay(input, &mut out, |line| {
        seen.push(match line {
            Line::Whole(line) => Ok(line.to_vec()),
            Line::TooLong(bytes) => Err(bytes),
        });
    });
    (out, seen)
}

#[test]
fn every_byte_goes_on_and_each_line_is_seen_without_its_end() {
    let input = b"one\ntwo\n\nlast with no end";
    let (out, seen) = relayed(input);
    assert_eq!(out, input);
    assert_eq!(
        seen,
        [
            Ok(b"one".to_vec()),
            Ok(b"two".to_vec()),
            Ok(Vec::new()),
            Ok(b"last with no end".to_vec())
        ]
    );
}

#[test]
fn a_line_too_long_to_read_goes_on_whole_and_is_seen_only_by_its_length() {
    let mut input = b"before\n".to_vec();
    let long = MAX_LINE + 4096;
    input.extend(std::iter::repeat_n(b'x', long));
    input.extend_from_slice(b"\nafter\n");
    let (out, seen) = relayed(&input);
    assert_eq!(out.len(), input.len());
    assert!(out == input, "the bytes were changed");
    assert_eq!(
        seen,
        [Ok(b"before".to_vec()), Err(long + 1), Ok(b"after".to_vec())]
    );
}

#[test]
fn a_line_of_exactly_the_most_is_still_read_and_one_with_no_end_is_said_at_the_end() {
    let mut input = vec![b'y'; MAX_LINE];
    input.push(b'\n');
    let (out, seen) = relayed(&input);
    assert_eq!(out.len(), input.len());
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].as_ref().map(Vec::len), Ok(MAX_LINE));

    // No line end ever comes: what arrived goes on, and is said once the input ends.
    let endless = vec![b'z'; MAX_LINE * 2];
    let (out, seen) = relayed(&endless);
    assert_eq!(out.len(), endless.len());
    assert_eq!(seen, [Err(endless.len())]);
}

#[test]
fn a_call_is_one_call_in_the_closing_count_though_it_has_two_lines() {
    // Nowhere to write: each line counts as unwritten, and a call asked and answered is still one call.
    let mut record = Record::new(None);
    let call = Call {
        tool: "read_file".to_owned(),
        args_sha256: String::new(),
        args_bytes: 0,
        summary: String::new(),
    };
    assert_eq!(record.not_written(), None);
    record.ask("1".to_owned(), call.clone());
    let (number, kept) = record
        .waiting
        .remove("1")
        .expect("the call is kept until answered");
    record.write(number, &kept, Some(Answer::Ok));
    assert_eq!(record.unwritten, 2, "the setup: two lines were not written");
    assert_eq!(record.not_written().as_deref(), Some("1 call was"));
    record.ask("2".to_owned(), call);
    assert_eq!(record.not_written().as_deref(), Some("2 calls were"));
}

#[test]
fn no_more_calls_are_kept_waiting_than_the_most() {
    let mut record = Record::new(None);
    let call = Call {
        tool: "t".to_owned(),
        args_sha256: String::new(),
        args_bytes: 0,
        summary: String::new(),
    };
    for id in 0..passthrough::MOST_WAITING + 50 {
        record.ask(id.to_string(), call.clone());
    }
    assert_eq!(record.waiting.len(), passthrough::MOST_WAITING);
    // Each was still written down as asked (here, counted as it could not be).
    assert_eq!(record.asked as usize, passthrough::MOST_WAITING + 50);
}
