# A git symbolic-ref that only reads is listed as writing a remote's note by hand

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026. Not reproduced by running.

`crates/av-record/src/watcher.rs::remote_note` lists any `git symbolic-ref` that names `refs/remotes/`. With one name,
`git symbolic-ref refs/remotes/origin/HEAD`, a common way to ask for the default branch, it only reads. It is then
listed as "a command that writes one of git's notes", and a later push in that session whose command hides how it went
is no longer borne out. ADR-122 (26 December 2026, the fourth) says a command that reads a note is not listed. Count
`symbolic-ref` only with a second name or with `-d` or `--delete`, and test both forms.
