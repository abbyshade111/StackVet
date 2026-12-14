# The twelfth weekly review of the decision records (week to 14 December 2026)

**Status:** done, 14 December 2026

The scheduled routine "Weekly decision-record review" (Monday 14 December 2026). Procedure: 0091 and
`docs/adr/README.md`, "When a record is written, and how it stays true". The eleventh review is 0766.

**Claimed 14 December 2026 by session stackvet-weekly-adr-12** (the scheduled routine), in its own pull request
(#2780), merged before the review began to write. Branch `claude/exciting-gates-4uxzsl`.

**Review of 14 December 2026.** Every record, ADR-015 to ADR-163 (149; four were added in the week, and the index
lists all 149), against `main` at `a413687` and the week's 180 first-parent merges since the eleventh review's own
(#2596): 170 by sessions, five by Dependabot (#2740 to #2744), four nightly CI records (#2597, #2598, #2626,
#2723), and this review's claim (#2780) after them. The busiest week this review has seen: 945 files changed, 68,744
lines added. The work was AgentVet (backlogs 0768 to 0812, most of the week), ConfigVet (0733 to 0757, 0776), the
ninth, tenth, and eleventh parts of backlog 0625 (eight new level 3 probes) and its fourth part (the signaling
probe, on hold since October), `sv audit --out` (0758), the seal and the OSCAL and SARIF exports moved into shared
crates (0735, 0754), version 0.4.0 (#2686), and the fixes the ninth to eleventh reviews asked for (0748, 0749,
0762, 0763, 0764, 0765).

*How it was read.* The week's diff, `681705b9..a413687`, was put through `tools/adr_check.py` with no description:
it names 89 records whose Governs lists the week touches. The 20 record files the week changed were read as a diff,
entry by entry (122 new "Later" entries and four new records), and each new entry's claim was read against the code
it names wherever the claim could be settled from here. For the 89, the changed lines in each record's governed
files were counted and the largest read: ADR-159 (8,618 changed lines of source in its governed files), ADR-157
(5,787), ADR-122 (1,855), ADR-156, ADR-161, ADR-162, ADR-163, ADR-149, and the shared files most of the rest hangs
on (`crates/sv-cli/src/assemble.rs`, `crates/sv-manifest/src/lib.rs`, `crates/sv-check/src/signed_in/mod.rs`). The
records the week did not touch at all were read whole by the ninth, tenth, or eleventh review, and nothing they
govern changed since; they were not read again here, and stand on that reading, the reference test, the Governs
check below, and the id check. No helper agents were used.

*One line per record.*
- **Did not match, and given a dated entry today** ("Later, 14 December 2026 (the twelfth weekly review)"):
  - **ADR-019:** the helper images' pins moved again on 11 December (#2741, #2742): `chromedp/headless-shell`
    160.0.8171.0, and a new digest for Mailpit under the same tag v1.34, where the eleventh review's entry names
    159.0.8154.13 and the older digest. ADR-128 means no pull request writes this; the weekly review does. The
    decision, helper images pinned by digest with nothing pulled at run time, is unchanged.
- **Matched in what it decides; Governs was missing a file that carries or holds it, added today, each with an
  entry:**
  - **ADR-153:** `crates/sv-frameworks/src/home.rs`, the one function the owner's choice of 10 December put every
    reader through (the key folder, the board link, history, `av`'s records, Claude Code's transcripts, and the MCP
    server's home folder), and the three test files that hold it. The pull request that built it (#2662) gave
    sixteen records an "unchanged, because" line, each true of its own file and each saying that it now finds the
    folder by the shared rule — and no record governed the shared rule itself. A change to that one file would have
    asked nobody, while moving where every key, every record, and the history file are kept. This was the week's one
    real gap.
  - **ADR-032:** `crates/sv-check/src/git_nothing_is_fetched_tests.rs`, the test that holds every reader in
    `git.rs` to fetching nothing and to running no program the app's repository names. It is named in the record's
    21 November entry, was in no Governs list, and the week's two new entries (a commit named in a transcript, and
    the hook's question to git) both rest on it. Added 21 November, so this one is 23 days late, and the ninth,
    tenth, and eleventh reviews each passed over it.
  - **ADR-037, ADR-099, ADR-145, ADR-156:** the one test file each that holds its 10 December entry
    (`crates/sv-cli/tests/requirements_lock_names.rs` from #2657, `crates/sv-cli/tests/left_out_kinds.rs` from
    #2671, `crates/sv-check/src/ast/rust_runtime_receiver_tests.rs` from #2664, and
    `crates/sv-cli/tests/oscal_findings.rs` from #2677).
  - **ADR-149:** `crates/sv-manifest/src/signaling_tests.rs`, the manifest's own test of the `signaling` entry. The
    record's narrowing of 13 December, so that a change elsewhere in the shared files it names owes it nothing,
    stands; this adds a test and takes nothing away.
  - **ADR-157:** two test files that hold its 9 and 10 December entries (`crates/sv-yaml/src/marking_tests.rs` from
    #2607, the YAML marking that makes an anchored compose file read in part, and
    `crates/sv-report/src/outside_sv_tests.rs` from #2651, one finding shown in full on a report that is not sv's
    own).
- **Matched, no entry needed, of the records the week changed:** ADR-018 (its two entries of 10 December, read
  against `Adapter::unsuccessful_when_found`, which only a `cv` adapter sets, so what `sv` counts is as the entry
  says, and against `Listing::links_not_followed`, which the outside tools' families now use); ADR-034 (the seal's
  one home in `sv_check::report_seal`, with `sv-cli`'s wrappers kept); ADR-080 (each platform's image signed as the
  combined image names it, read against `.github/workflows/rust.yml`); ADR-086 (the findings half of decision 4,
  built; the dashboard gained it); ADR-122 (23 entries, the hook record); ADR-133; ADR-149 (taken off hold and
  built: its "As built" is honest about five ways the build differs from the Decision, narrows its own Governs, and
  lists fifteen faults put in one at a time with what caught each); ADR-158 (Auto-fix and the App's pull requests);
  ADR-159 (63 entries, the last of them the standing set's first session recorded from a real run, whose cut-down
  files this review read: the person's address, the account's id, and the organization's id are each the
  placeholder the entry says they are, and the only address left in the set is a `noreply@` one); and the four new
  records ADR-160 to ADR-163, each accepted in the pull request that built it, each with its "As built" section.
- **Matched, of the 89 whose governed files the week touched and whose records it did not change:** every one. The
  ones that could have hidden a decision were read closely: ADR-019 and ADR-025 against the new WebSocket script in
  the sidecar (the fence and the run's end hold — it talks only to the app's copy on the fenced network, through
  BusyBox's own commands, and each connection now ends in about two seconds instead of waiting out the 15-second
  limit); ADR-154 against `av`'s new pass-through over HTTP (recorded on ADR-159, 11 December, and the fence page in
  `docs/ARCHITECTURE.md` says it: one connection, to an address on this computer, typed by the owner); ADR-062 and
  ADR-081 against the base image's moved digest, which neither record names; and ADR-043 against `av checkpoint`,
  unchanged in the week.
- **Matched, of the rest:** nothing they govern changed.

*Decisions with no record.* None that needs one.
- Every decision the week made is on a record written in the pull request that made it: 115 of the 180 pull requests
  changed a record, 79 of them alongside code in the one pull request, and 36 wrote the record first (a claim's
  proposal, or the owner's words written down before the build). Four records were added, ADR-160 to ADR-163, and
  122 dated entries, most of them on ADR-159 (63), ADR-122 (23), and ADR-157 (20).
- **No new dependency.** `Cargo.lock` gained and lost no package in the week. `crates/cv-cli/Cargo.toml` gained
  `boon` as a dev-dependency, which `sv-cli` already used, and `crates/cv-live/Cargo.toml` gained `sv-frameworks`, a
  workspace crate; both are covered by their pull requests' lines for ADR-020 and ADR-077. Dependabot moved five
  pins and brought nothing new.
- **A test-only guard, considered and not recorded:** `sv_frameworks::scratch` (backlog 0813) makes every test's
  scratch folder remove itself when the test is done. It changes nothing `sv` writes into anybody's folder at run
  time, nothing it runs or connects to, and no bar for evidence, so it needs no record of its own. Said here so it
  is seen: it is the one thing the week added under `crates/` that no record governs, by choice.
- **Version 0.4.0** (#2686) changes the workspace's version number and nothing else; its two lines for ADR-020 and
  ADR-077 are true.

*Lag, merge of the change to the record.* **Nothing came late.**
- **The week's 122 entries and four records: 0 days.** Each was written in the pull request that made its decision,
  or ahead of it in the claim. Eight pull requests wrote a record as `proposed` in the claim and made it accepted
  the same day with the build (ADR-160 with #2675, ADR-161 with #2748, ADR-162 with #2752, ADR-163 with #2756, and
  the entries ADR-122 and ADR-159 carry for backlogs 0777, 0797, 0799, and 0806).
- **ADR-149 led its build by 50 days:** proposed 24 October 2026, accepted 13 December 2026 in #2761, the pull
  request that built it, after the item came off hold. The record waited for the build, not the other way round.
- **This review's own entries:** ADR-019's, 3 days after the pin moves of 11 December, which ADR-128 means no pull
  request writes; the Governs additions, 3 to 5 days after the pull requests that wrote their files (#2607 and #2651
  on 10 December; #2657, #2662, #2664, #2671, and #2677 on 10 and 11 December; ADR-149's test with its build on 13
  December) — except ADR-032's, 23 days, as said above. A list left behind by a change, in each case, not a
  decision left unrecorded.

*"Unchanged, because" lines.* 70 of the week's 180 pull requests used them, 451 lines in all, the most for ADR-132
(23), ADR-154 (22), ADR-098 (13), and ADR-018, ADR-157, and ADR-115 (11 each). Ten pull requests' lines were read
against their diffs, the ones likeliest to hide something: the four with the longest lists (#2769 with 43, #2761
with 36, #2749 with 26, #2671 with 20), the two that moved shared code under many records (#2662 with 16, #2678 with
13), and four small ones (#2639, #2654, #2686, #2744). Every reason read is true, and one passed a decision over:
#2662's sixteen lines are each true of their own file, and not one of them noticed that the new shared rule they all
now call was in no Governs list (ADR-153, mended above). Two things to say about the rest:
- **#2769's 43 lines are one sentence pasted 43 times** ("only its files' tests changed: their scratch folders are
  now made through the shared guard that removes them"). It is true of all 43, and the change really is test-only,
  across about 460 call sites. But a reason written once and pasted is the one shape that defeats what the line is
  for, which is that somebody reads the record against the change. Nothing here is wrong; it is the pattern to
  watch.
- **The five Dependabot pull requests owed nothing** and gave nothing (ADR-128): every added or removed line in each
  is a pin.

*Requirement ids.* Every id cited by ADR-015 to ADR-163 exists in `data/frameworks`: 267 distinct ids in 973
citations (ASVS, AISVS, its Appendix C, and the Secure by Design checklist), by a script this session, up from 253
in 867 at the eleventh review. The nine the week's new records cite were read against the standard's own text:
V5.2.5, V5.2.6, and V14.2.8 (ADR-161), V14.2.5, V3.5.8, and V3.5.7 (ADR-162), V8.3.2 and V7.5.3 (ADR-163), and
V17.3.2 (ADR-149). Each probe speaks to its requirement, and each is credited in part or not at all as its record
says.

*Governs, checked whole.* Every pattern on every record's Governs list matches a file in the repository (149
records, by a script this session, as `crates/sv-cli/tests/decision_records.rs` does in CI). The other way round,
every file the week added under `crates/`, `tools/`, or `data/` (450 of them) was matched against every Governs
list: fourteen were governed by nothing, and each was read. One was the gap above (`home.rs`), ten are the test
files added to a Governs list today, and three are the test-only scratch guard.

*Could not be checked from here.* No Docker in this container, so nothing that starts the app or an image was run:
the tests that need it took the honest-absence path and said so, and the new signaling test among them ran in
#2761's CI, not here. The image was not built. Windows behavior (the `USERPROFILE` fallback was tried on a Mac with
the settings removed, as ADR-153's entry says, and not on Windows). No test a record names was replayed with its
guard removed by this review; the week's pull requests each say which guards they broke and watched, and ADR-149's
table of fifteen faults is the fullest of them. Whether the two moved helper images behave as before.

*Filed by this review:* backlog 0816, a test of `cv live cloudflare` that reads the computer's own GitHub token, so
it fails wherever one is set. Found while running the suite here, where `GH_TOKEN` is set for `gh`. Nothing left the
computer: the test's stand-in for `curl` answered. Low.

*Checks.* `cargo fmt --all --check`: clean. `cargo clippy --all-targets -- -D warnings`: clean. `python3
tools/adr_check.py --self-test`: ok. `python3 tools/backlog.py --check`: passes. `cargo test --workspace
--no-fail-fast` (Linux cloud container, no Docker, no outside network), begun at the claim's commit (`6f0e231`,
whose tree is `main`'s at `a413687`) before any record was edited: 436 `test result` lines, 5,678 passed, 3 failed,
2 ignored. Two of the three are the `sv probe` tests that need an address outside this container
(`an_address_that_cannot_be_reached_exits_2_and_one_that_answers_exits_0` and
`an_address_that_answers_is_told_what_to_fix_what_held_and_what_could_not_be_settled`), the same container-only
failures as the fifth to eleventh reviews. The third is new and is this review's finding, backlog 0816
(`app_must_be_a_folder_and_is_taken_by_both_providers`). Tests that start an app took the honest-absence path. After
the records were edited, `cargo test -p sv-cli --test decision_records --test backlog_board` was run again: 11
passed, 0 failed. The whole suite was not run again; what changed after it are records, this item, 0816, and no
code.

**For the owner to decide:**
- (1) **The tenth and eleventh reviews' points are nearly all answered.** 0762, 0763, 0764, 0748, and 0749 were all
  built in this week (9 to 11 December), so of point (1) as the eleventh review wrote it, two things are left:
  `crates/sv-scan/src/lib.rs` is still governed by no record, and nothing it governs changed in the week; and the
  standing question of how much of the untouched records a review reads each week.
- (2) **That question is sharper this week than ever.** 180 merges, 122 new entries, 149 records. This review read
  every record the week changed and every record whose governed files it touched, and relied on the ninth to
  eleventh reviews for the rest. At this rate a weekly review cannot read 149 records whole and still read the
  week's work closely. Is "every record the week touched, closely; the rest on the last three weeks' readings" what
  the owner wants the weekly review to promise? If so, 0091's step 1 ("reads every record") should say so.
- (3) **A reason pasted 43 times** (#2769's lines, above) is within the rule and against its purpose. Should a
  sweeping change of that shape owe something else — one reason for the change plus a list of the records it
  touches, say — or is the pasted line fine? Nothing is changed here.
- (4) **The eleventh review's point (2) is still open:** whether a 0.x grammar move like #2568's should be held for
  a person, as Node's major version is. No grammar moved this week, so nothing turned on it.
