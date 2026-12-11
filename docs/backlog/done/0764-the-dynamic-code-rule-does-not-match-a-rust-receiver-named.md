# The dynamic-code rule does not match a Rust receiver named runtime, which ADR-145 lists

**Status:** done, 10 December 2026

Found by the tenth weekly review of the decision records (0761, 30 November 2026), reading ADR-145 against `main`.
Read in the data, not run.

ADR-145's Decision says the dynamic-code rule reads Rust's embedded interpreters "on a receiver named for the engine
(`engine`, `lua`, `context`, `runtime`, and the like)". The Rust pattern in `data/ast-rules.json` is
`(?i)(engine|rhai|lua|context|js_?runtime|deno|interpreter)`: `js_runtime` matches and a receiver named plainly
`runtime` does not. The one witness in `crates/sv-check/src/ast/tests.rs` uses `js_runtime`. The review wrote the fact
on ADR-145 and changed nothing.

**To do.** Either widen the pattern to `runtime` (it changes what a report finds, and a clean Rust app's result, so
measure the false alarms first: `runtime` is also what Tokio's is called, which may be why it was narrowed), or say on
ADR-145 that `runtime` alone is deliberately not read. Add a test for whichever is chosen and break it to see it fail.

**Done, 10 December 2026.** Measured, then chose, as the owner asked: widening to `runtime` would add false alarms,
so it was not widened, and ADR-145 now says plain `runtime` is deliberately not read (Later, 10 December 2026). The
measurement was a sample of public Rust code through GitHub's code search: `runtime.eval(…)` was nearly always an
interpreter, but `runtime.load(…)` was as often an atomic, a lock-free cell, a session store, or a model file, and
the receiver pattern matches anywhere in a name. Tokio's runtime calls no method the rule names. The test apps hold
no Rust receiver named `runtime`. Held by `crates/sv-check/src/ast/rust_runtime_receiver_tests.rs`: `js_runtime` is
read (the setup), and four plain `runtime` receivers are not; with `runtime` put in the pattern, that test fails and
the other 153 rule tests pass.
