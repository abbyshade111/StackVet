# Whether a finding on a second upload route points at the first route's requests has not been checked

**Status:** open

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
