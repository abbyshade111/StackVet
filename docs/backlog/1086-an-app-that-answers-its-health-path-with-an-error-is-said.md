# An app that answers its health path with an error is said never to have answered

**Status:** claimed by cloud session funny-thompson, 2026-12-31

**Found,** on 31 December 2026, starting a public Django app for backlog 1074. The app was up within seconds and answered every request with 400, because its `ALLOWED_HOSTS` did not have the name `sv` asks it by.

**What happens.** `wait_until_ready` in `crates/sv-run/src/docker.rs` asks with `wget`, and any answer that is an error counts as none. So the person reads that the app "started but never answered on its health path", and that a
common cause is listening on `127.0.0.1`, which was not so. The app's own last line of output, with the 400 in it, is quoted, and is the only clue.

**Why it matters.** A Django app that names its hosts, as Django asks for in production, meets this the first time it is started, and is sent looking in the wrong place.

**What to do.** Keep the last status the health path answered with. When there was one, say that the app answered, and with what, and leave out the advice about listening. For a 400, say that some apps answer only to host names they know, and
name Django's `ALLOWED_HOSTS`. It stays "not assessed". A test should start an app that answers 400, and one that does not answer at all, and tell the two messages apart.

**Order,** it waits on no other item.
