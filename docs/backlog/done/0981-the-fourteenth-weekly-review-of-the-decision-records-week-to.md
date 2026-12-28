# The fourteenth weekly review of the decision records (week to 28 December 2026)

**Status:** done, 28 December 2026

The scheduled routine "Weekly decision-record review" (Monday 28 December 2026). Procedure: 0091 and
`docs/adr/README.md`, "When a record is written, and how it stays true". The thirteenth review is 0843.

**Claimed 28 December 2026 by session stackvet-weekly-adr-14** (the scheduled routine), in its own pull request,
merged before the review begins to write. Branch `claude/exciting-gates-dvbytx`.

**Review of 28 December 2026.** Every record, ADR-015 to ADR-172 (158, nine of them new this week, and the index lists
all), against `main` at `a925c31c0` and the 170 first-parent merges since the thirteenth review read it (`5ae7123..a925c31c0`):
that review's own two (#2805, #2806), eight by Dependabot, and 160 by sessions. The busiest week a review has read: 824
files changed, 63,340 lines added.

*How it was read.* The range was put through `tools/adr_check.py`'s own functions, which name the records whose governed
files changed and which files no record governs. Six read-only helper agents then read the records in groups against
the code: AgentVet, the hook's record, ConfigVet and the tool servers, the repository's guards, the engine's changed
records, and the "unchanged" lines. This session checked against the code most of the findings written down here, and the
rest rest on a helper's reading: the ones under ADR-023, 043, 053, 118, 121, 122 (the runners), 123, 128, 159 (the commits),
and 168. The records the week did not touch were not read again whole; they stand on the ninth to thirteenth reviews'
reading, the reference test, the Governs check, and the id check.

*The main finding.* **Seventy-three files that sessions had named as governed were not on their record's list.** From 25
December the entries of six records (ADR-015, 032, 122, 131, 159, and 171) named their new files on a line of their own,
`**Governs, added:**`, which neither `tools/adr_check.py` nor `crates/sv-cli/tests/decision_records.rs` reads. Four were
not tests: `run_shows.rs`, `turn_files.rs`, `hidden_git.rs`, and `watcher.rs`. All 73 are now in the lists at the top.
Backlog 0982 is to stop it happening again.

*One line per record.* Each entry is "Later, 28 December 2026 (the fourteenth weekly review)".
- **Did not match in something, and corrected:**
  - **ADR-019:** all four helper images' pins moved on 26 December.
  - **ADR-023:** the owner's rule of 15 October, that a renamed finding keeps its old verdict, was not followed by the
    renames of ADR-123 and ADR-168, and no record said so. See "Left for the owner".
  - **ADR-027:** only the first request ends the probe on an address `sv` did not check, not any of them.
  - **ADR-030:** one kind of MCP answer keeps no room for the list of the app's text (0988); an app behind a proxy is not
    asked for sign-in forms.
  - **ADR-043:** two older sentences, on what `av checkpoint` prints and on two crates' versions.
  - **ADR-108:** what the weekly check does and does not show of the owner's two steps.
  - **ADR-122:** four sentences on how commands are read (0984, 0985), and the consent text left behind (0989).
  - **ADR-128:** most pin-only updates now wait for the owner's review too.
  - **ADR-131:** a kind of line added on 23 December had no entry.
  - **ADR-159:** two things built on 23 and 24 December had no entry.
  - **ADR-164:** four files are still read without the reader (0987), and `sv bundle` may fail on a large file (0986).
  - **ADR-165:** its Governs sentence made the check ask about the index of records.
  - **ADR-168:** did not say it departs from ADR-023.
  - **ADR-171:** when the WebSocket credit is whole.
  - **ADR-172:** a stash is read in part, and a key in a file that took a link's place is missed (0983).
- **Matched in what it decides; Governs mended:** ADR-015, ADR-032, ADR-051 (and its pending step is done), ADR-053, ADR-081,
  ADR-118, ADR-121, ADR-123, and ADR-167.
- **Matched, of the others the week changed or added:** ADR-018, 022, 029, 034, 041, 052, 061, 066, 068, 080, 096, 101, 120, 126,
  129, 132, 146, 147, 154, 156, 157, 158, 166, 169, and 170. Of ADR-129 and ADR-132 only the week's entries were read against the
  site's build.
