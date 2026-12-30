# Nothing takes one protection at a time out of a clean sample app to see whether sv stops calling the requirement checked

**Status:** done, 30 December 2026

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

**Built,** 30 December 2026: `crates/sv-cli/tests/one_protection_out.rs`, on a copy of `examples/notes-with-users`. That app is not wholly clean (six requirements need attention in it before anything is changed), so each row uses a requirement it is credited with. A removal counts as
noticed only when the requirement stops being credited, `sv` names the finding expected, and another requirement is still credited, which shows the app still worked. The record is a dated entry on ADR-169.

**In the test.** Read from the code: SQL built by hand (V1.2.4). With the app running: the `nosniff` header (V3.4.4), `HttpOnly` (V3.3.4), private pages not stored (V14.3.2), a note shown to its owner alone (V8.2.2), the admin page (V8.2.1), common passwords at sign-up (V6.2.4),
sign-out ending the session (V7.4.1), forms from other sites (V3.5.1), and what an upload holds (V5.2.2). The running part takes about two and a quarter minutes on the owner's Mac, two apps at a time, and without Docker it tries none and says so.

**Tried once by hand,** with `sv` 0.4.0, and not in the test. 43 removals, with 45 requirements expected to lose their credit; 41 did, the ten above among them.

- Noticed: the content security policy (V3.4.3, V3.4.6), its `frame-ancestors` alone (V3.4.6), `Referrer-Policy` (V3.4.5), `nosniff` missing from one page only (V3.4.4), `SameSite` (V3.3.2), `no-cache` in place of `no-store` (V14.3.2), one private page open to anybody (V8.2.1), the
  log's refusals (V16.3.2), failed sign-ins (V16.3.1), time zone (V16.2.2), and who and where (V16.2.1), password length at sign-up (V6.2.1), rules on kinds of character (V6.2.5), a password cut short or read in any case (V6.2.8), long passwords refused (V6.2.9), the current password
  asked for (V6.2.3), a password change that changes nothing (V6.2.2), the password asked for at an email change (V7.5.1), sessions ended with an account (V7.4.2), a new session at sign-in (V7.2.4), one fixed session for each person (V7.2.2), `Clear-Site-Data` (V14.3.1), the sign-out button
  taken away or hidden (V7.4.4), a password field that shows what is typed (V6.2.6), a note written into the page as markup (V3.2.2), the size of an upload (V5.2.1), and a download shown in the page (V3.2.1, V5.4.1).
- Not noticed, and filed: the log line for a signed-in user refused the admin page (V16.3.2, backlog 1054), and password length and common passwords when a password is changed (V6.2.1, V6.2.4, backlog 1055).
- Not noticed, and not a fault: a download's name sent as it was uploaded (V5.4.2). The credit is in part, and its words say a quote in a name could not be tried; the app itself cuts a name at a quote.

**Not tried.** A pinned version and a rate limit, which this item names: the example has no dependency and no rate limit. No other sample app, and none in another language.
