# The weekly run of changed lines covers status_of and not the rest of how a report is built

**Status:** done, 30 December 2026

**Asked for,** by the owner on 28 December 2026, as one of six ideas to file for a later session; the session that filed
them was asked not to build them.
Each is a new kind of check on the products, so it needs a decision record of its own when it is built (a dated
"Later" entry on `docs/adr/ADR-170.md`, or a new record where it is not the weekly run).

**Order,** by the owner's word of 28 December 2026: after 0970.

**What happens.** Of `crates/sv-report/src/lib.rs`, the weekly run (ADR-170) changes only `status_of`: 24 changes on
26 December 2026, none of which survived. The function that calls it, `build`, also makes the counts and the gaps a
report shows, and a wrong line there is a wrong count or a gap left out, with every requirement's own status right.

**What to do.** Count the changes in `build` and what it calls (`cargo mutants --list --package sv-report --file
crates/sv-report/src/lib.rs`, with and without a `--re` filter), time one, and widen the `status-of` part or add a
part beside it, with a floor. Hold it in `crates/sv-cli/tests/mutants_workflow.rs`, and add the dated "Later" entry
to ADR-170. The workflow is a code-owned file, so a session on the owner's Mac opens the pull request. After the
merge, start one run by hand and file the survivors.

**Not part of this item:** running `cargo mutants --in-diff` on every pull request. The owner ruled out runs on a
pull request on 26 December 2026 (ADR-170). It is something to raise with the owner again once the weekly list is
short, and not before.

**Built,** 30 December 2026 (ADR-170, Later). Three parts for the whole file but `status_of`, which keeps its own. What the
trial missed is backlog 1065. **Left to do after the merge:** one run started by hand.
