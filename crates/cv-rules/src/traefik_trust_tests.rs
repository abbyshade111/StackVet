//! Whose word Traefik takes for who a visitor is (backlog 1060). What each setting does was tried on Traefik 3.8.3 itself
//! on 30 December 2026: a request with an `X-Forwarded-For` of its own, and a connection with a PROXY line of its own.

use crate::outcome::Outcome;
use crate::{check, defaults};
use sv_frameworks::scratch::Scratch;

const HEADERS: &str = "cv.traefik-forwarded-headers";
const PROXY: &str = "cv.traefik-proxy-protocol";

fn all(rule: &str, files: &[(&str, &str)]) -> Vec<String> {
    let root = Scratch::new("cv-traefik-trust");
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let checked = check(root.path(), &defaults::Table::load().unwrap());
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .map(|a| match &a.outcome {
            Outcome::SetSafe { value, at } => format!("credit {value} {}:{}", at.file, at.line),
            Outcome::SetUnsafe { value, at } => format!("finding {value} {}:{}", at.file, at.line),
            Outcome::MissingDefaultSafe { defaults } => format!("credit by {}", defaults[0].id),
            Outcome::Unknown { why } => format!("unknown: {why}"),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn one(rule: &str, files: &[(&str, &str)]) -> String {
    let said = all(rule, files);
    assert_eq!(said.len(), 1, "{said:#?}");
    said[0].clone()
}

/// A settings file whose entry point `web` holds these lines.
fn web(lines: &str) -> String {
    let lines: String = lines.lines().map(|l| format!("    {l}\n")).collect();
    format!("entryPoints:\n  web:\n    address: \":80\"\n{lines}providers:\n  docker: {{}}\n")
}

fn headers(lines: &str) -> String {
    one(HEADERS, &[("traefik.yml", &web(lines))])
}

/// A compose file whose Traefik is given these flags, and `more` lines of its own.
fn compose(flags: &[&str], more: &str) -> String {
    let flags: String = flags.iter().map(|f| format!("      - {f}\n")).collect();
    format!(
        "services:\n  edge:\n    image: traefik:v3.8\n{more}    command:\n      - --providers.docker=true\n{flags}"
    )
}

const ON: &str = "--entrypoints.web.forwardedheaders.insecure=true";
const OPEN: &str = "    ports: [\"80:80\"]\n";

#[test]
fn an_entry_point_that_believes_anyone_is_a_finding_that_names_it() {
    assert_eq!(
        headers("forwardedHeaders:\n  insecure: true"),
        "finding true, for the entry point `web` traefik.yml:5"
    );
    assert_eq!(
        one(HEADERS, &[("compose.yml", &compose(&[ON], OPEN))]),
        "finding true, for the entry point `web` compose.yml:7"
    );
}

/// Every address is anyone, however it is written.
#[test]
fn a_list_that_holds_every_address_is_the_same_finding() {
    for range in ["0.0.0.0/0", "::/0", "10.0.0.0/0", "0.0.0.0/1"] {
        for off in ["", "  insecure: false\n"] {
            let said = headers(&format!(
                "forwardedHeaders:\n{off}  trustedIPs: [\"192.0.2.7/32\", \"{range}\"]"
            ));
            assert!(
                said.starts_with(&format!("finding `trustedIPs` holding {range}, ")),
                "{said}"
            );
        }
    }
}

/// One entry point that is right does not make up for one that is not, whichever is written first.
#[test]
fn the_worst_of_the_entry_points_counts() {
    let yes = "forwardedHeaders: {insecure: true}";
    let no = "forwardedHeaders: {insecure: false}";
    for (a, b) in [(yes, no), (no, yes)] {
        let text = format!(
            "entryPoints:\n  web:\n    address: \":80\"\n    {a}\n  alt:\n    address: \":81\"\n    {b}\n"
        );
        let said = one(HEADERS, &[("traefik.yml", &text)]);
        assert!(said.starts_with("finding true, "), "{said}");
    }
}

/// A list of some addresses may be right, and may hold a visitor's: nothing in the file says which.
#[test]
fn a_list_of_some_addresses_is_not_assessed() {
    let said = headers("forwardedHeaders:\n  trustedIPs:\n    - 10.0.0.0/8\n    - 192.0.2.7");
    assert!(
        said.starts_with(
            "unknown: the entry point `web` believes 10.0.0.0/8, 192.0.2.7 (traefik.yml line 6)"
        ),
        "{said}"
    );
    let flag = "--entrypoints.web.forwardedheaders.trustedips=10.0.0.0/8,${MORE}";
    let said = one(HEADERS, &[("compose.yml", &compose(&[flag], OPEN))]);
    assert!(said.contains("is filled in from somewhere else"), "{said}");
    let flag = "--entrypoints.web.forwardedheaders.insecure=${TRUST}";
    let said = one(HEADERS, &[("compose.yml", &compose(&[flag], OPEN))]);
    assert!(said.contains("cannot read as on or off"), "{said}");
}

#[test]
fn off_or_left_out_is_a_credit() {
    assert_eq!(
        headers("forwardedHeaders:\n  insecure: false"),
        "credit false traefik.yml:5"
    );
    let by = "credit by traefik.forwarded_headers_insecure";
    assert_eq!(headers(""), by);
    assert_eq!(headers("forwardedHeaders:\n  trustedIPs: []"), by);
    assert_eq!(one(HEADERS, &[("compose.yml", &compose(&[], OPEN))]), by);
}

/// Traefik 1 believed anyone unless it was told not to.
#[test]
fn left_out_with_no_version_to_go_by_is_not_assessed() {
    let text = "entryPoints:\n  web:\n    address: \":80\"\n";
    let said = one(HEADERS, &[("traefik.yml", text)]);
    assert!(
        said.contains("no image in this folder names the version"),
        "{said}"
    );
}

/// What reaches a Traefik that is open to nobody came through something else, which may write the headers itself.
#[test]
fn a_traefik_that_others_cannot_reach_is_not_assessed() {
    for more in ["", "    ports: [\"127.0.0.1:80:80\"]\n"] {
        let said = one(HEADERS, &[("compose.yml", &compose(&[ON], more))]);
        assert!(
            said.starts_with("unknown: it is true, ")
                && said.contains("publishes no port to others"),
            "{said}"
        );
    }
    let host = "    network_mode: host\n";
    let said = one(HEADERS, &[("compose.yml", &compose(&[ON], host))]);
    assert!(said.starts_with("finding "), "{said}");
    // The same, with the setting in a file that the container reads.
    let text = web("forwardedHeaders:\n  insecure: true");
    for (ports, starts) in [("", "unknown: "), (OPEN, "finding ")] {
        let compose = format!("services:\n  edge:\n    image: traefik:v3.8\n{ports}");
        let said = one(
            HEADERS,
            &[("traefik.yml", &text), ("compose.yml", &compose)],
        );
        assert!(said.starts_with(starts), "{said}");
    }
    let near = text.replace(":80", "127.0.0.1:80");
    let said = one(HEADERS, &[("traefik.yml", &near)]);
    assert!(said.contains("only the machine or container"), "{said}");
}

#[test]
fn a_visitors_address_taken_from_anyone_who_connects_is_a_finding() {
    let of = |lines: &str| all(PROXY, &[("traefik.yml", &web(lines))]);
    assert_eq!(
        of("proxyProtocol:\n  insecure: true"),
        ["finding true, for the entry point `web` traefik.yml:5"]
    );
    assert!(of("proxyProtocol:\n  trustedIPs: [\"0.0.0.0/0\"]")[0].starts_with("finding "));
    assert!(of("proxyProtocol:\n  trustedIPs: [\"192.0.2.7\"]")[0].starts_with("unknown: "));
    // Traefik does not start with these, and does not use the protocol without them.
    for lines in [
        "proxyProtocol:\n  insecure: false",
        "",
        "forwardedHeaders:\n  insecure: true",
    ] {
        assert_eq!(of(lines), [""; 0], "{lines}");
    }
}

/// Settings of another kind, with the same last word.
#[test]
fn another_insecure_is_not_taken_for_this_one() {
    let text = "api:\n  insecure: true\nproviders:\n  docker: {}\n";
    let by = "credit by traefik.forwarded_headers_insecure";
    assert_eq!(one(HEADERS, &[("traefik.yml", text)]), by);
    assert_eq!(headers("proxyProtocol:\n  insecure: true"), by);
}

/// An entry point written as off does not speak for another whose list cannot be judged.
#[test]
fn one_entry_point_that_is_off_is_no_credit_for_another() {
    let text = "entryPoints:\n  web:\n    address: \":80\"\n    forwardedHeaders: {insecure: false}\n  alt:\n    address: \
                \":81\"\n    forwardedHeaders: {trustedIPs: [10.0.0.0/8]}\n";
    let said = one(HEADERS, &[("traefik.yml", text)]);
    assert!(said.contains("`alt` believes 10.0.0.0/8"), "{said}");
}
