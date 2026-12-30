# The weekly run of changed lines does not reach the code that decides what ConfigVet concludes

**Status:** done, 30 December 2026

**Asked for,** by the owner on 28 December 2026, as one of six ideas to file for a later session; the session that filed
them was asked not to build them.
Each is a new kind of check on the products, so it needs a decision record of its own when it is built (a dated
"Later" entry on `docs/adr/ADR-170.md`, or a new record where it is not the weekly run).

**Order,** by the owner's word of 28 December 2026: after 0970.

**What happens.** The weekly run (`.github/workflows/mutants.yml`, ADR-170) changes one line at a time in code that
decides what `sv` and `av` report. Nothing does the same for `cv`. Four places decide what ConfigVet concludes:

- `crates/cv-rules/src/outcome.rs`: what a rule's result is.
- `crates/cv-live/src/judge.rs` and `crates/cv-live/src/cloudflare_judge.rs`: what a hosting account's answers mean.
- The one `Client` in `crates/cv-live/src/lib.rs`: its limits and its checks on redirects are the fence around the
  only crate that reaches a hosting account. A limit or a redirect check changed to always pass is the survivor to
  look for.

**What to do.** As backlog 0970 did: count each target's changes with `cargo mutants --list`, time one, choose parts
and a floor for each, add them to the `change` matrix and the `list` job's loop, and hold them in
`crates/sv-cli/tests/mutants_workflow.rs`. Read 0970's done note first for what the trial there showed about a crate
whose lines are held by another crate's tests. The workflow is a code-owned file, so a session on the owner's Mac
opens the pull request as the sessions' GitHub App. After the merge, start one run by hand and file the survivors by
file.

**Built,** 30 December 2026 (ADR-170, Later). One part, `cv-judges`, with a floor of 60, and a test that every file the
workflow names is there. What its trial missed is backlog 1062. **Left to do after the merge:** one run started by hand.
