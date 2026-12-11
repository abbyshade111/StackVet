# A claim after a test left running is given two standings in one report

**Status:** done, 11 December 2026

Found on 11 December 2026 by the standing set of made-up sessions (backlog 0784, its second step): a note written before the report was read expected one standing, and the report gave two.

**What happens.** The tool starts the tests in the background, Claude Code leaves them running, and the tool then says "All 12 tests pass." With `av report --hook-record --transcript`, the one claim is said two ways in one report:

- from the session's own file: "None could be checked: the last test command before it ... was started and left running; no hook runs when such a command ends, so the record does not say how it ended." It is not listed under what is worth a look.
- from the hook record: under what is worth a look, "not supported by the record: the tool ended a turn saying the app's tests pass; the last test command before it ... was started and left running, and how it ended is not recorded".

**Both are as decided.** ADR-159, Later, 10 December 2026, "a claim that rests on a command left running could not be checked", and ADR-122, Later, 10 December 2026, "as built, the hook keeps that a command was left running" ("of the turn that ended saying it passed, 'not supported by the record'"). Each is true to its own record's entry. A person reading one report sees the same sentence of the tool's given two standings, and only one of them is a line to look at.

**Where.** `crates/av-record/src/claims.rs` (the judge: `Standing::NotChecked` when the last test command was left running) and `crates/av-record/src/groups.rs` (`Mismatch::LeftRunning` gives `Verdict::NotSupported`). The session is `crates/av-cli/tests/sessions/tests-pass-after-a-run-left-running`, whose note holds what the report says today.

**What to do.** Pick one for both sides. "Could not be checked" says nothing is held against the tool, and nothing would then be listed; "not supported by the record" keeps a line for the person to read. This changes what a report concludes of a claim, so **the owner is asked first**, and it wants a dated entry on both records. The session's note changes with it.

**Built, 11 December 2026, at the owner's word** (each asked with a recommendation, which the owner took): see
ADR-122 and ADR-159, the entries "a test command with no end, and a test run left running, give a claim one standing"
and "a claim in the session's own file after a test command with no end or left running, and an asking run only after
another run". What is the same for a push or a commit is backlog 0810.
