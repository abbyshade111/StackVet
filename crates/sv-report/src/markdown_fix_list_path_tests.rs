//! compliance.md's list of things to fix names each finding's file in a code span the file's own name cannot close
//! (23 December 2026). A folder and a file named ``x`![](https:/evil.example`` and ``p.png)`.py`` gave a path with a
//! balanced pair of backticks; the list put the path between two more, which paired with the name's own, and the
//! image between them was live: fetched from somebody else's server by whatever showed the page.

use super::test_information_tests::{empty_report_for_tests, finding_for_tests};
use super::*;

/// Every stretch of `line` outside a code span, with code spans found as CommonMark finds them: a run of backticks
/// closed by the next run of the same length.
fn outside_code(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let run_at = |i: usize| chars[i..].iter().take_while(|c| **c == '`').count();
    let (mut out, mut i) = (String::new(), 0);
    while i < chars.len() {
        if chars[i] != '`' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let n = run_at(i);
        let mut j = i + n;
        let mut close = None;
        while j < chars.len() {
            if chars[j] == '`' {
                let m = run_at(j);
                if m == n {
                    close = Some(j);
                    break;
                }
                j += m;
            } else {
                j += 1;
            }
        }
        match close {
            Some(j) => i = j + n,
            None => {
                out.extend(std::iter::repeat_n('`', n));
                i += n;
            }
        }
    }
    out
}

#[test]
fn a_file_name_with_backticks_stays_inside_its_code_span_in_the_list_of_things_to_fix() {
    let mut report = empty_report_for_tests();
    for name in [
        "src/x`![](https:/evil.example/p.png)`.py",
        "x`[Open the fix guide](https:/evil.example)`.py",
        "a``b`[t](u)`c``.py",
    ] {
        let mut finding = finding_for_tests("code.shell-built", name, 3);
        finding.severity = sv_check::Severity::High;
        report.findings = vec![finding];
        let page = compliance(&report);
        let line = page
            .lines()
            .find(|l| l.starts_with("- **high**"))
            .unwrap_or_else(|| {
                panic!("the setup: no line for the finding in the list of things to fix: {page}")
            });
        assert!(line.contains(name), "the file is named whole: {line}");
        let live = outside_code(line);
        assert!(
            !live.contains("](") && !live.contains("!["),
            "{name}: part of the name is outside its code span, as live Markdown: {live}"
        );
    }
}
