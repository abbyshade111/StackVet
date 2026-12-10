# Nightly: Windows fails: transcript::tests::a_report_with_no_transcript_asked_for_says_none_was_read_and_how_to_ask

**Status:** done, 10 December 2026

Filed 10 December 2026 by the nightly CI routine. It records; it does not fix.

**What failed.** One test, on Windows only: `transcript::tests::a_report_with_no_transcript_asked_for_says_none_was_read_and_how_to_ask`
(`crates/av-cli/src/transcript_tests.rs`, the assertion at line 261 on `4b18b72`). The nightly Windows run on `4b18b72`
counted 4,839 passed and 1 failed, in 399 groups (cargo exit 101):
https://github.com/abbyshade111/StackVet/actions/runs/48474409772. Rust on Linux passed on the same commit.

**What it said** (the start of the panic): the report's text, "Not read: a transcript is read only when you ask, for
that run: ... | Where a transcript is kept: Claude Code kee...", which the test expected to contain
`/home/me/.claude/projects/-work-app`. Not confirmed on a Windows computer, but the likely reason is that the path in
the report is joined with `\` on Windows, so a test that looks for forward slashes cannot match there.

**Not there the night before.** Windows passed on every push to `main` up to `2e47f7c0` (PR #2614). The first red run
is the push of `235ac7a1`, the merge of **PR #2617** (`claude/agentvet-0768-reader`, backlog 0768 part 2,
`426f4d0`, "av report --transcript reads one transcript the owner names or picks"):
https://github.com/abbyshade111/StackVet/actions/runs/48454306346, 4,762 passed and 1 failed, the same test. Every push
to `main` since, ten of them, failed on it too. Windows is not a required check, so no pull request was stopped by it;
CLAUDE.md asks the merging session to look at it too.

**To do.** Make the test, or the report's path, right on Windows without lowering what the test checks: the report
should still name the folder where Claude Code keeps this app's transcripts, in the form a Windows reader would type.

**Done, 10 December 2026.** The report was right and the test was not: `claude_code_folder` joins the folder with
`Path::join`, which puts `\` between the parts on Windows, and the test looked for the text
`/home/me/.claude/projects/-work-app` with forward slashes. The test now builds the folder it looks for from its parts
with `Path::join` (`/home/me`, `.claude`, `projects`, `-work-app`) and searches the report for that as this computer
writes a path, which is the same text as before on macOS and Linux. It does not call `claude_code_folder` for it, so it
still checks the folder's name and place rather than that function against itself: with `projects` renamed in
`claude_code_folder`, or with the app's slashes kept in its folder's name, the test fails on macOS, and passes again
when they are put back. Not run on a Windows computer here; the Windows workflow runs on `main` once this merges, and
is the check.
