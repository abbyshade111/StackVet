# An app that turns requests away has not been stopped by one (31 December 2026)

Backlog 1090. The decision is ADR-090, "Later, 31 December 2026".

**What was built.** The reading `sv` takes of the app after each stage of its questions (`Liveness`) keeps the status of
the last try, when that was an answer and not a page, read as backlog 1086 reads it. `seen.json` keeps it too, as
`answered_with`, and the line a finding quotes from there says "answered its health path with 502, not a page".

**The last try, and no earlier one.** An app that answers 429 twice and is then silent is silent: what it said before
does not excuse it.

**Shown on the app that started this.** A small Python app that answers 20 requests and then 429 to every other was given
the finding before. It is now told, beside V16.5.4, that its rate limiter was turning `sv` away.

**Tests.** `crates/sv-check/src/running_turned_away_tests.rs` (what each answer is taken to mean, and that a stop, a
restart, or silence is found whatever else a reading says), `crates/sv-run/src/docker/health_answered_tests.rs` (the three
tries), and `crates/sv-run/tests/stays_up.rs`, in real containers: one app left alone, stopped, turning requests away, and
hanging.
