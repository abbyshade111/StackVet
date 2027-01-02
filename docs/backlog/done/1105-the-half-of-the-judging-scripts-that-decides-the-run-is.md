# The half of the judging scripts that decides the run is never tested

**Status:** done, 2027-01-02

**Found** on 2 January 2027 by backlog 0976's look at the four scripts that judge pull requests.

**What happens.** Three of the four scripts are tested by a `--self-test` that calls the functions that compare things. It never runs the part that reads GitHub or git, nor the last step that ends the run as a pass or a failure. (`merge_judged.py`'s goes furthest: only its reading of GitHub and its last step are left out.) Each of these was tried on a copy, and every test still passed:

- **`tools/adr_check.py`:** ending as a pass when something is owed; reading no record at all, and then saying "nothing owed (184 records read)"; seeing no changed file.
- **`tools/rulesets_check.py`:** ending as a pass when a rule differs or a repository could not be read; leaving out what was found to differ.
- **`tools/merge_judged.py`:** ending as a pass whatever was found, in its last line.

So a slip in one of these would leave a check that is green for everything, and nothing would say so. `tools/ci_scope.py` has no such gap: a test runs it whole.

**What to do.** Run each script whole, from a test of its own in `crates/sv-cli/tests/`, which needs no code-owned change:

- `adr_check.py` in a small repository with one record: a governed file changed and nothing said (it fails, and names the record and the file), a reason in the pull request's text (it passes), the record changed too, and Dependabot's two cases.
- `rulesets_check.py` and `merge_judged.py` against a small server on this computer that stands in for GitHub: one answer that matches, one that does not, and one that is an error.

Then run the one-change-at-a-time look again (backlog 0976 says how) and read what is left.

**Built, 2 January 2027:** `crates/sv-cli/tests/judging_scripts_whole.rs` runs each of the three whole, 13 tests in under two seconds. No script was changed. In place of a small server, the two that read GitHub are started with Python's one call that opens an address swapped for a table of answers, so nothing opens a connection, and it needs no port.

The one-change-at-a-time look was run again on the 264 changes that had gone unnoticed: 85 still do. Read through, they are help text, blank lines and headings, how many characters of a commit are shown, a wait of 31 seconds for 30, and changes that come to the same thing. None was seen that would let something through. Each of the slips listed above now fails a test.
