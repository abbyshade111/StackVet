# The thirteenth weekly review of the decision records (week to 21 December 2026)

**Status:** done, 21 December 2026

The scheduled routine "Weekly decision-record review" (Monday 21 December 2026). Procedure: 0091 and
`docs/adr/README.md`, "When a record is written, and how it stays true". The twelfth review is 0815.

**Claimed 21 December 2026 by session stackvet-weekly-adr-13** (the scheduled routine), in its own pull request,
merged before the review begins to write. Branch `claude/exciting-gates-uh12vc`.

**Review of 21 December 2026.** Every record, ADR-015 to ADR-163 (149; none added in the week, and the index lists
all 149), against `main` at `5ae7123` and the week's 23 first-parent merges since the twelfth review's claim (#2780):
the twelfth review itself (#2782), 17 by sessions, and five by Dependabot (#2789 to #2793). The quietest week this
review has seen: 292 files changed, 4,117 lines added, most of them the tests made to start `sv`, `av`, and `cv`
with folders of their own (backlogs 0811, 0816, 0817), the hook's lasting path and `sv doctor`'s check of it (0818),
the release each change to the hook first comes in (0819), the self-assessment made again by 0.4.0 (0814), and
nineteen findings filed from the first real build with `cv` and `av` (0820 to 0842).

*How it was read.* The week's diff, `a413687..5ae7123`, was put through `tools/adr_check.py` with no description: it
names 16 records whose Governs lists the week touches and whose records it did not change, and 13 more records were
changed in the week (nine of them by the twelfth review's own pull request). Each record change outside that review
was read entry by entry against the code it names, and each of the 26 "unchanged, because" lines against its diff.
The records the week did not touch were read whole by the ninth to twelfth reviews, and nothing they govern changed
since; they stand on that reading, the reference test, the Governs check below, and the id check. No helper agents
were used.

*One line per record.*
- **Did not match, and given a dated entry today** ("Later, 21 December 2026 (the thirteenth weekly review)"):
  - **ADR-019:** the browser image's pin moved on 18 December (#2790), to `chromedp/headless-shell` 160.0.8195.7,
    where the twelfth review's entry names 160.0.8171.0. ADR-128 means no pull request writes this; the weekly review
    does. The decision, helper images pinned by digest with nothing pulled at run time, is unchanged.
- **Matched in what it decides; Governs was missing the files that carry it, added today, each with an entry:**
  - **ADR-101:** `crates/sv-cli/src/connect/lasting.rs`, the new rule (backlog 0818, #2796) that chooses the path the
    MCP block and the hook name `sv` by, and its two tests. Its 18 December entry describes the file in detail, and no
    Governs list named it, so a change to the rule would have asked nobody. The week's one real gap, of the same
    shape as last week's `home.rs`: a decision moved into a new file of its own, recorded well, and the list left
    behind. Read against the entry; it does what the entry says.
  - **ADR-122:** the same `lasting.rs`, and `crates/sv-cli/src/doctor/hook.rs` with its tests, which reads Claude
    Code's settings in the app's folder and says whether the program the hook names is there. Read against the 18
    December entry: it reads the two settings files only, runs and writes nothing, and says nothing when there is no
    hook.
- **Matched, no entry needed, of the records the week changed:** ADR-089 (the 7z tests check py7zr first; the owner's
  choice of 14 December, a virtual environment at `~/.venvs/sv-tests` installed from the pinned file, is recorded
  with its reason; Dependabot's #2793 moved `pyppmd` and `texttable`, and `py7zr` is still 1.1.4, as the entry says);
  ADR-019's own 14 December entry (`sv-run`'s `test_support.rs`, test-only, added to its Governs in the same pull
  request); ADR-101's and ADR-122's 18 December entries (above); ADR-132 (the self-assessment made again, with the
  owner's two choices written down as the options put first and the ones not chosen named); and the nine entries of
  the twelfth review (#2782), which this review did not read again.
- **Matched, of the 16 whose governed files the week touched and whose records it did not change:** every one.
  ADR-025, ADR-041, ADR-046, ADR-056, ADR-094, ADR-096, and ADR-111 gained a test-only module or a setup check;
  ADR-029, ADR-031, ADR-131, ADR-133, ADR-144, ADR-159, and ADR-160 had their tests start the program through the
  test-home helper; ADR-051, ADR-081, and ADR-111 had CodeQL's action moved from v4.39.5 to v4.39.6 by Dependabot
  (#2789), a pin and nothing else.
- **Matched, of the rest:** nothing they govern changed.

*Decisions with no record.* None that needs one.
- Every decision the week made is on a record written in the pull request that made it: ADR-019 and ADR-089 in
  #2784, ADR-101 and ADR-122 in #2796, ADR-132 in #2781. No record was added.
- **No new dependency.** `Cargo.lock` gained and lost no package: #2791 and #2792 moved `serde` (1.0.229 to 1.0.230)
  and `getrandom`'s versions only. #2793 moved two of py7zr's hashed dependencies; #2789 a pinned action.
- **Test-only helpers, considered and not recorded:** `crates/sv-frameworks/src/test_home.rs` and
  `crates/sv-cli/src/test_support.rs` (backlogs 0816, 0817) give the tests a home of their own. Nothing `sv` runs at
  run time calls them (`#[doc(hidden)]`, used only from tests), so they change nothing `sv` writes into anybody's
  folder, runs, or connects to. Said here so it is seen: with `crates/sv-cli/tests/sv_started_with_its_own_home.rs`
  and `crates/sv-cli/tests/install_releases.rs` (a test of `docs/INSTALL.md`'s release names, 0819), they are the four
  files the week added under `crates/` that no record governs, by choice.
- **No owner's choice left without its reasons:** the week's three (ADR-019's Colima, ADR-089's virtual environment,
  ADR-132's two) are each written with what was chosen and what was not.

*Lag, merge of the change to the record.* **Nothing came late.**
- **The week's six entries outside the reviews: 0 days.** Each was written in the pull request that made its
  decision (#2781, #2784, #2796).
- **This review's own entries:** ADR-019's, 3 days after the pin move of 18 December (#2790), which ADR-128 means no
  pull request writes; ADR-101's and ADR-122's Governs additions, 2 days after #2796 (merged 19 December, UTC). A list
  left behind by a change, not a decision left unrecorded.

*"Unchanged, because" lines.* 5 of the week's 23 pull requests used them, 26 lines in all: #2784 (3), #2786 (6),
#2788 (15), #2794 (1), and #2796 (1). All 26 were read against their diffs, and every reason is true. One passed a
decision over: #2796's line for ADR-153 is true of ADR-153, and the pull request changed ADR-101 and ADR-122 as it
should, but nobody added the new file to a list (mended above). #2788's 15 lines repeat one sentence eleven times,
the pattern the twelfth review named; it is true here too, since the change is test-only.

*Requirement ids.* Every id cited by ADR-015 to ADR-163 exists in `data/frameworks`, by a script this session. The
week added no citation to any record.

*Governs, checked whole.* Every pattern on every record's Governs list matches a file in the repository (149
records). Every file the week added under `crates/`, `tools/`, or `data/` (10) was matched against every Governs
list: six were governed by nothing, and each was read. Two (`lasting.rs`, `doctor/hook.rs`, with their tests) are the
gap above, mended; the other four are the test-only files named above.

*Checks run here,* on `main` at `5ae7123` in a Linux cloud container: `cargo fmt --all --check` passes; `cargo clippy
--all-targets -- -D warnings` passes; `python3 tools/adr_check.py --self-test` passes; `cargo test --workspace` (with `GH_TOKEN` unset, as 0816's
fix allows for) ran 439 test programs: 5,699 passed, 2 ignored, and 2 failed. Both failures are `sv probe` tests that
look `example.com` up for real, and this container has no DNS (filed as 0844; they pass in CI). The reference test,
`crates/sv-cli/tests/decision_records.rs`, passed.

*Could not be checked from here.* No Docker in this container, so nothing that starts the app or an image was run:
the tests that need it took the honest-absence path. The image was not built, and the moved browser image was not
tried. The lasting path was not tried through a real Homebrew or Scoop install, as ADR-101's entry also says. No test
a record names was replayed with its guard removed by this review.

*Filed by this review:* backlog 0844, above.

*Left for the owner:* nothing new. The pattern of one reason pasted across many records (#2788), named last week,
recurred once; it is the owner's to say whether the check should ask for more than that.
