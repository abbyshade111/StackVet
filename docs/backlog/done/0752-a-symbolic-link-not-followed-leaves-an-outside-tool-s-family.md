# A symbolic link not followed leaves an outside tool's family saying ran, while sv's own say partly

**Status:** done, 10 December 2026

Filed 24 November 2026 by the cato-pipeline session, at the owner's word. That session reads `sv`'s `report.json`
in a continuous-authorization pipeline, and turns it into OSCAL and a plan of action. Seen with `sv` and `cv` built
from 06f5032.

**What was seen.** A small Python app, with Bandit 1.9.4 installed, and one symbolic link in it (`sync-link.py`,
pointing at `tools/sync.py`). `sv report` said, in `examined`:

| Family | State | Why |
|---|---|---|
| `ast.` | partly | 1 symbolic link(s) in the app were not followed, such as `sync-link.py` |
| `secrets.` | partly | the same |
| `config.` | partly | the same (in a second app) |
| `bandit.` | **ran** | (nothing) |

The gap says "What it points at was not read by any check". If that is true of Bandit, its family is `partly` too. If
Bandit does read through the link, the sentence is wrong for it. Which was not found here: `sv` hands Bandit its
files by name, and whether a link is among them was not read in the code.

**What it means.** A program that closes a finding when its family `ran` and the finding is gone will close a
Bandit finding in a file that has become a link, though nothing read the file. `sv`'s own families are protected by
`partly`; an outside tool's is not.

**To do.** Find which is true for each outside tool. Then either its family says `partly` with the same reason, or
the gap's sentence says which checks did read what the link points at. A test with a link in the app, in a sibling
file, broken on purpose.

**Done, 10 December 2026.** Found for each outside tool `sv` runs: none reads what a link points at, so the gap's
sentence ("What it points at was not read by any check") was true, and the tools' families were what was wrong.
Bandit, Semgrep, and Opengrep are handed `sv`'s own list of regular files (`{files}`, from `handed_files`), which holds
no link; CodeQL is given the folder and reads no linked file (its note in `data/adapters.json`, held by
`tests/codeql.rs`); and gosec and Brakeman, which follow links, are not run at all over an app that holds one, and
say so. So a tool that ran over an app holding a link now looked at it in part, with the reason `sv`'s own families
give, word for word: `Listing::links_not_followed` in `crates/sv-scan/src/files.rs` writes it for both, in place of
the copy `static_scan.rs` kept. As with any part of an app a tool did not look at, finding nothing there is not a
clean result. Held by `a_tool_that_does_not_follow_links_looked_at_an_app_holding_one_in_part` in
`crates/sv-check/src/adapters/fence_tests.rs`: with the new line in `adapters.rs` taken out, it and the control above
it fail, and nothing else does. Two tests that had a link in their app and took the tool's run as clean were held to
what is true now: the control in `fence_tests.rs`, and in `stand_in_tests.rs` the files-handed test, which also says
the run was in part, while the could-not-read test's app no longer holds a link, so it measures the one thing it is
for.
