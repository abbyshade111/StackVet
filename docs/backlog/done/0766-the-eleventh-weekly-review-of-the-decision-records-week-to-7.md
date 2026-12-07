# The eleventh weekly review of the decision records (week to 7 December 2026)

**Status:** done, 7 December 2026

The scheduled routine "Weekly decision-record review" (Monday 7 December 2026). Procedure: 0091 and `docs/adr/README.md`,
"When a record is written, and how it stays true". The tenth review is 0761.

**Claimed 7 December 2026 by session stackvet-weekly-adr-11** (the scheduled routine), in its own pull request, merged
before the review begins to write. Branch `claude/exciting-gates-2r8txf`.

**Review of 7 December 2026.** Every record, ADR-015 to ADR-159 (145; no record was added in the week, and the index
lists all 145), against `main` at `be08500` and the week's 28 first-parent merges since the tenth review's own
(#2572): seven by sessions (#2575, #2576, and #2588 to #2594), three nightly CI records (#2574, #2577, #2578), and
seventeen by Dependabot (#2562 to #2569, #2579 to #2587), with this review's claim (#2595) after them. Four of the
sessions' pull requests built the findings of the ninth review (0743, 0744, 0747, 0753), one moved a library past an
advisory (0760), and two linked the logo to stackvet.dev.

*How it was read.* The week's diff, `b72576f..be08500`, was put through `tools/adr_check.py` with no description, which
named the twelve records whose Governs lists it touches (ADR-019, 020, 051, 058, 062, 077, 081, 089, 090, 111, 154,
and 157); with the five records the week changed (ADR-021, 043, 127, 156, and 159), that is seventeen. Each of the
seventeen was read against the change that touched it: the five entries of 4 December line by line against the code
they describe, and the twelve at every passage that names what moved (a pin, a version, a dependency, a sentence of
the fence page). The other 128 were read whole by the ninth or tenth review, within the last fourteen days, and
nothing they govern changed since; they were not read again here, and stand on that reading, the reference test, and
the id check. No helper agents were used.

*One line per record.*
- **Did not match, and given a dated entry today** ("Later, 7 December 2026 (the eleventh weekly review)"):
  - ADR-019: the helper images' pins moved again (#2562, #2564, #2581): `headless-shell` 159.0.8154.13 and Mailpit
    v1.34, which ADR-128 lets a Dependabot pull request do without a line. The decision is unchanged.
  - ADR-043: `curve25519-dalek`, under the signing library, is 5.1.0, past RUSTSEC-2026-0620 (#2589). The decision is
    unchanged; the record had not said so.
- **Matched in what it decides; Governs was missing the file that now carries it, added today, each with an entry:**
  - ADR-021: `crates/sv-check/src/oidc/metadata_crash_tests.rs`, the test that holds the 4 December entry (a crash on
    the wrong-issuer sign-in is not a refusal).
  - ADR-043: `crates/av-cli/src/checkpoint_passphrase_tests.rs`, the test that holds `av checkpoint`'s wiped passphrase.
  - ADR-156: `Dockerfile::useradd` and `tools/image_smoke.py::oscal`, named parts (ADR-103). The 4 December entry
    rests on the image's user having a home folder; a change that took it away asked ADR-062 and ADR-081, whose
    decisions are the name and the Action, and not this record. `tools/image_smoke.py` is a code-owned file; only the
    record names it, and the file is not changed.
  - ADR-159: `crates/av-cli/src/checkpoint_trust_tests.rs`, the test that holds the 4 December entry on `av checkpoint`
    saying it trusts the key. The entry also notes that `av`'s dependency test now lists six, where the ninth
    review's note says five.
- **Matched, no entry:** ADR-127 (its 4 December entry is the code in `metadata.rs`, read line by line); ADR-020
  (`zeroize` in `av-cli`, and the C# grammar 0.24 on the same line of `Cargo.toml`); ADR-051 and ADR-111 (CodeQL's
  action pins); ADR-058 (`docs_page.py` skips a linked logo); ADR-062 and ADR-081 (the `Dockerfile`'s base image and
  its user; `action.yml` still passes `HOME=/tmp`, which still works); ADR-077 (only `fuzz/Cargo.lock` moved); ADR-089
  (`texttable` 1.7.4 in the py7zr requirements, which the record names without a version); ADR-090
  (`finish_returning` in `oidc.rs`; no credit in its list changed); ADR-154 and ADR-157 (the fence page's one sentence
  on `av checkpoint`, now true). Of the 128 not touched, every one: nothing they govern changed.
- **One comment behind the code, mended here:** the module comment of `crates/sv-check/src/oidc/metadata.rs` listed
  V10.5.3's outcomes and not the new one, a server error on the sign-in's return. It now does. A comment only; no
  code changes.

*Decisions with no record.* None that needs one.
- The week's three owner's choices, each asked with a recommendation (0743: `av checkpoint` says so; 0744: a 500 is
  not assessed; 0753: the image gets a home folder), and 0747's new dependency, are each on a record in the pull
  request that built them.
- **Two new indirect packages, by Dependabot:** `zip` 9.1.3 to 9.8.2 (#2587) brought `constant_time_eq` and, through
  `zeroize`'s derive, `zeroize_derive` into the lock. ADR-128's Consequences name this case ("a new indirect one ...
  passes"), so it is as decided, and said here so it is seen.
- **The C# grammar 0.23 to 0.24** (#2568), a move that may change what a rule matches, since 0.x minor versions may
  break. It asked, as a `Cargo.toml` line does, and gave lines for ADR-020 and ADR-077 resting on the full test suite,
  C# rule queries among them. Its release notes were not read here (ADR-128 says the weekly review is where they
  are read): no network to crates' sources but the registry, which holds no changelog for it. The rule tests passing
  is the evidence there is.
- The logo links (#2575, #2576) were the owner's request, and change nothing that counts as a decision. Closing 0741
  as a passing outage (#2590) is a done note.

*Lag, merge of the change to the record.*
- **The week's own entries: 0 days, all six.** ADR-021 and ADR-127 (#2593), ADR-043 and ADR-159 (#2592), ADR-159
  (#2591), and ADR-156 (#2594) were each written in the pull request that made the decision, merged in the first
  hours of 5 December UTC and dated 4 December. Every entry the week's building owed was written with it.
- **This review's entries:** ADR-043's, 2 days after #2589 (5 December); ADR-019's, 3 to 5 days after the pin moves
  (#2581 on 4 December, #2562 and #2564 on 2 December), which ADR-128 means no pull request writes; the four Governs
  additions, 2 days after the pull requests that wrote the tests (5 December).

*"Unchanged, because" lines.* Six of the week's pull requests used them, ten lines in all: #2594 (ADR-062, ADR-081),
#2593 (ADR-090), #2592 (ADR-020), #2591 (ADR-043, ADR-154, ADR-157), #2575 (ADR-058), and #2568 (ADR-020, ADR-077).
All ten were read against their diffs. Each is true, and none passes a decision over: where a decision was made, the
same pull request wrote it on another record. Two small things: #2593's line says V10.5.3's credit "stays checked in
part as that record says" of ADR-090, which does not name V10.5.3 (ADR-127 does, and was changed in the same pull
request); and #2594's two lines were true, and were the reason nobody saw that the record the change mattered to,
ADR-156, did not govern the line, mended above. Sixteen of the seventeen Dependabot pull requests were pin-only and
owed nothing (ADR-128); #2568 asked.

*Requirement ids.* Every id cited by ADR-015 to ADR-159 exists in `data/frameworks`: 253 distinct ids in 867
citations (ASVS, AISVS, its Appendix C, and the Secure by Design checklist), by a script this session. The one id the
week's entries cite, V10.5.3, was read: the client must reject metadata whose issuer does not match, which is what the
check starts a second copy to test.

*Could not be checked from here.* The image was not built or run (no Docker here); the new smoke step ran in #2594's
`image` job. The C# grammar's release notes (above). Whether the released `sv` used `curve25519-dalek`'s AVX-512
backend, as #2589 says. No test a record names was replayed with its guard removed; the week's three pull requests
that built a guard each say they did. Windows behavior.

*Filed by this review:* nothing. The one comment it found behind the code is mended in this pull request.

*Checks.* `cargo fmt --all --check`: clean. `cargo clippy --all-targets -- -D warnings`: clean. `python3
tools/adr_check.py --self-test`: ok; on this pull request, nothing owed, with its one line for ADR-127. `python3
tools/backlog.py --check`: passes. `cargo test --workspace --no-fail-fast` (Linux cloud container, no Docker, no
outside network), begun at the claim's commit (`9a6af28`), before the records and the comment were edited: 388 `test
result` lines, 4,875 passed, 2 failed, 1 ignored. The two are the `sv probe` tests that need an outside address
(`an_address_that_cannot_be_reached_exits_2_and_one_that_answers_exits_0` and
`an_address_that_answers_is_told_what_to_fix_what_held_and_what_could_not_be_settled`), the same container-only
failures as the fifth to tenth reviews. Tests that start an app took the honest-absence path. The run was not repeated
after the edits, which are records, this item, and one comment; `decision_records` and `backlog_board` run in this
pull request's CI.

**For the owner to decide:**
- (1) The tenth review's points (1) to (7) are all still open, none answered in the week: 0763 (ADR-086's unbuilt
  half), 0762 (the AC.4.1 entry never asked about again), 0764 (`runtime` and ADR-145), 0748 and 0749 (the amd64
  image's signed statement; Checkov's request under `cv check`), `crates/sv-scan/src/lib.rs` governed by no record,
  and how much of the untouched records a review reads each week. Their reasons are as 0761 gives them.
- (2) A C# grammar move like #2568's may change what `sv`'s C# rules match, and the tests are the only check on it;
  ADR-128 says the weekly review reads the release notes of such a move, which a session here cannot reach for a
  crate. Should a 0.x grammar move instead be held for a person, as Node's major is (ADR-128, "kept out in the
  configuration")? Nothing is changed here.
