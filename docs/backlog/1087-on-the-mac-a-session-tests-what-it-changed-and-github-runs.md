# On the Mac a session tests what it changed, and GitHub runs the full suite

**Status:** partly done: the nightly run on the Mac: it waits for the owner to have seen its start time and exactly what it would do

**Asked for** by the owner on 31 December 2026, who read the wording below and said to build it after backlog 1069.

**Why.** `CLAUDE.md` gives a session the full suite as the thing to run, and sessions run it on the owner's Mac before each push. In three
runs there on 30 and 31 December 2026 the longer of its two streams took up to 35 minutes, with the computer's load near 90 at times. GitHub runs
the same suite again on every pull request but one that changes only backlog items, and that run decides.

**The rule,** for `CLAUDE.md`:

> **On the Mac, test what you changed; GitHub runs the full suite.** Before a push, run `cargo fmt --all --check`, clippy, and what
> `python3 tools/local_tests.py` lists: the tests of each crate you changed and each crate that depends on it. It leaves out the five slowest of
> `sv-cli`'s test files, unless you changed what they test. If you changed only documents, tools, or workflows, it lists the tests that read them.
>
> - **GitHub decides.** Nothing merges on a local run alone: the required `test` check runs the full suite, except on a pull request that
>   changes only backlog items (ADR-104). Say in the pull request what you ran.
> - **Take turns** with tests that start containers.
> - **Run the full suite on the Mac** only when you changed the test tools, how `sv` uses Docker, or something that behaves differently on a Mac
>   (shell scripts, file links, the terminal), or when the owner asks.
> - **Once a night,** one scheduled run does the full suite on the Mac, because GitHub runs it only on Linux and Windows. It files a backlog
>   item for each new failure.

**What to build.**

- `tools/local_tests.py`, which works the list out from the files changed since `main`. Cargo can say which crates depend on another, but not leave
  out chosen test files or say which tests read a document. A change it does not know how to place lists more, never less.
- The five are `docs_page`, `docs_page_tabs`, `one_protection_out`, `started_apps`, and `hostile_folders`: about half of the time `sv-cli`'s test
  files take, in each of the three runs. The tool says each time what it left out.
- A dated entry on ADR-051 for the owner's choice. ADR-104 and ADR-106 are about what GitHub runs, and do not change.
- The nightly run, as a scheduled Claude task on the Mac.

**What it lets through to GitHub:** the five left out, faults only Windows has, and, until the night, faults only a Mac has. In the last 14 failed runs
on pull requests, 7 of the 12 whose failing test could be named failed in a test that reads documents, tools, or lock files, so those are listed
whenever such a file changes.
