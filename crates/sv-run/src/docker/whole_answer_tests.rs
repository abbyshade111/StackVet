//! Only the answers `sv weaken` lays side by side are kept whole (backlog 1089, ADR-192).

use super::*;
use sv_check::probes::{KEPT_WHOLE_CHARS, WHOLE_ID};

#[test]
fn an_answer_is_kept_whole_only_for_a_question_that_asks_it() {
    let below = "the record, far below the menu";
    let raw = format!("HTTP/1.1 200 OK\r\n\r\n{}{below}", "m".repeat(KEPT_CHARS));
    let kept = |id: &str, raw: &str| parse_response(id, raw).expect("an answer").body;
    assert!(kept(&format!("{WHOLE_ID}weaken:1"), &raw).ends_with(below));
    assert!(!kept("weaken:1", &raw).contains(below));
    let endless = format!(
        "HTTP/1.1 200 OK\r\n\r\n{}",
        "m".repeat(KEPT_WHOLE_CHARS + 9)
    );
    assert_eq!(
        kept(&format!("{WHOLE_ID}weaken:1"), &endless).len(),
        KEPT_WHOLE_CHARS
    );
}
