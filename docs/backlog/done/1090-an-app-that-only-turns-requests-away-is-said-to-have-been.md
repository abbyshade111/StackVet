# An app that only turns requests away is said to have been stopped by one

**Status:** done, 2026-12-31

**Found,** on 31 December 2026, while building backlog 1086.

**What happens.** After each stage of its questions, `sv` asks the running app's health path once more (`liveness` in `crates/sv-run/src/docker.rs`), and any answer that is an error counts as none. `stayed_up` in `crates/sv-check/src/running.rs` then reports "Something the app was sent stopped it", a medium finding about V16.5.4, and says that a request "raised an error nothing caught, and it took the whole app down".

**Shown, not guessed.** A small Python app that answers its first 20 requests with 200 and every one after them with 429 ("too many requests") was checked with `sv run`. It never stopped and raised no error. The report had that finding, and in the same run said that the app's rate limiter had answered 32 of the questions.

**Why it matters.** It is a finding about something that did not happen, given to an app for having a rate limiter, which other checks ask for. An app that answers 503 for a moment, while a queue drains, would get it too.

**What to do.** Read the status the way backlog 1086 does (`HealthAnswer::read` in `crates/sv-run/src/health_answer.rs`), and keep it on `Liveness`. An app that is still running and answered 429 has not been stopped: it is no finding. Whether it is a credit is to be settled with V16.5.4's text at hand; "not assessed", with the reason, is the safe answer. An app still running that answers its health path with a 500 is worth saying, in words that say it was up. No answer at all, a stopped container, and a restart stay as they are. A test should have an app that turns requests away, one that stops, and one that hangs, and tell the three apart.

**Order,** after 1086.

**Built,** on 31 December 2026. The last of the three tries' status is kept. No answer, a stop, a restart, 502, and 504 are findings as before; any other answer that is not a page is *not assessed*, 500 among them: an app that answers 500 has caught its error, which is what V16.5.4 asks for. The decision is ADR-090, "Later, 31 December 2026".
