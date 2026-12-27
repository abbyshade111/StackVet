# A run that contradicts an answer in stackvet.toml does not make its requirements apply again

**Status:** claimed by cloud session funny-thompson, 2026-12-27

Found 27 December 2026 by cloud session funny-thompson, building the second half of backlog 0823 (ADR-171, point 6).

**What is wrong.** Which requirements apply to an app is decided once, from stackvet.toml and the code, before the
app is started (`crates/sv-cli/src/assemble.rs`, where `sv_manifest::resolve` is called with what the scan found).
The report is built on that. When the run then shows an answer in stackvet.toml to be wrong, nothing goes back: the
requirements stay set aside as "does not apply".

There is one case today. An app whose stackvet.toml says a proxy signs people in (`via = "proxy-header"`) and which
hands out a cookie that opens a private page with no header keeps a session of its own. The run reports that as the
finding `probe.proxy-identity-keeps-session`, and the finding says in words that the fourteen questions about
sessions apply and were not asked. The same report still lists those fourteen under "does not apply", with the
reason stackvet.toml gave. A reader has to put the two together.

**What done looks like.** A run's answer that contradicts stackvet.toml is treated as code that contradicts it
already is (ADR-015): the requirements apply again, the contradiction is listed with what the run saw, and the
requirements show as not assessed. For the case above, the fourteen session requirements move from "does not apply"
to "not assessed" in the same report as the finding.

**What it touches.** The order of work in `assemble.rs` (the run happens after `bucket`), and anything read from the
first decision before the run: the coding rules cited, the tests to write, the plan. A decision record: it changes
what a report concludes. Worth checking first whether any other run check contradicts an answer (an app that says it
takes no uploads and serves an upload form, for example), so the way in is built once.

**Size.** Medium. No owner's decision is needed to start; the record is written with the build.
