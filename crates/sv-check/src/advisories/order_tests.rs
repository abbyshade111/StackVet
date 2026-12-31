//! The orders of versions that are not semantic versioning's (backlog 0892). On 30 December 2026 they were also held to every
//! version OSV's Maven, NuGet, and Pub exports list as affected: 1,248,460, of which all but 45 agree with the range beside them.

use super::{dart, maven, nuget};
use std::cmp::Ordering::{Equal, Less};

fn rises(order: fn(&str, &str) -> Option<std::cmp::Ordering>, versions: &[&str]) {
    for (i, a) in versions.iter().enumerate() {
        for b in &versions[i + 1..] {
            assert_eq!(order(a, b), Some(Less), "{a} before {b}");
            assert_eq!(
                order(b, a),
                Some(std::cmp::Ordering::Greater),
                "{b} after {a}"
            );
        }
    }
}

#[test]
fn maven_puts_a_release_after_what_led_to_it_and_before_what_patched_it() {
    rises(
        maven,
        &[
            "1.0-alpha-1",
            "1.0-beta-2",
            "1.0-M1",
            "1.0-M11",
            "1.0-RC1",
            "1.0-SNAPSHOT",
            "1.0",
            "1.0-sp1",
            "1.0-jre",
            "1.0-1",
            "1.0.1",
            "1.2",
            "1.10",
            "2",
        ],
    );
    // Real ones: Jetty's dated releases, and Log4j's fix.
    rises(maven, &["7.6.12.v20130726", "7.6.13.v20130916", "7.7.0"]);
    rises(
        maven,
        &["2.0-beta9", "2.14.1", "2.15.0-rc1", "2.15.0", "2.17.1"],
    );
    // Longer than a number the computer holds in one piece.
    rises(
        maven,
        &[
            "1.20260101000000000000000001",
            "1.20260101000000000000000002",
        ],
    );
}

#[test]
fn maven_writes_one_version_many_ways() {
    for (a, b) in [
        ("1", "1.0.0"),
        ("1.0.0.Final", "1.0"),
        ("1.0.GA", "1.0.0.RELEASE"),
        ("1.0.0.RC1", "1.0-rc1"),
        ("1.0-CR1", "1.0-RC1"),
        ("1.0a1", "1.0-alpha-1"),
        ("1.01", "1.1"),
    ] {
        assert_eq!(maven(a, b), Some(Equal), "{a} and {b}");
    }
    assert_eq!(
        maven("1.0-a", "1.0-alpha"),
        Some(std::cmp::Ordering::Greater)
    );
}

#[test]
fn nuget_reads_a_fourth_number_and_no_case() {
    rises(
        nuget,
        &[
            "4.6.0-alpha",
            "4.6.0-Beta.2",
            "4.6.0-beta.11",
            "4.6.0-RC",
            "4.6",
            "4.6.0.7-beta3",
            "4.6.0.7",
            "4.6.1",
        ],
    );
    assert_eq!(nuget("1.0.0-RC1", "1.0-rc1+abc"), Some(Equal));
    assert_eq!(nuget("1.0.0.0", "1"), Some(Equal));
}

#[test]
fn pub_counts_the_build_number() {
    rises(
        dart,
        &[
            "0.5.14-dev.2",
            "0.5.14-dev.11",
            "0.5.14",
            "0.5.14+1",
            "0.5.14+2",
            "0.5.14+11",
            "0.5.15",
        ],
    );
    assert_eq!(dart("1.0.0+a", "1.0.0+a"), Some(Equal));
}

/// Never a guess: what is not a version is said to be not compared.
#[test]
fn what_is_not_a_version_is_not_ordered() {
    let long = "1.".repeat(150);
    for v in ["", " ", "${revision}", "[1.0,2.0)", "1.0 beta", &long] {
        assert_eq!(maven(v, "1.0"), None, "maven {v:?}");
        assert_eq!(maven("1.0", v), None, "maven {v:?}");
    }
    for v in ["", "v1.0.0", "1.x", "1.2.3.4.5", "main", "1.0-", "1.0+"] {
        assert_eq!(nuget(v, "1.0.0"), None, "nuget {v:?}");
        assert_eq!(dart("1.0.0", v), None, "pub {v:?}");
    }
    assert_eq!(dart("1.0", "1.0.0"), None);
}
