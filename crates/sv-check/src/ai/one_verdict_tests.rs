//! Backlog 0935: two AI rules each have two places that find them, and until 26 December 2026 both places gave one
//! title, and so one review fingerprint.

use super::tests::{Flaws, ask, ask_mcp, record_run};
use super::*;

fn flaws(set: impl FnOnce(&mut Flaws)) -> Flaws {
    let mut flaws = Flaws::default();
    set(&mut flaws);
    flaws
}

fn of<'o>(o: &'o Outcome, rule: &Rule) -> Vec<&'o crate::Finding> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == rule.rule_id)
        .collect()
}

#[test]
fn a_service_that_fails_and_one_that_does_not_answer_are_two_findings_with_a_title_each() {
    let o = ask(flaws(|f| {
        f.passes_model_error = true;
        f.trace_on_timeout = true;
    }));
    let found = of(&o, &FAILURE_SHOWN);
    crate::test_support::one_verdict_each(&found, 2);
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
    // The first is the title a verdict given before then was given on.
    assert_eq!(
        titles,
        [
            "The AI service's error reaches the person using the app",
            "The AI service's error reaches the person using the app: when the service does not answer",
        ],
        "{:?}",
        o.steps
    );
}

/// The two are asked in runs of their own here, as the tests of each are: one app with both was not set up.
#[test]
fn the_mcp_tool_and_the_apps_own_tool_without_a_limit_have_a_title_each() {
    let through_mcp = ask_mcp(flaws(|f| f.unbounded_tool_loop = true));
    let own_tool = record_run(
        flaws(|f| {
            f.unbounded_tool_loop = true;
            f.tool_marked_read_only = true;
        }),
        true,
    );
    let mut found = of(&through_mcp, &AGENT_UNBOUNDED);
    found.extend(of(&own_tool, &AGENT_UNBOUNDED));
    crate::test_support::one_verdict_each(&found, 2);
    let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "The AI feature lets the model call tools without a limit: the MCP tool",
            "The AI feature lets the model call tools without a limit: the app's own tool `get_note`",
        ]
    );
}
