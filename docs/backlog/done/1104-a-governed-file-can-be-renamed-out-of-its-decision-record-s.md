# A governed file can be renamed out of its decision record's reach

**Status:** done, 2027-01-02

**Found** on 2 January 2027 by backlog 0976's look at the four scripts that judge pull requests.

**What happens.** `tools/adr_check.py` lists what a pull request changes with `git diff --name-only`, and git then shows a renamed file under its new name only. So a pull request that moves a governed file somewhere else, and edits it on the way, is told "nothing owed". Tried in a small repository: a file governed by name, one governed by a pattern with a `*`, and one governed as `path::NAME` were each renamed, and each passed. Deleting the same file, or editing it where it stood, was asked about. `tools/ci_scope.py` and `tools/cloud_session_check.py` read the same list with `--no-renames`, so neither has the fault.

**How much it matters.** For a file governed by name, the test `decision_records` still fails, since the record then names a file that is not there. A file governed only through a pattern has nothing else: on 2 January 2027 there were 466, most of them the tests and rules of ConfigVet and AgentVet. Of the 196 merges that renamed a file since 10 October 2026, one renamed a governed file, and it changed its record too. So nobody has gone past the check this way.

**A smaller one beside it.** Git writes a name with an accent in it in quotes and codes, which matches no pattern, so a change to such a file is not asked about either. No file here has such a name today.

**What to do.** Add `--no-renames` to both `git diff` calls (`changed_files` and `changed_lines`), and `-z`, as `tools/local_tests.py` does, or `core.quotepath=off`. Put a renamed file in the self-test's repository. ADR-051 or ADR-158 may want a line, as the check itself changes.

**Who.** The script is code-owned, so a session on the owner's Mac opens it as the sessions' App and the owner reviews it.

**Built, 2 January 2027** (ADR-103 and ADR-128, Later). As above, and one thing more: a changed file whose lines cannot be read was passed over in two places, for a record that governs a named part of a file and for Dependabot's pins. It is now asked about.
