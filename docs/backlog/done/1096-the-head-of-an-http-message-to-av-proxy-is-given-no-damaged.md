# The head of an HTTP message to av proxy is given no damaged text

**Status:** done, 2027-01-01

**From** backlog 0880, which asked for a fuzzing target for it.

**What happens.** `av proxy` reads the head of each HTTP message that passes between an AI coding tool and its tool servers. Every other reader `av` has is given damaged text, in the ordinary tests and in the weekly fuzzing run. This one is in the `av` program itself (`crates/av-cli/src/proxy_http.rs`) and not in a library, so a fuzzing target cannot call it. No crash in it is known.

**What to do.** Move the part that only reads, `read_head` and what it calls, to `av-record`, beside the other readers; then add it to the `av_records` target and to `av-record`'s damaged text test.

**Built,** 1 January 2027. The reader of a message's head and of an answer's body is `crates/av-record/src/http_messages.rs`, moved from the `av` program, which keeps the connections and who may ask. The `av_records` fuzzing target and the damaged text test call it, and the test holds that an answer is read the same however its bytes arrive. Neither found a crash.

**Found on the way, and fixed.** An answer that came as an event on one line longer than 4 MiB, as a picture may, was cut there and read as no answer, so the call was written down as never answered. It is now written down as answered in a way `av` did not read. The same for an answer past the ten thousandth in one stream.

**Also,** the head's end was looked for from the start again at each read: a head of 64 KiB that came a few bytes at a time was gone through thousands of times. It is now gone through once.
