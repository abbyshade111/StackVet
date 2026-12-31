# What an app's health path answered with (31 December 2026)

Backlog 1086.

**The problem.** `sv` starts an app and asks its health path until it answers with a page. Any answer that was an error
counted as none. A Django app whose `ALLOWED_HOSTS` did not have the name `sv` asks by was up within seconds, answered
400 to everything, and was said never to have answered, with advice to look at where it listens.

**What was built.** The request that waits for the app now prints the status of each answer (`wget -S`), and the last one
that was not a page is kept (`HealthAnswer`, on `CannotRun::NeverReady`). When there is one, the message says that the
health path answered, and with what, and leaves out where the app listens. It names a likely cause by the status:

- 400 or 421: the app may answer only to host names it knows, and `sv` asks by a name made for each run.
- 401 or 403: the path is not for a stranger, or, for 403, host names again, as in Rails.
- 404 or 410: nothing is at that path.
- A redirect that led to no page: the app may send every request to https://, which cannot be followed on the fenced network.
- 500 and up: the app's own output is where to look, so a crash line or a missing database is still said first.

Where the cause is a setting that protects the app, the advice is always to change it for the copy `sv` runs, under
`[stack.run] env`, and never in the app as it is shipped.

**What did not change.** Such an app is still not assessed: an error is not a page, and nothing is checked or credited. An
app that never answers is told what it was told before.

**What is taken from the app.** Only the number. A status line counts only at the place `wget` prints one, so a header
made to look like one is not read as an answer.

**Tests.** `crates/sv-run/src/health_answer_tests.rs`, `crates/sv-run/src/docker/health_answered_tests.rs`, and, with real
containers, `crates/sv-cli/tests/started_apps/health_answered.rs` (an app that answers 400, and one that redirects to
https://) beside `loopback_start.rs` (one that does not answer at all).

**Broken on purpose, each put back:** twelve ways to lose the answer, misread it, or give the wrong advice; each turned at
least one test red. One of them, leaving out `-S`, was missed at first by all but the tests with real containers, so the
stand-in for Docker now prints a status only when it is asked to.
