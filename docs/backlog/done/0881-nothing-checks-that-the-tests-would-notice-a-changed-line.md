# Nothing checks that the tests would notice a changed line

**Status:** done, 26 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 4). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it needs a new tool in CI
and a workflow, and the owner's word on the time it takes.

**What happens.** The rule here is to break a guard and watch what goes red. It is done by hand, for the lines a
session thinks of. `cargo mutants` does the same for every line, and was not run.

**What to do.** A weekly run of `cargo mutants` over `status_of` and `av-record`, which decide what a report
concludes, with the surviving changes filed as items.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: yes, as a weekly run only, never on every pull request. The run is a
workflow, a code-owned file, so a session on the owner's Mac opens that pull request.

**Claimed, 26 December 2026.** The plan is `docs/adr/ADR-170.md`, proposed with this claim: a workflow of its own,
weekly and by hand, a pinned `cargo mutants`, limited to `status_of` and `av-record`, with the survivors listed in the
job's summary and an uploaded file, and nothing written to the repository.

**Built, 26 December 2026, not yet done.** The workflow is `.github/workflows/mutants.yml`, held by
`crates/sv-cli/tests/mutants_workflow.rs`; ADR-170 is accepted and says what the trial showed. It is a code-owned
file, so the pull request waits for the owner's review. What is left: start one run by hand once it is on `main`,
read it, file the survivors by function or file, and write the done note with how long the run took and how many
survivors it listed.

**Done, 26 December 2026.** The workflow merged in pull request 2941, opened as the sessions' GitHub App and approved
by the owner. One run was started by hand on `main` and read:
https://github.com/abbyshade111/StackVet/actions/runs/52000916887.

- **How long it took:** 1 hour 16 minutes. `status_of` took under 5 minutes; the six parts of `av-record` took 56 to
  76 minutes each.
- **What it listed:** 529 survivors out of 3,402 changes tried (2,692 caught, 37 past their time, 144 that do not
  compile). None is in `status_of`. All 529 are in `av-record`.
- **Filed:** backlog 0944 to 0962, by file. A session, or the owner, files what later runs list; the workflow files
  nothing and writes nothing to the repository (ADR-170).
- **Not verified:** whether the weekly schedule fires (the first Monday is 28 December 2026). The survivors were not
  read one by one, and the uploaded file `mutants` was not opened: the list was read from the jobs' logs, whose
  counts agree with each job's total.
