//! What the pass-through over HTTP holds of an answer is bounded (23 December 2026): a chunk's size line with no
//! end, and an event of many lines, were held however long they grew.

use super::*;

#[test]
fn a_chunk_size_line_with_no_end_stops_the_reading_and_holds_nothing() {
    let mut reading = Reading::new(Framing::Chunked, false);
    for _ in 0..100 {
        reading.take(&[b'f'; 1024]);
    }
    assert!(reading.not_read_whole());
    assert!(
        reading.chunk_line.is_empty(),
        "{} bytes held",
        reading.chunk_line.len()
    );
    assert!(reading.json.is_empty());
    // The control: an ordinary chunked answer is read.
    let message = br#"{"jsonrpc":"2.0","id":7,"result":{"content":[],"isError":false}}"#;
    let (first, rest) = message.split_at(4);
    let body = [
        format!("{:x}\r\n", first.len()).as_bytes(),
        first,
        format!("\r\n{:x}\r\n", rest.len()).as_bytes(),
        rest,
        b"\r\n0\r\n\r\n",
    ]
    .concat();
    let mut reading = Reading::new(Framing::Chunked, false);
    reading.take(&body);
    reading.end();
    assert_eq!(reading.answers, [("7".to_owned(), Answer::Ok)]);
    assert!(!reading.not_read_whole());
}

#[test]
fn an_event_with_more_data_than_av_reads_is_passed_over_and_the_next_is_read() {
    let mut reading = Reading::new(Framing::ToTheEnd, true);
    let line = [b"data: ".as_slice(), &[b'x'; 64 * 1024], b"\n"].concat();
    for _ in 0..(passthrough::MAX_LINE / (64 * 1024) + 2) {
        reading.take(&line);
    }
    assert!(
        reading.event.len() <= passthrough::MAX_LINE,
        "{} bytes held",
        reading.event.len()
    );
    reading.take(b"\n");
    assert!(
        reading.not_read_whole(),
        "an answer may have gone by unread"
    );
    assert!(reading.answers.is_empty());
    reading.take(b"data: {\"jsonrpc\":\"2.0\",\"id\":8,\"result\":{\"content\":[]}}\n\n");
    assert_eq!(reading.answers, [("8".to_owned(), Answer::Ok)]);
}

/// An event on one line, as a picture or a file in an answer comes, that is longer than `av` reads. Its line was cut
/// at the limit and read as no answer, so the report said that the server never answered the call.
#[test]
fn an_event_on_one_line_longer_than_av_reads_is_said_to_be_unread() {
    let start = b"data: {\"jsonrpc\":\"2.0\",\"id\":8,\"result\":{\"content\":[{\"text\":\"";
    let mut reading = Reading::new(Framing::ToTheEnd, true);
    reading.take(start);
    reading.take(&vec![b'x'; passthrough::MAX_LINE]);
    reading.take(b"\"}]}}\n\n");
    assert!(reading.answers.is_empty(), "the setup: it is not read");
    assert!(reading.not_read_whole());
    // The next one is read, and a long line that is not data hides nothing.
    let mut reading = Reading::new(Framing::ToTheEnd, true);
    reading.take(b": ");
    reading.take(&vec![b'x'; passthrough::MAX_LINE]);
    reading.take(b"\ndata: {\"jsonrpc\":\"2.0\",\"id\":9,\"result\":{\"content\":[]}}\n\n");
    assert_eq!(reading.answers, [("9".to_owned(), Answer::Ok)]);
    assert!(!reading.not_read_whole());
}

#[test]
fn past_the_most_answers_the_rest_is_said_to_be_unread() {
    let one = b"data: {\"jsonrpc\":\"2.0\",\"id\":8,\"result\":{}}\n\n";
    let mut reading = Reading::new(Framing::ToTheEnd, true);
    (0..MOST_ANSWERS).for_each(|_| reading.take(one));
    assert!(reading.answers.len() == MOST_ANSWERS && !reading.not_read_whole());
    reading.take(one);
    assert!(reading.answers.len() == MOST_ANSWERS && reading.not_read_whole());
}

/// A head that comes one byte at a time, its end across every pair of reads, is the one that comes whole.
#[test]
fn a_head_is_found_however_few_bytes_come_at_a_time() {
    struct Slow<'a>(&'a [u8], usize);
    impl Read for Slow<'_> {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            let n = self.1.min(self.0.len());
            let (now, rest) = self.0.split_at(n);
            into[..n].copy_from_slice(now);
            self.0 = rest;
            Ok(n)
        }
    }
    let text = b"GET / HTTP/1.1\r\nA: b\r\n\r\nrest";
    for step in 1..=text.len() {
        for got in 0..8 {
            let (had, comes) = text.split_at(got);
            let mut from = Slow(comes, step);
            let (head, mut rest) = read_head(had.to_vec(), &mut from).unwrap();
            rest.extend_from_slice(from.0);
            assert_eq!(
                (head.first.as_slice(), head.one("a"), rest.as_slice()),
                (
                    b"GET / HTTP/1.1".as_slice(),
                    Some("b".to_owned()),
                    b"rest".as_slice()
                ),
                "{step} at a time after {got}"
            );
        }
    }
}
