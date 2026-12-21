# Two sv probe tests look example.com up for real, so they fail where there is no DNS

**Status:** done, 21 December 2026

Found by the thirteenth weekly review of the decision records (0843, 21 December 2026), running `cargo test
--workspace` in a Linux cloud container whose only way out is an HTTPS proxy, with no name lookups.

`crates/sv-cli/tests/probe_exit.rs` (`an_address_that_cannot_be_reached_exits_2_and_one_that_answers_exits_0`) and
`crates/sv-cli/tests/probe_said.rs` (`an_address_that_answers_is_told_what_to_fix_what_held_and_what_could_not_be_settled`)
give `sv probe https://example.com` a stand-in `curl` (`SV_CURL_FOR_TEST`), but `sv probe` makes its one DNS query
(ADR-027) itself, before any `curl`. Where that lookup fails, `sv` stops with "example.com could not be looked up",
the stand-in is never asked, and both tests fail at their setup assertion ("the setup did not reach the unreached
branch"). They pass in CI, which has DNS. Every other test of the 5,701 passed there.

The setup check did its job: the tests fail loudly rather than pass for the wrong reason. What is wrong is that a
test meant to need no network needs one, and asks a real name server about a real address each run, which the fence
(`docs/ARCHITECTURE.md`) allows `sv probe` but not, by intent, its tests. A fix might give the debug build a stand-in
for the lookup as it has for `curl`, or a test-only address that needs none; whichever, the honest-absence rule holds:
a test that cannot run says so, never passes.

**Built, 21 December 2026.** In a debug build only, `SV_RESOLVE_FOR_TEST` gives the addresses `sv probe`'s one lookup
returns (`SystemResolver`, `crates/sv-check/src/production.rs`), as `SV_CURL_FOR_TEST` gives its `curl`. What it gives
is checked as any answer is, so a private address is still refused. `probe_exit.rs` and `probe_said.rs` set it to a
public address; `crates/sv-cli/tests/probe_resolve_stand_in.rs` shows a private one from it is refused and `curl` is
never asked. With the switch taken out, `probe_exit` fails again in a container with no DNS.
