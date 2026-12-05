//! V10.5.3: an app that answers the sign-in's return with a server error while the provider's details name another
//! issuer has crashed, not refused, so nothing is credited and the reason is said (ADR-021; backlog 0744).

use super::*;

#[test]
fn a_crash_on_the_sign_ins_return_is_not_assessed_never_credited_as_a_refusal() {
    let h = harness(App::Crashes);
    let out = asked(&h, Outcome::default());
    assert!(
        !credited(&out),
        "a crash was credited as a refusal: {out:?}"
    );
    assert!(!found(&out), "{out:?}");
    let why = said(&out);
    assert!(
        why.iter()
            .any(|w| w.contains("server error (500)") && w.contains("not a refusal")),
        "{why:?}"
    );
    // The wrong copy started and was removed, and the provider was put right; no control copy was needed.
    let state = h.state.borrow();
    assert_eq!((state.starts, state.removed), (1, 1));
    assert_eq!(state.mode, idp::NORMAL);
}

#[test]
fn the_same_app_with_the_details_right_signs_in_so_the_setup_is_sound() {
    // The fake app crashes only on wrong details: with them right, the ordinary sign-in works.
    let h = harness(App::Crashes);
    h.state.borrow_mut().running = Some(false);
    let mut http = Way(&h);
    assert_eq!(
        sign_in(&mut http, &section(), idp::NORMAL, "right").ok(),
        Some(true)
    );
}
