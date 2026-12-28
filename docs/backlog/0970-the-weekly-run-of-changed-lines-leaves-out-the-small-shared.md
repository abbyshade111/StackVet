# The weekly run of changed lines leaves out the small shared pieces where one wrong line gives a wrong report quietly

**Status:** claimed by Mac session mutants-wider, 28 December 2026

**Asked for,** by the owner on 28 December 2026, who agreed to the plan's order: widen the weekly run (ADR-170) to
the small pieces `sv`, `cv`, and `av` share, then file the further ideas as items of their own.

**What happens.** Each week `cargo mutants` changes one line at a time in `status_of` and the `av-record` crate and
lists the changes no test noticed (ADR-170). Other small pieces decide what a report says just as much, and nothing
does the same for them:

- `crates/sv-core`, whole: `Tier`, `Severity`, `Secret::redact` (in `finding.rs`), and `verified.rs`.
- `bucket` in `crates/sv-frameworks/src/applicability.rs`: which requirements apply.
- `resolve` in `crates/sv-manifest/src/lib.rs`, and `resolve_after_run`, which it hands its work to: what the owner
  claimed, set against the code.
- The seals and what verifies them: `crates/sv-check/src/seal.rs`, `report_seal.rs`, and `owner_seals.rs`, and
  `crates/av-cli/src/seal.rs`. A `verify` changed to always answer yes is the survivor to look for.

**What to do.**

1. Trial first, as ADR-170 did: count each target's changes with `cargo mutants --list`, time one change on the
   smallest, and choose the number of jobs and a floor for each part from that arithmetic.
2. Add the parts to the `change` matrix and to the `list` job's loop in `.github/workflows/mutants.yml` (the two
   lists must match), and extend `crates/sv-cli/tests/mutants_workflow.rs` to hold the new parts, pins, and floors.
   Break each new guard once and see the test go red.
3. Decide what "its own crate's tests" costs here: a line in `sv-core` or `sv-frameworks` that only a test in another
   crate holds is listed as a survivor. Either accept that and say so, or hand `cargo mutants` the other crates'
   tests for the small crates if the trial shows the time allows.
4. The workflow is a code-owned file, so a session on the owner's Mac opens the pull request as the sessions' GitHub
   App, and it waits for the owner's approving review.
5. Once merged, start one run by hand, read the list, and file the survivors by file (one item for each file with
   eight or more, one for the rest), as backlog 0881 did. The done note says how long it took and what it found.

**The record.** A dated "Later" entry on `docs/adr/ADR-170.md`, proposed with this claim and made accepted in the
pull request that builds it, with what the trial showed.

**Built, 28 December 2026, not yet done.** The workflow has nineteen more parts, held by
`crates/sv-cli/tests/mutants_workflow.rs`, and ADR-170's "Later" entry of 28 December 2026 is accepted and says what
the trial showed. Three things the trial found: `sv-core` has no tests of its own, so its changes are tested by
`sv-check`'s and `sv-report`'s tests, which are run unchanged first; `sv-check`'s tests need `py7zr`, which the
workflow now installs pinned; and the tool, handed other crates' tests, reckons its time limit from none, so the
limit is stated. The workflow is a code-owned file, so the pull request waits for the owner's review. What is left:
start one run by hand once it is on `main`, read it, file the survivors by file, and write the done note.

