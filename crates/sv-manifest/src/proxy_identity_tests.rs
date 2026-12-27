//! The two lines of stackvet.toml that say a proxy in front of the app signs people in (backlog 0823, ADR-171).

use crate::{ClaimState, Manifest, resolve};
use std::path::Path;
use sv_frameworks::Condition;

fn parse(text: &str) -> anyhow::Result<Manifest> {
    Manifest::parse(text, Path::new("stackvet.toml"))
}

const BY_PROXY: &str = "[capabilities]\nauth = true\n\n[stack.auth]\nvia = \"proxy-header\"\nheader = \"Tailscale-User-Login\"\n";

fn answer(manifest: &Manifest, condition: Condition) -> Option<bool> {
    manifest
        .claims()
        .into_iter()
        .find(|(c, _)| *c == condition)
        .and_then(|(_, said)| said)
}

#[test]
fn the_two_lines_are_read_and_say_the_app_keeps_neither() {
    let m = parse(BY_PROXY).unwrap();
    assert_eq!(m.identity_header(), Some("Tailscale-User-Login"));
    assert_eq!(answer(&m, Condition::Passwords), Some(false));
    assert_eq!(answer(&m, Condition::Sessions), Some(false));
    let (ctx, resolved) = resolve(&m, &|_| None);
    assert_eq!(ctx.get(Condition::Auth), Some(true));
    assert_eq!(ctx.get(Condition::Passwords), Some(false));
    assert_eq!(ctx.get(Condition::Sessions), Some(false));
    // Each is listed as an answer taken on the manifest's word, never as something seen.
    for condition in [Condition::Passwords, Condition::Sessions] {
        let line = resolved.iter().find(|r| r.condition == condition).unwrap();
        assert_eq!(line.claimed, Some(false));
        assert_eq!(line.state, ClaimState::Unverifiable);
    }
}

#[test]
fn code_that_keeps_one_makes_its_requirements_apply_again_and_is_a_contradiction() {
    let m = parse(BY_PROXY).unwrap();
    for (found, other) in [
        (Condition::Passwords, Condition::Sessions),
        (Condition::Sessions, Condition::Passwords),
    ] {
        let (ctx, resolved) = resolve(&m, &|c| (c == found).then_some(true));
        assert_eq!(ctx.get(found), Some(true), "{}", found.name());
        assert_eq!(ctx.get(other), Some(false), "{}", other.name());
        let line = resolved.iter().find(|r| r.condition == found).unwrap();
        assert_eq!(line.state, ClaimState::Contradicted);
        assert_eq!(line.effective, Some(true));
    }
}

#[test]
fn an_app_that_writes_neither_line_answers_both_as_it_answers_sign_in() {
    for (auth, expected) in [("true", Some(true)), ("false", Some(false))] {
        let m = parse(&format!("[capabilities]\nauth = {auth}\n")).unwrap();
        assert_eq!(m.identity_header(), None);
        // Whatever the code's signs for the two say: they are read only against the two lines.
        for signs in [None, Some(true), Some(false)] {
            let (ctx, resolved) = resolve(&m, &|c| match c {
                Condition::Passwords | Condition::Sessions => signs,
                _ => None,
            });
            for condition in [Condition::Passwords, Condition::Sessions] {
                assert_eq!(
                    ctx.get(condition),
                    expected,
                    "auth = {auth}, signs {signs:?}"
                );
                assert!(
                    resolved.iter().all(|r| r.condition != condition),
                    "no line of its own for an answer nobody gave"
                );
            }
        }
    }
    // The code showing sign-in where stackvet.toml says none switches both on with it.
    let m = parse("[capabilities]\nauth = false\n").unwrap();
    let (ctx, _) = resolve(&m, &|c| (c == Condition::Auth).then_some(true));
    assert_eq!(ctx.get(Condition::Passwords), Some(true));
    assert_eq!(ctx.get(Condition::Sessions), Some(true));
    // Sign-in unanswered leaves both unanswered, whatever the code's signs for them.
    let m = parse("").unwrap();
    let (ctx, resolved) = resolve(&m, &|c| {
        matches!(c, Condition::Passwords | Condition::Sessions).then_some(true)
    });
    assert_eq!(ctx.get(Condition::Passwords), None);
    assert_eq!(ctx.get(Condition::Sessions), None);
    assert!(
        resolved
            .iter()
            .all(|r| !matches!(r.condition, Condition::Passwords | Condition::Sessions))
    );
}

