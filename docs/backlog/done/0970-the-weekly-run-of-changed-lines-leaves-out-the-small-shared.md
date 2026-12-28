# The weekly run of changed lines leaves out the small shared pieces where one wrong line gives a wrong report quietly

**Status:** done, 28 December 2026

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

**Done note, 28 December 2026.** The widened workflow went to `main` in pull request 2978 and was started by hand
the same day (https://github.com/abbyshade111/StackVet/actions/runs/52213880161).

- **How long it took.** `status-of` 4 minutes; `applicability`, `resolve`, and `av-cli-seal` 3 minutes each; the four
  parts of `sv-core` 50 to 70 minutes; the twelve of the seals in `sv-check` 48 to 82 minutes. The trial had reckoned
  about two hours for those last two.
- **What it found in the new parts.** Of 408 changes, 287 were noticed, 67 were not, and 54 do not compile: `sv-core`
  82 tried, 73 noticed, 1 not, 8 do not compile; `applicability.rs` 52, 38, 3, 11; `resolve` 17, 12, 0, 5; `av-cli`'s
  `seal.rs` 9, 5, 2, 2; the seals in `sv-check` 248, 159, 61, 28. The tests of `sv-check`, `sv-report`, and `av-cli`
  passed unchanged on the runner, which the trial could not show. The 67 are filed by file: backlog 0977 (`seal.rs`,
  29), 0978 (`report_seal.rs`, 26), and 0979 (the other 12). The one to read first is in 0977: the seal comparison's
  `|` changed to `^`, in both places it is written, and no test noticed.
- **The run did not end green, and this item does not claim it did.** Every new part ran. Two of the six old parts of
  `av-record`, the first and the third, lost their runners ("The hosted runner lost communication with the server"),
  and did so again when those two alone were run a second time, both after 123 minutes. So the list was not whole and
  the run is red, as ADR-170 says it should be. The other four took 153 to 226 minutes, where they took 56 to 76 two
  days before. That is backlog 0980, and the weekly run will likely be red until it is settled. The survivors in
  `av-record` were not filed again here: they belong to the items the first run filed.
