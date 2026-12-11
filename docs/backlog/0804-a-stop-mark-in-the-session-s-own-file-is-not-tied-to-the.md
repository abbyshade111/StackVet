# A stop mark in the session's own file is not tied to the line the hook keeps before a call

**Status:** claimed by bold-roentgen, 11 December 2026

Found in the build of backlog 0799, 10 December 2026.

**What happens.** With `--hook-record` and `--transcript` together, `av` reads Claude Code's mark beside its answer
to a call (backlog 0798) and ties it to an asking in the hook record by the session and the call's fingerprint. A
marked call that nobody was asked about is listed apart, by its line in the session's file, because the hook
record held nothing to tie it to. Since backlog 0799 the hook record does hold something: the line kept before the
call, with the same fingerprint. The two are not yet put side by side, so a report can list the same stopped
command twice: once as "went to run a command, with no asking and no end recorded", from the hook record, and once
as a call the session's file marks as stopped, with nothing to say they are the same call.

**Where.** `crates/av-record/src/marks.rs` (`set_against`), and `crates/av-record/src/hook_before.rs`, which keeps
each such call's session, tool, and fingerprint while it reads and hands a report only the time, the tool, and the
command.

**What to do.** Tie a mark to a call with no end recorded as one is tied to an asking, and say it beside that
call: "the session's own file marks this call as stopped while it was running". The mark is the tool's own file's
word, as it is beside an asking, and changes no count. No new reading of the session's file is needed: the same
two marks, tied to one more kind of line.
