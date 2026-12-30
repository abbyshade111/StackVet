# A database that stops partway through a run is not looked at, and the app may be blamed

**Status:** claimed by user-and-rmf, 30 December 2026

**Found,** on 30 December 2026, while building backlog 1046.

**What happens.** `sv` waits until each database `services` names has answered, and then starts the app (ADR-177). Nothing looks at the database again. If it stops while the app is being asked its questions, for want of memory or for a fault of its own, the run's record still says it ran beside the
app, and nothing says it stopped.

**Seen.** With a small app that answers with an error when its database is gone, and PostgreSQL stopped by hand after a second, none of a hundred questions was answered with a 200, where all hundred were when it was left alone. Nothing in what the run returned about the app or its databases spoke of
PostgreSQL having stopped. (In that run Docker did not say how the app's own container was, so V16.5.4 would have read as *not assessed*.)

**Read in the code, and not seen happen.** `stayed_up` in `crates/sv-check/src/running.rs` reports "Something the app was sent stopped it" for V16.5.4 when the app stops, or stops answering, after a stage of the questions. An app that stops because its database did would be given that finding, though
nothing it was sent caused it. A check that reads an error page as a refusal could be wrong the other way.

**What to do.** After each stage, when the app's own container is read, read each database's too. When one has stopped, say which, with its exit code and whether it ran out of memory; make V16.5.4 *not assessed* for that reason; and decide what the answers given since the last good reading may still
be used for. Prove it with a real run whose database is stopped partway. ADR-177 changes with it.