#[test]
fn lines_that_cannot_be_used_are_refused_with_what_to_write() {
    for (text, says) in [
        ("[stack.auth]\nvia = \"proxy-header\"\n", "without `header`"),
        (
            "[stack.auth]\nheader = \"Tailscale-User-Login\"\n",
            "without `via`",
        ),
        (
            "[stack.auth]\nvia = \"proxy-header\"\nheader = \"X User\"\n",
            "cannot be the name of a header",
        ),
        (
            "[stack.auth]\nvia = \"proxy-header\"\nheader = \"X-User: admin\"\n",
            "cannot be the name of a header",
        ),
        (
            "[stack.auth]\nvia = \"proxy-header\"\nheader = \"X-User\\r\\nX-Admin\"\n",
            "cannot be the name of a header",
        ),
        (
            "[stack.auth]\nvia = \"proxy-header\"\nheader = \"\"\n",
            "cannot be the name of a header",
        ),
        (
            "[stack.auth]\nvia = \"proxy-header\"\nheader = \"Cookie\"\n",
            "every request carries for another reason",
        ),
        (
            "[stack.auth]\nvia = \"proxy-header\"\nheader = \"authorization\"\n",
            "every request carries for another reason",
        ),
        (
            "[capabilities]\nauth = false\n\n[stack.auth]\nvia = \"proxy-header\"\nheader = \"X-User\"\n",
            "write `auth = true`",
        ),
    ] {
        let refused = parse(text).expect_err(text).to_string();
        assert!(refused.contains(says), "{text:?}: {refused}");
        assert!(refused.starts_with("stackvet.toml "), "{refused}");
    }
    // A way of signing in `sv` does not know is refused by name, not read as the one it knows.
    let unknown = parse("[stack.auth]\nvia = \"magic\"\nheader = \"X-User\"\n").unwrap_err();
    assert!(
        format!("{unknown:#}").contains("proxy-header"),
        "{unknown:#}"
    );
}

#[test]
fn the_lines_beside_the_list_of_ways_in_leave_it_as_it_was() {
    let m = parse(&format!("{BY_PROXY}pathways = [\"x-api-key\"]\n")).unwrap();
    assert_eq!(
        m.stack.auth.as_ref().unwrap().pathways.as_deref(),
        Some(&["x-api-key".to_owned()][..])
    );
    // And sign-in left unsaid beside the two lines is not answered for the owner.
    let m = parse("[stack.auth]\nvia = \"proxy-header\"\nheader = \"X-User\"\n").unwrap();
    let (ctx, _) = resolve(&m, &|_| None);
    assert_eq!(ctx.get(Condition::Auth), None);
    assert_eq!(ctx.get(Condition::Passwords), Some(false));
}

#[test]
fn credentials_are_not_asked_for_of_an_app_that_keeps_neither() {
    use crate::consistency;
    // The setup: an app with its own sign-in and no `credentials` among its data is told so.
    let own = parse("[capabilities]\nauth = true\n\n[data]\ncategories = []\n").unwrap();
    let (_, resolved) = resolve(&own, &|_| None);
    assert!(
        consistency::check(&own, &resolved)
            .iter()
            .any(|i| i.condition == Condition::Auth)
    );
    let by_proxy = parse(&format!("{BY_PROXY}\n[data]\ncategories = []\n")).unwrap();
    let (_, resolved) = resolve(&by_proxy, &|_| None);
    assert!(
        consistency::check(&by_proxy, &resolved)
            .iter()
            .all(|i| i.condition != Condition::Auth)
    );
    // Code that keeps a session brings the sentence back: there is a token to protect after all.
    let (_, resolved) = resolve(&by_proxy, &|c| (c == Condition::Sessions).then_some(true));
    assert!(
        consistency::check(&by_proxy, &resolved)
            .iter()
            .any(|i| i.condition == Condition::Auth)
    );
}

