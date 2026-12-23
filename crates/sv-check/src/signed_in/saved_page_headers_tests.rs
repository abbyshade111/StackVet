//! A member's saved page served with headers that only hold the words a safe one has (23 December 2026). `sv` looked
//! for "sandbox" and "attachment" anywhere in the header, so each of these earned the V3.2.1 credit and hid the
//! finding. The headers are now read as a browser reads them.

use super::fake_app::*;
use super::saved_page::{Sandbox, is_attachment, sandbox_of};
use super::tests::with_page;
use super::*;

const FRAME: Option<&str> = Some("/pages/{id}/frame");

fn run(header: (&'static str, &'static str)) -> Outcome {
    let flaws = Flaws {
        pages_sandbox_in_name_only: Some(header),
        ..Default::default()
    };
    run_against(flaws, &with_page(users(), FRAME))
}

fn fetched(o: &Outcome) -> bool {
    o.steps
        .iter()
        .any(|s| s.starts_with("fetched the saved page from /pages/") && s.contains("/frame:"))
}

fn credited(o: &Outcome) -> bool {
    o.verified
        .iter()
        .any(|v| v.check_id == PAGE_RENDERED.rule_id)
}

#[test]
fn a_header_that_only_holds_the_word_is_found_and_not_credited() {
    for header in [
        // Both together let the page's script run as the app, and take the sandbox off.
        (
            "Content-Security-Policy",
            "sandbox allow-scripts allow-same-origin",
        ),
        (
            "Content-Security-Policy",
            "default-src 'self'; sandbox allow-same-origin allow-forms allow-scripts",
        ),
        // The word in another directive's value, and in a header that is not the policy's directive.
        (
            "Content-Security-Policy",
            "default-src 'self'; report-uri /csp/sandbox",
        ),
        (
            "Content-Security-Policy",
            "script-src https://sandbox.example",
        ),
        // Shown in the page, whatever the file is called.
        (
            "Content-Disposition",
            "inline; filename=\"attachment.html\"",
        ),
        (
            "Content-Disposition",
            "inline; filename=not-an-attachment.html",
        ),
    ] {
        let o = run(header);
        assert!(
            fetched(&o),
            "the setup: the saved page was fetched back: {header:?}"
        );
        assert!(
            rule_ids(&o).contains(&PAGE_RENDERED.rule_id),
            "not found: {header:?}"
        );
        assert!(!credited(&o), "credited: {header:?}");
    }
}

#[test]
fn a_header_that_does_protect_the_page_is_still_credited() {
    for header in [
        ("Content-Security-Policy", "sandbox"),
        ("Content-Security-Policy", "sandbox allow-scripts"),
        (
            "Content-Security-Policy",
            "default-src 'none'; Sandbox allow-forms",
        ),
        // Two policies: a browser applies both, so the one that holds is enough.
        (
            "Content-Security-Policy",
            "sandbox allow-scripts allow-same-origin, sandbox allow-scripts",
        ),
        ("Content-Disposition", "attachment"),
        ("Content-Disposition", "Attachment; filename=\"page.html\""),
    ] {
        let o = run(header);
        assert!(
            fetched(&o),
            "the setup: the saved page was fetched back: {header:?}"
        );
        assert!(credited(&o), "not credited: {header:?}");
        assert!(
            !rule_ids(&o).contains(&PAGE_RENDERED.rule_id),
            "reported: {header:?}"
        );
    }
}

#[test]
fn the_finding_says_what_the_sandbox_allows() {
    let o = run((
        "Content-Security-Policy",
        "sandbox allow-scripts allow-same-origin",
    ));
    let found = o
        .findings
        .iter()
        .find(|f| f.rule_id == PAGE_RENDERED.rule_id)
        .expect("the setup: it is found");
    assert!(
        found
            .description
            .contains("allows both `allow-scripts` and `allow-same-origin`"),
        "{}",
        found.description
    );
}

#[test]
fn each_header_is_read_by_its_own_words() {
    assert!(is_attachment("attachment"));
    assert!(is_attachment(" attachment ; filename=a.html"));
    assert!(!is_attachment("inline; filename=attachment"));
    assert!(!is_attachment(""));
    assert_eq!(sandbox_of(""), Sandbox::None);
    assert_eq!(sandbox_of("default-src 'self'"), Sandbox::None);
    assert_eq!(sandbox_of("sandbox"), Sandbox::Holds);
    assert_eq!(sandbox_of("sandbox allow-same-origin"), Sandbox::Holds);
    assert_eq!(
        sandbox_of("sandbox allow-same-origin allow-scripts"),
        Sandbox::Undone
    );
    assert_eq!(sandbox_of("sandboxed"), Sandbox::None);
}
