# A run that contradicts an answer in stackvet.toml does not make its requirements apply again

**Status:** done, 2026-12-27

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

**Done,** 27 December 2026.

- After the run, which requirements apply is decided again with what the run showed, and everything in the report
  from there on reads the second decision. For the case above, the questions about sessions move from "does not
  apply" to not verified in the same report as the finding; a gap names each one and says none was asked; and the
  line for `sessions` says the running app showed it, with the finding's title.
- What the run shows is read as the code's "yes" is, and only ever adds requirements. What the code showed is left
  as it was: the run's answer is never written down as the code's.
- **Checked first, as this item asked:** no other check of the running app contradicts an answer today. The way in
  is one list, `crates/sv-check/src/run_shows.rs`, with the one entry; the next is a line there and a decision.

**The record:** ADR-015 and ADR-171, each a "Later" entry of 27 December 2026.

**Held by** `crates/sv-manifest/src/resolve_after_run_tests.rs`,
`crates/sv-check/src/signed_in/proxy_header_run_shows_tests.rs`, `crates/sv-cli/src/assemble_after_run_tests.rs`,
and `crates/sv-report/src/claim_line_run_tests.rs`. Broken on purpose two ways (the second decision made and not
used; the run's "yes" not acted on), and the tests for each went red.

**Not done, and not looked at.**

- Not tried against a started app: this session has no Docker. The tests hand the run's finding to everything that
  comes after a run, which is now one function for that reason.
- The outside tools run before the app, on the first decision. No answer a run can show wrong adds arguments to a
  tool today; one that did would need the tools run again, or a gap.
- The questions that come back are not asked in that run. The report says to correct stackvet.toml and run again.
- A finding a person sets aside still makes the requirements apply, as a sign in the code does.

