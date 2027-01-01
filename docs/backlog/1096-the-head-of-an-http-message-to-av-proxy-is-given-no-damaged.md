# The head of an HTTP message to av proxy is given no damaged text

**Status:** open

**From** backlog 0880, which asked for a fuzzing target for it.

**What happens.** `av proxy` reads the head of each HTTP message that passes between an AI coding tool and its tool servers. Every other reader `av` has is given damaged text, in the ordinary tests and in the weekly fuzzing run. This one is in the `av` program itself (`crates/av-cli/src/proxy_http.rs`) and not in a library, so a fuzzing target cannot call it. No crash in it is known.

**What to do.** Move the part that only reads, `read_head` and what it calls, to `av-record`, beside the other readers; then add it to the `av_records` target and to `av-record`'s damaged text test.
