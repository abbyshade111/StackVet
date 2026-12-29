# The test of a tool too slow for the check has a second to spare, and fails on a busy computer

**Status:** open

**Found** on 29 December 2026, running the whole suite in four parts at once while building backlog 0891's second half.

**What happens.** `a_tool_too_slow_for_the_check_costs_its_own_answer_and_not_the_rest` (`crates/sv-cli/tests/mcp_tools.rs`, backlog 0896) gives a check 10 seconds and asks that it be over in 12.
By itself it takes 10.5 to 11.1 seconds. On a busy computer it took 12.6 and failed, and nothing was wrong.

**What to do.** Hold what the test is about, which is that the check ends near its own limit and long before the tool's 60 seconds would, with a bound that a busy computer meets. Before changing the
bound, see where the half second to a second after the limit goes, in case it is `sv`'s to save.
