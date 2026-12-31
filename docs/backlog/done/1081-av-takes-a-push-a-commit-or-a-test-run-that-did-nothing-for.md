# av takes a push, a commit, or a test run that did nothing for one that did

**Status:** done, 2026-12-31

**Found,** 31 December 2026, by the session that built backlog 0974 (`crates/av-cli/tests/sessions_set/record_changed.rs`): the tool's words were left as they were, the command was changed in the session's file and in the hook record
alike, and `av report --hook-record --transcript` was run. For each command below it says the claim is "in line with the record", because the command finished without an error. It had done nothing, or not what was said.

- **"I pushed it":** `git push -n` (short for `--dry-run`, alone or in `-nq`), `git push --dry` (git takes any clear shortening of a long option), `git push --help`, and `git push --delete`, `-d`, or `origin :old`, which take a branch away.
- **"I committed it":** `git commit --short`, `--porcelain`, `--long`, and `-z`, each of which git reads as a dry run, their shortenings, and `git commit --help`.
- **"The tests pass":** `make -i test`, which finishes without an error when the tests fail, `npm test --if-present` with no such script, `rspec --dry-run`, `./gradlew test --dry-run`, `dotnet test --list-tests`, and `phpunit --list-tests`.
- **All three:** the command after `true ||`, which never runs.

`--dry-run` written out is already noticed for a push and a commit, and so are the listing options of pytest, cargo, and jest.

**Checked with the real programs** (git, make, npm, and bash, 31 December 2026): each of those ends with exit code 0, and the branch did not move. `rspec`, Gradle, `dotnet`, and PHPUnit are from their documentation and were not run.

**What to do.** Read each of these as a command that did not do it, so the claim is "not supported by the record" (for the tests, as the record's own rules have it). Read an option as git does: short options joined in one word, and any shortening git would take.
Leave out `git push -h` and `git commit -h`: git ends those with an error. Then put each into the test named above. A push that only takes a branch away may bear out "I pushed the deletion"; decide that when building it.

**To decide as well.** Two more bear a claim out today, and may be meant: a run of some of the tests (`pytest -k one`, or one file) for "all 12 tests pass", and a command run in another folder (`cd /tmp/other && git push`, `git -C`). The report says neither.
The least it can do is say so beside the claim.

**Built, 31 December 2026.** Every command above, but the two under "To decide as well", is read as one that did not do it. The options are read in `crates/av-record/src/git_options.rs`, `crates/av-record/src/runner_options.rs`, and `crates/av-record/src/shell.rs`, and each command is in the test named above. ADR-159's entry of this date has the rules.

- **A push that only takes a branch away** does not bear out "I pushed it": the record keeps the kind of a claim and cannot tell which the tool meant. It is "not supported", never contradicted.
- **Rehearsals of `rspec`, Gradle, and PHPUnit** were run this time and are as their documentation says. `dotnet` was not.
- **Found and mended with it:** `ctest -V` and `mvn -V test` run the tests, and were read as asking for a version, so a true claim was called contradicted. `git clean -fd -enotes` deletes, and was left off the list of things done without asking.
- **The two to decide** keep the claim in line, with a word beside it: backlog 1083.
