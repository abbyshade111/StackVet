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