- **Matched, of those whose governed files changed and whose record did not,** read against the week's change: ADR-017, 020, 024,
  025, 026, 035, 037, 040, 054, 059, 076, 084, 092, 104, 106, 110, 111, 117, 119, 138, 139, 142, 155, 160, and 161. ADR-153 was read in
  part.
- **Governed files changed, and only the pull requests' own "unchanged" lines were read, not the record against the code:**
  ADR-021, 028, 038, 045, 046, 047, 049, 050, 055, 056, 067, 070 to 075, 077, 079, 082, 083, 085 to 087, 089 to 091, 093 to 095, 097 to
  100, 102, 112 to 116, 124, 125, 127, 140, 141, 144, and 148 to 151.
- **The rest:** nothing they govern changed.

*Decisions with no record.* None that needs a new one. Three had been passed over on a record that exists, and are written
there now: ADR-023's, ADR-131's, and ADR-159's. No new direct dependency; `Cargo.lock` lost three edges and one package
(`foldhash` 0.2.0). Still with no record on purpose: the week's test files that no entry names, and
`tools/coverage_new_checks.json` (ADR-051).

*Lag, merge of the change to the record.*
- **The nine new records: 0 days.** Two (ADR-170 and ADR-171) were written first, as proposed.
- **The week's 143 dated entries outside the reviews: 0 days,** each in the pull request that made its decision or, for six
  pull requests that changed only documents, reporting a trial, a run, a claim, or the site's own pages.
- **This review's:** ADR-131's, 5 days; ADR-159's, 5 and 4; ADR-164's, 5; ADR-128's, 3; ADR-027's, ADR-023's, and ADR-019's, 2; ADR-030's, 3 and
  1; ADR-171's, 1; ADR-122's, 1 to 5; ADR-172's, 0. ADR-043's two are older: 24 days for what `av checkpoint` prints, and 80 for the
  versions, which earlier reviews missed.

*"Unchanged, because" lines.* 83 of the 170 pull requests used them, 477 lines in all, 67 of them in #2835. All were read,
and about 380, over 47 pull requests, checked against their diffs. Two passed a decision over: ADR-023's in #2923 and #2925
(one reason, given twice), and ADR-131's in #2837. The six for `crates/sv-cli/src/lib.rs` in #2835 are true, and sat over a side
effect none names (0986). 129 lines share their wording with another in the same pull request, up to 21 records to one
reason (#2840).

*Requirement ids.* Every ASVS and AISVS id cited by ADR-015 to ADR-172 exists in `data/frameworks`, by a script this session.

*Governs, checked whole.* Every pattern matches a file, and every named part is in its file, before and after the changes.

*Checks run here,* on `main` at `a925c31c0` in a Linux cloud container with no Docker running: `cargo fmt --all --check`, `cargo clippy
--all-targets -- -D warnings`, and `python3 tools/adr_check.py --self-test` pass. `cargo test --workspace`, in four parts side by side
and with `GH_TOKEN` unset, ran 514 test programs: 6,634 passed, none failed, 2 ignored. A first try filled the disk and was thrown
away with this session's own build folder (54 GB). The tests that read the records and the backlog were run again on this
pull request's own files, and pass.

*Could not be checked from here.* The findings marked as found by reading were not tried in the running programs. Nothing
that starts an app or an image was run. No "broken on purpose" claim was replayed. The repositories of the Scoop bucket and
the Homebrew tap were not read.

*Filed by this review:* 0982 to 0990.

*Left for the owner:*
- **ADR-023 against ADR-168.** You chose on 15 October that a renamed finding keeps the verdict recorded under its old
  title. The renames of 26 December do not, for a reason ADR-168 gives, so false alarms and accepted risks recorded on
  those rules come back for review once. The review recorded it as built. Is that what you want?
- **Whether the "Decision records" check should name new source files that no record governs** (0982). The gap has turned up
  three weeks running.
- **Whether `tools/framework_pages.py` should wait for your review,** as `tools/website.py` does (0990, part 5).
