# Test runs leave their scratch folders behind in the temporary folder

**Status:** done, 13 December 2026

Found on 13 December 2026, while looking for space on the owner's Mac (about 60 GiB free). Severity: medium: it
does not touch what `sv` reports, but every local test run costs disk on a disk that is nearly full.

**What happens.** The workspace's tests make scratch folders under the system's temporary folder, named by the test
and the process number, and most of them are never removed. On the owner's Mac, Claude Code's sandbox points `TMPDIR`
at `/private/tmp/claude-502`, so every session's runs pile up in one place: on 13 December it held 114,236 folders
named `sv-*`, `av-*`, and `cv-*`, made from 9 to 12 December, 10.8 GB in all, under 1,892 names. Each name comes back
hundreds of times with a new process number (`sv-build-loop-chain-removed-NNNN` 799 times, `av-proxy-seen-within-NNNN`
551 times), so each run leaves a new set behind. The largest single group, 3,169 folders, comes from
`sv_check::test_support::scratch`, whose own comment says "Nothing removes it afterward".

**Why.** Three ways, to be confirmed test file by test file: no removal at all; a `remove_dir_all` at the end of a
test, which a failing test never reaches and which is easy to leave out; and helpers that make a folder and hand back
a bare `PathBuf`, with nothing to remove it when it is done with.

**What to do.** One shared guard: a scratch folder whose value removes it when it goes out of scope, as
`crates/av-cli/src/written_tests.rs`'s `Scratch` does, kept when the test is failing (`std::thread::panicking()`), so
a failure can still be read, and said where. Make `test_support::scratch` return it and move the tests that make their
own folders onto it. Hold it with a test, and break the guard to see which tests catch it.

**Done when** a full `cargo test --workspace` run that passes leaves no new `sv-*`, `av-*`, or `cv-*` folder in the
temporary folder. The folders already there are the owner's to remove or keep; this item does not delete them.

**Built, 13 December 2026.** One guard, `sv_frameworks::scratch::Scratch`: it removes its folder when dropped, keeps
it when the test is failing (and prints where it is), and numbers every folder so two guards never share one.
`removed_at_exit` covers the few folders a test process keeps for its whole run. `test_support::scratch` returns the
guard; about 460 direct `temp_dir()` calls and about 25 test-local guards moved onto it. Held by
`crates/sv-frameworks/src/scratch_tests.rs` and `crates/sv-frameworks/tests/scratch_everywhere.rs`, each broken and
watched as the design entry "Every test's scratch folder goes when the test is done (13 December 2026)" tells. A full
run on the owner's Mac left none of the tests' folders but the two failing container tests' (backlog 0811), kept on
purpose. The 10.8 GB already there is untouched, for the owner to decide.
