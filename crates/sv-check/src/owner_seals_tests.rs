//! What AgentVet is told of each seal in a manifest (backlog 0979): which entries are listed, whose each is given as,
//! and whether its seal holds.

use super::*;
use crate::seal::{App, AppKey, Key, as_strs};
use sv_manifest::LeftOut;

fn key() -> AppKey {
    Key::random()
        .unwrap()
        .for_app(&App::named_for_tests("bookings"))
}

fn parsed(entries: &str) -> Manifest {
    let text = format!(
        "manifest-version = 1\n[app]\nname = \"R\"\n[stack]\nlanguages = [\"python\"]\n[stack.run]\nstart = \"x\"\n{entries}"
    );
    Manifest::parse(&text, std::path::Path::new("stackvet.toml")).unwrap()
}

/// What `every` says of one folder left out, given as `by`'s, with the seal `seal` makes for it.
fn left_out(
    checker: &Checker,
    by: &str,
    seal: &dyn Fn(&LeftOut) -> Option<String>,
) -> Vec<OnEntry> {
    let mut entry = LeftOut {
        folder: "old".to_owned(),
        why: "not ours".to_owned(),
        by: Some(by.to_owned()),
        on: Some("2026-12-30".to_owned()),
        seal: None,
    };
    entry.seal = seal(&entry);
    let mut m = parsed("");
    m.left_out.push(entry);
    every(&m, checker)
}

#[test]
fn a_seal_is_listed_with_whose_it_is_and_whether_it_holds() {
    let key = key();
    let checker = Checker::key(key.clone());
    let good = |e: &LeftOut| Some(key.seal(&as_strs(&seal::left_out_fields(e))));
    let another = |_: &LeftOut| Some(key.seal(&["another entry"]));
    let none = |_: &LeftOut| None;

    let on = left_out(&checker, " owner ", &good);
    assert!(matches!(&on[..], [e] if e.by_owner && e.holds), "{on:?}");
    assert_eq!(on[0].fields[..2], ["left-out", "old"]);
    // A seal made for another entry, copied onto this one, is listed and does not hold.
    let on = left_out(&checker, "owner", &another);
    assert!(
        matches!(&on[..], [e] if e.by_owner && !e.holds && !e.seal.is_empty()),
        "{on:?}"
    );
    // Given as the owner's with no seal: listed as one that does not hold, never passed over.
    let on = left_out(&checker, "owner", &none);
    assert!(
        matches!(&on[..], [e] if e.by_owner && !e.holds && e.seal.is_empty()),
        "{on:?}"
    );
    // The tool's own entry is listed when it carries a seal, as not the owner's, and has nothing to say without one.
    let on = left_out(&checker, "ai", &good);
    assert!(matches!(&on[..], [e] if !e.by_owner && e.holds), "{on:?}");
    assert!(left_out(&checker, "ai", &none).is_empty());
}

#[test]
fn every_kind_of_entry_sv_review_seals_is_listed() {
    let who = "by = \"owner\"\non = \"2026-12-30\"";
    let m = parsed(&format!(
        "[[finding-review]]\nrule = \"r\"\nfile = \"f\"\nfingerprint = \"p\"\nverdict = \"false-alarm\"\n{who}\n\
         [[left-out]]\nfolder = \"old\"\n{who}\n\
         [design.\"V6.1.1\"]\nanswer = \"yes\"\n{who}\n[design.\"V6.1.1\".confirmed]\n{who}\n\
         [checked-by-hand.\"V6.1.2\"]\nresult = \"pass\"\n{who}\n[checked-by-hand.\"V6.1.2\".confirmed]\n{who}\n\
         [[checklist-done]]\nkey = \"k\"\nwhat = \"w\"\n{who}\n\
         [scope-review]\naudience = \"public\"\n{who}\n\
         [capabilities-review]\nanswers = {{ }}\n{who}\n\
         [policy-review]\nfix-within-days = {{ }}\n{who}\n\
         [public-review]\npages = []\n{who}\n\
         [account-changes-review]\nnot-offered = []\n{who}\n"
    ));
    let on = every(&m, &Checker::no_key());
    let kinds: Vec<&str> = on.iter().map(|e| e.fields[0].as_str()).collect();
    assert_eq!(
        kinds,
        [
            "finding-review",
            "left-out",
            "design-answer",
            "confirmed",
            "checked-by-hand-result",
            "confirmed",
            "checklist-done",
            "scope-review",
            "capabilities-review",
            "policy-review",
            "public-review",
            "account-changes-review",
        ]
    );
    assert!(on.iter().all(|e| e.by_owner && !e.holds), "{on:?}");
}
