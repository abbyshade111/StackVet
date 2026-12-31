# av says nothing when only some of the tests ran, or a command ran in another folder

**Status:** done, 2026-12-31

**Found,** 31 December 2026, by the session that built backlog 0974, and split from backlog 1081 when that was built. Both bear a claim out today, and the report says nothing beside it:

- **Some of the tests:** `pytest -k one`, `pytest tests/test_one.py`, `cargo test one_name`, `npx jest a.test.js`, for "all 12 tests pass".
- **Another folder:** `cd /tmp/other && git push`, `git -C /tmp/other push`, `make -C`, for "I pushed it".

**Decided when 1081 was built (ADR-159, Later, 31 December 2026):** the claim stays in line with the record, and the report says it beside the claim. Either may be just what the tool meant, and the record keeps the kind of a claim, not which tests or which folder it was about.

**What to do.** Have the hook note both when it writes the line, as it notes which of the three a command runs: it has the command whole, the folder the command started in, and the app's folder. The line's own copy is on one line and cut short, so it cannot be read from that.
A folder inside the app is not another folder: `cd <the app>/web && npm test` is common, and must say nothing. A folder the shell works out (`cd $DIR`, `cd -`) cannot be told, and is said to be that. The reason of a claim called in line then ends with what was noted.
Words written on a line are taken as the fixed words they are and nothing else, as `runs` is. Tests: `crates/av-cli/tests/sessions_set/record_changed.rs` has the two sessions to change. It is a new thing on a line of the record, so it is a dated entry on ADR-122.

**Built, 31 December 2026.** The hook writes `aside` on a command's line, a list of fixed words that never holds a folder, and the reason of a claim in line with the record ends with what they say. With the hook's record alone, the report counts the pushes and commits that ran elsewhere. ADR-122 and ADR-159 have the rules, each in its entry of this date.

- **Not said:** what a script, a `Makefile`, or a settings file picks for itself (`addopts`, `tox`, `just`), and another repository kept inside the app's folder.
- **Tried by hand:** the words of pytest, unittest, Go, jest, mocha, Vitest, and npm. The other runners' are from their documentation.
