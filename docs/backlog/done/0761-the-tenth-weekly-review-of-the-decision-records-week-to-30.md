# The tenth weekly review of the decision records (week to 30 November 2026)

**Status:** done, 30 November 2026

The scheduled routine "Weekly decision-record review" (Monday 30 November 2026). Procedure: 0091 and `docs/adr/README.md`,
"When a record is written, and how it stays true". The ninth review is 0742.

**Claimed 30 November 2026 by session stackvet-weekly-adr-10** (the scheduled routine), in its own pull request, merged
before the review begins to write. Branch `claude/exciting-gates-wg3138`.

**Review of 30 November 2026.** Every record, ADR-015 to ADR-159 (145), and the index, against `main` at `b9a3378`
and the week's merges since the ninth review's account (#2558): three first-parent merges before this review's own
claim (#2559, the ninth review's own entries; #2560 and #2561, twelve backlog items filed by a session that uses `sv`
and `cv` in a pipeline). It was the quietest week since the reviews began: no code, no data, no workflow, and no
record changed after the ninth review's. So nothing built in the week could have moved a record, and the week was
used for what the ninth review said it had not done: the 77 records it did not re-read line by line.

*How it was read.* Four read-only helper agents each read a share of those 77 records whole, every dated entry
included, against the code on disk, and reported sentences still presented as true that the code contradicts, files a
Governs list misses, and requirement ids that fit poorly. This session then opened the code for every finding written
below before writing it. The other 68 records were read whole by the ninth review a week ago and nothing they govern
has changed since; they were not read again, and stand on that reading, the reference test, and the id check. Two of
them (ADR-080, ADR-157) gained entries from what the week's backlog items measured.

*One line per record.*
- **Did not match, and given a dated entry today** ("Later, 30 November 2026 (the tenth weekly review)"):
  - ADR-025: one `docker exec` is kept open for the whole run, outside the 20-minute limit and bounded another way.
  - ADR-029: `findings.sarif` is `stackvet.sarif`; "a `--tools` tool" is any outside tool since ADR-111.
  - ADR-036: the install folder is `share/stackvet`, and `sv` looks in three places beside itself, not two.
  - ADR-041: `claim_report_folder` and Ctrl-C's release are no longer in `main.rs`, which was the reason given for
    leaving them ungoverned.
  - ADR-055: the common-password and cross-site credits are marked in part, an alternative the record says was not
    taken.
  - ADR-057: what a run's record holds, which runs are kept, and a sentence saying Governs named the command.
  - ADR-080: for amd64 the signed thing is an index, not the image a computer pulls (backlog 0748, measured by
    another session; the workflow line confirmed by reading).
  - ADR-083: an unfinished run's record holds one thing more than "nothing else".
  - ADR-086: "the findings fixed, set aside, and new" of decision 4 was never built, and nothing says why (backlog
    0763); "keeps every run" is the newest 100.
  - ADR-100: the crash file is written in `main.rs`, not in the file Governs named, so the code that decides what a
    crash file holds was governed by nothing.
  - ADR-119: one entry gives V4.4.3 for the WebSocket's made-up session; the code and ADR-118 say V4.4.4.
  - ADR-123: the session lifetime is also read from a duration string such as `"7d"` (#2124, 16 October).
  - ADR-133: a signed AC.4.1 entry from before the reviewer question is never asked about again, though the record
    and the report both say `sv review` asks (backlog 0762). Read from the code, not run.
  - ADR-143: a line of framework guidance can be tied only to a code rule, not to the three kinds the Decision names.
  - ADR-145: a Rust receiver named plainly `runtime` is not matched, though the record lists it (backlog 0764).
  - ADR-147: V10.6.1's finding is for every response type outside the three allowed, wider than "holding `token`".
  - ADR-156: a *needs attention* finding in the export names a count of findings, not the findings (backlog 0754);
    and the export needs a home folder the image does not have (backlog 0753).
  - ADR-157: Checkov asks `pypi.org` for its newest version under `cv check` (backlog 0749; the call was read in
    Checkov 3.4.6's package by this session, not run).
- **Matched in what it decides, and given an entry for a smaller thing:** ADR-027 (two starts of `curl` that only ask
  its version do not carry the flags; tests moved), ADR-028 (the MCP server offers one prompt more, ADR-066's),
  ADR-035 (three preflight looks never named), ADR-039 and ADR-047 (a sentence in Alternatives overtaken by a later
  decision), and, for Governs alone, ADR-109, 110, 114, 117, 121, and 130.
- **Matched, no entry:** of the 77 read whole this week, ADR-015, 024, 030, 031, 033, 037, 038, 042, 044, 045, 046,
  048, 049, 058, 060, 063, 064, 065, 067, 068, 069, 070, 071, 072, 073, 074, 075, 078, 079, 087, 088, 095, 097, 103,
  105, 107, 112, 118, 120, 124, 125, 126, 134, 135, 137, 140, 142, 144, 150, and 152. Three small things were seen
  and left, each covered elsewhere: ADR-024 quotes words that now sit above `answers_level` (its 20 October entry
  names that function); ADR-038's "at most four" requests is ADR-027's count, five with `--api`; and ADR-060 is right
  while two pages it governs are behind it (backlog 0765). Of the 68 read whole last week, every one but ADR-080 and
  ADR-157: nothing they govern changed.
- **Governs lists, added to today,** each with a file or a named part that carries the decision and that no record
  listed: ADR-029 (`probe_verdict.rs`, `baseline.rs`), ADR-035 (`preflight/test_runner.rs`, `unset_keys.rs`), ADR-041
  (`report_folder.rs`, `lib.rs::claim_report_folder`, `same_file_tests.rs`), ADR-057 (`main.rs::cmd_dashboard`),
  ADR-083 (`main.rs::keep_unfinished`), ADR-086 (`crash_notes.rs`), ADR-100 (`main.rs::write_crash_file`), ADR-109
  (`loop_dodging.py`), ADR-110 (`look_away.rs`), ADR-114 (two named parts of `assemble.rs`), ADR-117
  (`capabilities_word.rs`), ADR-119 (`burst.rs`), ADR-121 (`review/ticks.rs`), and ADR-130 (`last_resort.rs`). Parts
  of the two busiest files are named parts (ADR-103), so only a change to a line with that name asks. **Not added,**
  and listed for the owner below: `crates/sv-scan/src/lib.rs` for ADR-015 and ADR-031, which carries both and is
  governed by no record, and the files that another record already reaches.
- **The fence page** (`docs/ARCHITECTURE.md`, "The fence") gained one sentence: Checkov's request to `pypi.org`
  under `cv check`, until backlog 0749 mends it.

*Decisions with no record.* None was made in the week's code, there being none. What the reading of older records
turned up:
- **The session lifetime read from a duration string** (#2124, 16 October): it widens what can become a finding. Its
  reason is in backlog 0612; on ADR-123 from today.
- **Decision 4 of ADR-086 built by half:** the owner chose it on 10 October, and the findings half is not on the
  dashboard. The reason is not written anywhere this review could find, so none is written (backlog 0763).
- **A framework line tied only to code rules** (ADR-143), and **`runtime` left out of the Rust pattern** (ADR-145):
  each record and its code merged in one pull request and disagreed from the first day. Neither reason is written.
  The first is the stricter reading and is recorded as built; the second is backlog 0764.
- The week's twelve backlog items (0748 to 0759) are findings and suggestions, not decisions. 0750 puts three options
  to the owner about compose files that use an anchor; nothing is decided there yet.
- Still open from the fifth and ninth reviews, the owner's, with reasons not written anywhere: turning off
  Cloudflare's Bot Fight Mode, `[[left-out]]` tried and taken back, the "as recommended" answers on 0550, 0602, 0589,
  0590, 0515, 0603, and 0604, and the ruleset's code-scanning rule, the v1 tags' ruleset, and "dismiss stale reviews".

*Lag, merge of the change to the record.*
- **The week's own pull requests wrote no record and no entry,** apart from the ninth review's (#2559), whose lags
  are in 0742. So there is no figure for the week's building.
- **This review's entries are old drift, found late: 34 to 53 days.** By the pull request that made each change,
  dated from the history: ADR-036 (#1126) and ADR-041 (#1024), 8 October, 53 days; ADR-028 (#1318) and ADR-035's build
  step (#1187), 9 October, 52; ADR-055 (#1410), ADR-057 and ADR-083 (#1350), and ADR-100 (#1399), 10 October, 51;
  ADR-083's second fact and ADR-086 (#1438 and the names-and-sizes build), 11 October, 50; ADR-025 (#1855), ADR-029
  (#1861), and ADR-035's test runner (#1942), 14 October, 47; ADR-123 (#2124), 16 October, 45; ADR-156 (#2387),
  27 October, 34. ADR-133, ADR-143, ADR-145, and ADR-147 disagreed with their code from the pull request that wrote
  them (23 and 24 October), 37 and 38 days.
- **The two entries from the week's findings:** ADR-157, 9 days after #2456 and 7 after backlog 0749 measured it;
  ADR-080, 46 days after the 15 October build and 7 after backlog 0748 measured it.
- These long figures are the cost of the reviews of 26 October to 23 November reading only the records a week's
  changes touched: a record nobody's pull request touches is read by nobody until a quiet week.

*"Unchanged, because" lines.* One of the week's three pull requests used one: #2559 on ADR-154, for two sentences of
the fence page about `cv` and `av`. Read against the diff; it is true and passes nothing over. The other two changed
only backlog items and owed none.

*Requirement ids.* Every id cited by ADR-015 to ADR-159 exists in `data/frameworks`: 255 distinct ids in 856
citations, against the 825 ids the four files hold, by a script this session (it counts every mention, so the
figures are not the ninth review's 262 in 401). The helpers read the text of each id their 77 records cite. One is
wrong (ADR-119's V4.4.3, above). None other fits poorly enough to report; ConfigVet's four are still backlog 0745.

*Could not be checked from here.* The registry (backlog 0748's digests) and a sandboxed run of Checkov (0749): both
rest on the other session's measurements, with the workflow line and Checkov's package read here. The Environments,
secrets, the App's permissions, the other repositories' rulesets, and what stackvet.dev serves, as before. No test a
record names was replayed with its guard removed. Windows behavior. Figures measured on a past day (sizes, timings,
trial results) were taken as history.

*Filed by this review:* 0762 (the AC.4.1 entry that is never asked about again), 0763 (ADR-086's unbuilt half),
0764 (`runtime` and ADR-145), and 0765 (four comments and a guide page behind the code).

*Checks.* `cargo fmt --all --check`: clean. `cargo clippy --all-targets -- -D warnings`: clean. `python3
tools/adr_check.py --self-test`: ok; on this pull request, nothing owed, with its one line for ADR-154. `cargo test
--workspace --no-fail-fast` (Linux cloud container, no Docker, no outside network), begun at the claim's commit, which
is `b9a3378` and this item's file: 388 `test result` lines, 4,869 passed, 3 failed, 1 ignored. Two are the `sv probe`
tests that need an outside address, the same container-only failures as the fifth to ninth reviews. The third,
`the_listing_names_the_commit_sv_was_built_from`, was this session's own doing: it moved the branch to the merged
claim while the run was going, so the commit the test read was not the one `sv` was built from. Run again by itself
with the branch still, its file passed (14 of 14). Tests that start an app took the honest-absence path, there being
no Docker. The run was not repeated whole after the records were edited.
One fault was this review's own, caught by CI and not by the runs above: the entry on ADR-083 first named a field of
the record in backticks, and `decision_records` reads a backticked name with three underscores as a test's name and
found no such test. The entry now names it in words. `decision_records` (7) and `backlog_board` (4) pass after it.

**For the owner to decide:**
- (1) Backlog 0763: is "the findings fixed, set aside, and new" still wanted on the dashboard's build-loop section?
  You chose it on 10 October and it was not built; no reason is written.
- (2) Backlog 0762: should `sv review` ask "who reviewed it" once more for an AC.4.1 entry you signed before the
  question existed (you would sign it again), or should the report stop saying that it asks?
- (3) Backlog 0764: should the Rust dynamic-code rule read a receiver named plainly `runtime`, as ADR-145 says, or is
  leaving it out deliberate?
- (4) Backlog 0748 and 0749, filed by the pipeline's session: the amd64 image has no signed statement of its own, and
  Checkov makes a request under `cv check`. Both are now said on their records and neither is mended. 0748 needs a
  change to a workflow, which waits for your review whoever writes it.
- (5) `crates/sv-scan/src/lib.rs` carries ADR-015's and ADR-031's decisions and is governed by no record. Adding it
  whole would make every change to a busy file owe two lines; named parts would be the ninth review's point (5)
  again. Not done here.
- (6) How the review reads. This week's entries were 34 to 53 days late because, from 26 October, each review read
  whole only the records its week's changes touched. A fixed share of the untouched records each week (a fifth, say)
  would bound that at five weeks without the cost of reading all 145 every Monday. This review cost four helper
  agents and about an hour.
- (7) Still open from the ninth review: its points (1) to (6), none answered in the week.
