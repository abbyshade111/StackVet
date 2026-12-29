# The reader of git history reads part of a stash, and misses a key in a file that replaced a link

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026. The git half was reproduced in a throwaway repository; `sv` itself was not run.

Two things in `crates/sv-check/src/git_history.rs::added_lines` that ADR-172 did not say:

1. **A stash is read in part.** `--no-merges` leaves out the stash's own commit, which is a merge, and `--all` still
   reaches its parents: the staged changes, and with `git stash -u` the files git did not track. A key there is found,
   which is useful, and the finding says every copy of the repository holds it, which is not true of a stash: a clone or
   an ordinary push does not carry one. Either leave out `refs/stash`, or say in the finding that it is in a stash.
   **Part status:** open
2. **A file that takes the place of a link is not read.** `--diff-filter=AM` leaves out a change of type. A commit that
   replaces a symbolic link with a plain file holding a key, undone later, is missing from what git prints, so the
   history reads as clean. With `AMT` git prints it. Add the letter, with a test that hides a key this way.
   **Part status:** open
