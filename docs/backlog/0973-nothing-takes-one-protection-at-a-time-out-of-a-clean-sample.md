# Nothing takes one protection at a time out of a clean sample app to see whether sv stops calling the requirement checked

**Status:** claimed by oscal-lasting-ids session, 30 December 2026

**Asked for,** by the owner on 28 December 2026, as one of six ideas to file for a later session; the session that filed
them was asked not to build them.
Each is a new kind of check on the products, so it needs a decision record of its own when it is built (a dated
"Later" entry on `docs/adr/ADR-170.md`, or a new record where it is not the weekly run).

**Order,** by the owner's word of 28 December 2026: it waits on no other item.

**What happens.** `cargo mutants` changes `sv`'s own lines to see whether `sv`'s tests notice. Nothing does the
matching thing one level up: change the app `sv` is checking, and see whether `sv` notices. ADR-169 asks each change
that adds a way to earn credit to ship "a test made to fool it"; that is done one change at a time, for the cases
its author thought of, and not systematically.

**What to do.** Take a sample app under `crates/sv-cli/tests/` that reports clean. Remove one protection at a time
(a sign-in check, a response header, a pinned version, a rate limit) and require that the matching requirement stops
being "checked" in the report. A protection whose removal leaves the requirement checked is a finding: file it.

- The static part (no app started) runs anywhere, in a cloud session too.
- The `--run` part starts the app and needs Docker or Colima, so it is for a session on the owner's Mac, with
  `CARGO_TARGET_DIR` and `TMPDIR` under the home folder. Without Docker the tests take the honest-absence path and
  say so; that is not a pass.
- Start with one app and a handful of protections, to see what the list looks like, before making it a suite. Say
  which protections were tried and which were not.

This changes no report and gives no credit, so it may need no record beyond ADR-169; decide that when building it.
