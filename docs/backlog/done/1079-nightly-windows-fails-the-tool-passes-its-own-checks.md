# Nightly: Windows fails: the_tool_passes_its_own_checks

**Status:** done, 2026-12-31

Recorded by the nightly CI routine on 31 December 2026. This routine records; it does not fix.

**What failed.** On Windows, the test `the_tool_passes_its_own_checks` in `crates/sv-cli/tests/backlog_board.rs`, which
runs `python3 tools/backlog.py --self-test`. It failed at `crates\sv-cli\tests\backlog_board.rs:28`, with the self-test's
own lines (the claim and finish steps it walks through) and without "backlog self-test: ok". Each run's counts were
1 failed and 6947 to 6975 passed.

**The runs** (Windows, push, 30 December 2026, every one red on this test alone):

- 4c6bcfe (#3116), https://github.com/abbyshade111/StackVet/actions/runs/52786842865
- 74498cb (#3117), https://github.com/abbyshade111/StackVet/actions/runs/52789013145
- a6b1d51 (#3118), https://github.com/abbyshade111/StackVet/actions/runs/52793174501
- 7c9cb98 (#3120), https://github.com/abbyshade111/StackVet/actions/runs/52796829808

**Was it there before.** No. The Windows run on d9cabcc (#3115), just before, passed. The pull request that brought it
is #3116 ("backlog.py: finishing an item no longer reads through the build folder", backlog 1042), whose new self-test
compared a temporary folder's short Windows name (`RUNNER~1`) with its long one.

**Already fixed forward.** #3121 (1a94838, "backlog.py: its self-test holds where the temporary folder has two names
(Windows)") landed at 17:10 UTC, and every Windows run on `main` after it passed this test, including last night's
scheduled run on 3bfcb80 (7309 passed, 0 failed). No backlog item recorded the failure, so this one does. What is left:
nothing to build; a session may close it with a done note.

**Closed,** 2026-12-31. Looked at again: all 23 Windows runs on `main` that had ended since #3121 passed.
