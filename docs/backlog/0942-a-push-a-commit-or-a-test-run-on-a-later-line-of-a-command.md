# A push, a commit, or a test run on a later line of a command of several lines is not read as one

**Status:** claimed by cloud session funny-thompson, 2026-12-26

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
