//! Backlog 0935: the signed-in question and the one asked without signing in are one rule, and until 26 December 2026
//! their findings had one title, and so one review fingerprint.

use super::super::fake_app::*;

#[test]
fn the_signed_in_finding_and_the_anonymous_one_have_a_title_each() {
    let o = run_against(
        Flaws {
            private_cors_echoes: true,
            ..Default::default()
        },
        &users(),
    );
    let signed_in = o
        .findings
        .iter()
        .find(|f| f.rule_id == "probe.cors-any-origin")
        .expect("found on the signed-in page");
    // The same answer from the health path, as the anonymous question judges it.
    let anonymous = crate::probes::reflected_origin(&crate::probes::ProbeResponse {
        id: "cors".to_owned(),
        status: 200,
        headers: vec![
            (
                "access-control-allow-origin".to_owned(),
                crate::probes::STRANGER.to_owned(),
            ),
            (
                "access-control-allow-credentials".to_owned(),
                "true".to_owned(),
            ),
        ],
        body: String::new(),
    })
    .expect("the anonymous question finds an echoed origin");
    crate::test_support::one_verdict_each(&[&anonymous, signed_in], 2);
    assert_eq!(
        signed_in.title,
        format!("{}: on a signed-in user's pages", anonymous.title)
    );
}
