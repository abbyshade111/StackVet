# A push, a commit, or a test run on a later line of a command of several lines is not read as one

**Status:** done, 2026-12-26

**Found,** 23 December 2026 (named in backlog 0861 as a smaller thing), and confirmed on 26 December 2026 by reading
`given_to` in `crates/av-record/src/hook_record.rs`.

**What happens.** The hook keeps a command on one line: each line break becomes a space. A reader decides whether a
command pushes, commits, or runs tests from that copy (`claims::runs_git`, `hook_record::runs_tests`). So for

    git add -A
    git commit -m fix
    git push

the line holds `git add -A git commit -m fix git push`, which reads as one `git add`. The push and the commit are
not read as a push or a commit at all, and a claim of either reads "no `git push` is among that session's recorded
commands", which is "not supported", not "contradicted". The hook itself reads the whole command when it writes
`hides_result`, `hides_push`, and `hides_commit`, and notes the commit around a command that commits from the line's
copy too.

**What to do.** Have the hook write, from the whole command, which of the three the command runs (a field of its
own, as the `hides_` fields are), and have the readers take that first and the line's copy only for a record from
before. Or keep the line break on the line as a `;`. Either changes what the hook writes, so it is a dated entry on
ADR-122. Tests with a command of several lines for each of the three.

**Done, 26 December 2026,** the first way: the hook writes a field named `runs` on each line of a command, read from
the command whole, and every reader of "does this command run tests, commit, or push" goes by it
(`hook_record::Runs::of_line`). Recorded as ADR-122's second entry of that day. This also reads a push past where
the line cuts a long command, which the other way (keeping the line break as a `;`) would not have.

**Found and fixed with it:** `whose_commit::only_commit_moves` read only the first `git` of each part, so `git add`,
`git pull`, and `git commit` on three lines would have passed once such a command had notes to count.

**Checked:** nine guards broken on purpose, each failing a test (the list is in the ADR entry), and a control in each
test that reads the same session as an older hook wrote it.

**Not done:** the other readers of the line's copy (the list of commands worth a look, backlog 0867, and the
commands that touch what watches the tool) still read a command of several lines as one. **Not tried:** a real
session of Claude Code, and PowerShell.

