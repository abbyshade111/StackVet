# The finding that sign-in or a password reset tells whether an account exists points at the sign-up requests

**Status:** done, 2026-12-27

**Found,** 26 December 2026, by a reader surveying the signed-in checks for backlog 0935, and confirmed by reading
the code.

**What is wrong.** `reveals_account_check` in `crates/sv-check/src/signed_in/passwords.rs` is shared by three
questions: sign-up, sign-in, and the password reset. Whichever asks, its two findings give the same four requests
as evidence: `signup-reveal-made`, `signup-reveal-1`, `signup-reveal-2`, and `signup-reveal-nobody`. The sign-in
question sends `reveal-1`, `reveal-2`, and `reveal-nobody` (`signed_in/signin.rs`), and the reset question sends
`reset-request-1`, `reset-request-2`, and `reset-request-nobody` (`signed_in/reset.rs`). So for those two,
"What StackVet saw" quotes the sign-up answers, or nothing where the app has no sign-up.

**What to do.** Pass the request ids in with what is asked (the `AskedAbout` it already takes), and give those.
Add a test for each of the three that the finding's evidence is requests that question sent.

**What must not change.** The three rules, their titles, and what counts as telling an account apart.

**Done, 27 December 2026.** Each of the three questions tells the shared check which requests it sent, and the
finding gives those. Tests: `crates/sv-check/src/signed_in/evidence_points_tests.rs`, for each question by status
and by words, holding every id given against the requests a stand-in app really received and the form they went
to. The three rules, their titles, and what counts as telling an account apart are unchanged.