/// The users table of an app a proxy signs people in for, with `extra` among its lines.
fn users_by_proxy(extra: &str) -> crate::UsersSection {
    let text = format!("{BY_PROXY}\n[stack.run.users]\nprivate = [\"/notes\"]\n{extra}\n");
    parse(&text)
        .expect(&text)
        .stack
        .run
        .users
        .expect("its users table")
}

const A_FORM: &str = "{ method = \"POST\", path = \"/x\", form = { email = \"{user}\", password = \"{password}\" } }";

#[test]
fn the_users_table_is_told_the_header_a_run_signs_in_with() {
    assert_eq!(
        users_by_proxy("").identity_header.as_deref(),
        Some("Tailscale-User-Login")
    );
    // And only then: an app that signs people in itself is told of none.
    let own = parse("[capabilities]\nauth = true\n\n[stack.run.users]\nprivate = [\"/notes\"]\n")
        .unwrap();
    assert_eq!(own.stack.run.users.unwrap().identity_header, None);
}

#[test]
fn the_header_cannot_be_written_under_the_users_table() {
    // It is the two lines under `[stack.auth]` that take requirements away, with the checks made of them there.
    let text = "[capabilities]\nauth = true\n\n[stack.run.users]\nprivate = [\"/notes\"]\nidentity-header = \"X-User\"\n";
    assert!(parse(text).is_err());
}

#[test]
fn a_run_by_the_header_needs_no_sign_in_form_and_no_way_to_make_accounts() {
    assert_eq!(users_by_proxy("").problems(), Vec::<String>::new());
    // Setup: the same table with no header named is told it has no way to sign in.
    let own = parse("[capabilities]\nauth = true\n\n[stack.run.users]\nprivate = [\"/notes\"]\n")
        .unwrap();
    let problems = own.stack.run.users.unwrap().problems();
    assert!(
        problems.iter().any(|p| p.contains("`login` is not set")),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("neither `seed` nor `signup`")),
        "{problems:?}"
    );
}

#[test]
fn a_form_beside_the_header_is_two_ways_to_sign_in_and_stops_the_run() {
    for name in ["login", "signup"] {
        let problems = users_by_proxy(&format!("{name} = {A_FORM}")).problems();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with(&format!(
                "`{name}` is set, and `[stack.auth]` says a proxy's header signs people in"
            )),
            "{problems:?}"
        );
        assert!(
            problems[0].contains("take `via` and `header` out"),
            "{problems:?}"
        );
    }
}

#[test]
fn what_else_still_stops_a_run_stops_one_by_the_header_too() {
    // Nothing to ask as a signed-in user is a problem whoever signs people in.
    let text = format!("{BY_PROXY}\n[stack.run.users]\nseed = \"python seed.py\"\n");
    let problems = parse(&text).unwrap().stack.run.users.unwrap().problems();
    assert!(
        problems
            .iter()
            .any(|p| p.contains("none of `private`, `admin` or `owned`")),
        "{problems:?}"
    );
}

#[test]
fn the_settings_a_run_by_the_header_leaves_unused_are_named() {
    assert!(users_by_proxy("").unused_with_a_header().is_empty());
    let users = users_by_proxy(&format!("logout = {A_FORM}\nchange-password = {A_FORM}"));
    assert_eq!(users.unused_with_a_header(), ["logout", "change-password"]);
}

/// Backlog 0964: the pages `redirects` names and the private WebSocket are asked with the proxy's header, so
/// neither is a setting such a run leaves unused.
#[test]
fn the_redirect_pages_and_the_private_websocket_are_not_left_unused() {
    let users = users_by_proxy(&format!(
        "redirects = [\"/go\"]\nprivate-websocket = \"/live\"\nlogout = {A_FORM}"
    ));
    // The setup: both were read.
    assert_eq!(users.redirects, ["/go"]);
    assert_eq!(users.private_websocket_paths(), ["/live"]);
    assert_eq!(users.unused_with_a_header(), ["logout"]);
}
