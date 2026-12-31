# Nightly: Rust fails: suite (cli-2), the_report_names_the_database_and_blames_nothing_on_the_app

**Status:** done, 2026-12-31

Recorded by the nightly CI routine on 31 December 2026. This routine records; it does not fix.

**What failed.** The Rust workflow on push of c89b4aa (the merge of #3165, which only marks backlog 1063 done),
https://github.com/abbyshade111/StackVet/actions/runs/52867669838, 31 December 2026 at 00:07 UTC. The job
`suite (cli-2)` failed at its step "Tests", on one test in `crates/sv-cli/tests/started_apps/database_stops.rs`:
`database_stops::the_report_names_the_database_and_blames_nothing_on_the_app`, which panicked at line 57:

    left:  "After the last look at whether the app was still up, Redis had stopped (its container is `exited`, exit code 0)"
    right: "After asking the app as an MCP server, Redis had stopped (its container is `exited`, exit code 0)"

So the report did say that Redis had stopped and blamed nothing on the app, but it named a later moment than the test
expects: Redis was found stopped at the last look at whether the app was up, not right after the MCP questions. That reads
as a race between when the test's Redis exits and which of `sv`'s looks sees it first; this is read from the message, not
reproduced. The `test` job then failed at "What the jobs before this said", which only repeats it.

**Was it there before.** It is new, and it comes and goes. The test and its wording came in with #3135 (2b66748, backlog
1050, merged 30 December 2026 at 19:49 UTC). `suite (cli-2)` passed on every other Rust run on `main` in the last 26
hours, the ones before and after c89b4aa included, and on last night's scheduled run (68a2565). The pull request that
brought the test is #3135; the merge that was red, #3165, changed documents alone.

**Main is green again.** The next Rust runs on `main` passed their tests (the run on 3acd053 before it, and every run
since, apart from the publish refusals in backlog 1069), so no fix-forward was owed within the hour. What is left: make
the test hold whichever of `sv`'s looks first sees the stopped database, or make the stop happen at a moment the test
controls, without loosening what it checks: that the database is named and the app is not blamed.

**Closed,** 2026-12-31: this is backlog 1068, found and fixed the same night (990cf4308, on `main` at 01:09 UTC). It was a fault of `sv`'s and not of the test's: Docker goes on calling a container
running for a moment after its server has gone, and `sv` now asks the database itself as well (ADR-177, Later, 31 December 2026). The 24 Rust runs on `main` since then passed this test,
and the one that was red was a publish refusal (backlog 1069).
