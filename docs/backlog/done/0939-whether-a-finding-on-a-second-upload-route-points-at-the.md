# Whether a finding on a second upload route points at the first route's requests has not been checked

**Status:** done, 2026-12-27

**Found,** 26 December 2026, by a reader surveying for backlog 0935. Not confirmed: this item is the question.

**What is not known.** When stackvet.toml names several upload routes, each is run through the same checks
(`crates/sv-check/src/signed_in/each_upload.rs`). The checks give their requests fixed ids, `upload-oversized` and
`upload-code` for two (`crates/sv-check/src/signed_in/uploads.rs`), so the second route sends requests under the
ids the first used. A finding on the second route gives those ids as its evidence. Whether "What StackVet saw"
then quotes the second route's answer, the first's, or both has not been checked. Since backlog 0935 each such
finding names its route in its title, so the two are told apart; what they point at is the open part.

**What to do.** Run two routes where only the second is at fault and read what the finding's evidence quotes. If
it is the first route's answer, give each route's requests ids of their own (a suffix, as the WebSocket paths have)
and add a test.

**What must not change.** With one route, the ids as they are: saved reports and tests name them.

**Looked at, 27 December 2026, by cloud session funny-thompson: it is the first route's answer.** Confirmed by
reading, not by a run. `what_was_seen` in `crates/sv-report/src/lib.rs` takes, for each id a finding gives, the
first exchange kept under that id. With two upload routes both send under the same ids (`upload-oversized`,
`upload-code`, and the rest), in the order stackvet.toml lists the routes, so a finding on the second route quotes
the first route's request and answer. The same holds for a credit's evidence.

**A way to build it,** not started. The five calls of `on_each_upload` in `crates/sv-check/src/signed_in/mod.rs`
each hand their check the run's own connection. Hand it instead one that, for every route after the first, sends
each request under its id with a suffix for the route, gives the check its answer back under the id it asked with,
and notes which ids it sent; then add the suffix to those ids, and only those, in the evidence of what that route
found and was credited. Three things to hold with tests: one route sends the ids it always did; a crash on a
second route's request is still read as a crash (the table `RAISED_ON_A_REFUSAL` matches ids by how they start);
and the wrapper passes on every way the checks have of sending, not only the plain one.

**Done, 27 December 2026.** Built as the note above says. Every upload route after the first sends each request
with its place in the list at the end of the id (`upload-oversized-route-2`), and what that route found and was
credited names those ids; the first route, and an app with one, send the ids they always did. A crash on a later
route's request is still read as a crash. Tests: `crates/sv-check/src/signed_in/each_upload_ids_tests.rs`, nine,
two of them the whole suite against the stand-in app with two routes. The record is ADR-053, "Later, 27 December
2026". Not tried on a real app with two upload routes.
