# The finding that a private page has no way to sign out points at the pages that have one

**Status:** done, 2026-12-27

**Found,** 26 December 2026, by a reader surveying the signed-in checks for backlog 0935, and confirmed by reading
the code.

**What is wrong.** `probe.no-sign-out-link` is reported when a private page carries no link or form pointing at the
sign-out address. Its evidence, the requests "What StackVet saw" quotes, is the list `with_link_ids` in
`crates/sv-check/src/signed_in/sessions.rs`: the pages that did carry one. The pages the finding is about are named
in its description, and their requests are not kept in a list at all. When no page had a link, the finding points
at nothing.

**What to do.** Keep the request id of each page without a link beside its path, and give those as the finding's
evidence. Add a test with one page that has the link and one that has not, asserting the finding points at the
second.

**What must not change.** The credit, which is given only when every page opened had one.

**Done, 27 December 2026.** The finding's evidence is now the requests for the pages that carried no way to sign
out. Tests: `crates/sv-check/src/signed_in/evidence_points_tests.rs`, one with a page that has the form and one that
has not, and one where no page has it (before, that finding pointed at nothing). The credit is unchanged.
