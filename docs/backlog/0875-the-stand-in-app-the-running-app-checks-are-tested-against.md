# The stand-in app the running-app checks are tested against holds the checks' own assumptions

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 10). The owner's word
was to fix what the review found in its order; this one is filed, not built, because it is a large change to test
support and wants a pull request of its own.

**What happens.** `crates/sv-check/src/signed_in/fake_app.rs` is 4,382 lines with one function of 2,271, and it
answers the way the checks expect an app to answer. A check that misreads a real framework passes against it. Backlog
0863's header fixes were this: the stand-in sent the header exactly as the check looked for it.

**What to do.** Split it by feature (sign-in, sessions, uploads, pages), and for each family of checks keep one case
that runs against a small real app in a real framework, under Docker, so the stand-in is not the only witness.
