# The credit for logging refused attempts is whole when only visitors not signed in were refused

**Status:** done, 30 December 2026

**Found,** on 30 December 2026, by taking protections out of `examples/notes-with-users` one at a time (backlog 0973).

**What happens.** V16.3.2 asks that failed authorization attempts are logged. `probe.authorization-failure-logged` asks for the private pages as somebody not signed in, and looks for each refusal in the app's output. When every one is there the requirement is
"checked", whole. The app also refuses its admin page to an ordinary user, with a 403 and a log line. With that line taken out, V16.3.2 was still "checked". The report's own words say who was refused ("requested by somebody not signed in"), but the
status does not.

**Why it matters.** Somebody signed in reaching for what is not theirs is the attempt a log is most wanted for, and it is a different line of an app's code from "sign in first".

**What to do.** Where `admin` pages are listed, ask for one as the ordinary user with a marker in the address, as is done for the private pages, and look for that refusal too. Credit the requirement whole only when both kinds were refused and found; otherwise in part,
and say which kind was not seen. An app with no admin page has nothing of the second kind to ask, so decide what its credit is and say so. This changes what earns a credit, so it needs a decision record. Then add the removal to `crates/sv-cli/tests/one_protection_out.rs`.

**Built,** 30 December 2026 (ADR-188). The ordinary test user asks for each admin page the admin was shown opening, between two marked requests and again with a marker in the address, and is shown signed in straight before and straight after. The credit is whole only when that refusal and the
strangers' were all found. `examples/notes-with-users` keeps its "checked", and drops to "checked in part" when the log line for the refused admin page is taken out, which is now a row of `crates/sv-cli/tests/one_protection_out.rs`.
