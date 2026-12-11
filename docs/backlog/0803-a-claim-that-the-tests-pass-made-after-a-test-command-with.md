# A claim that the tests pass, made after a test command with no end recorded, is read against an earlier run

**Status:** claimed by bold-roentgen, 11 December 2026

Found in the build of backlog 0799, 10 December 2026.

**What happens.** Since backlog 0799 the hook keeps a line when the tool goes to run a command, and a report says
for how many such calls no end is recorded. The reading of a claim that the tests pass does not use those lines
yet. If the tool runs the tests and they pass, then goes to run them again and that run is stopped partway (or is
still running), and the tool then says the tests pass, the claim is read against the earlier run that has an end:
"the last test command in that session had finished without an error". The record holds a later test command with
no end, and the sentence does not say so.

**Where.** `crates/av-record/src/hook_record.rs`, where `read` follows each session's last test command, and
`crates/av-record/src/claims.rs`, where `av` judges a claim found in a transcript. Both pass a line kept before a
call over (`crates/av-record/src/hook_before.rs` has what such a line can and cannot show).

**What to do.** A test command the tool went to run, with no end recorded, after the last one that has an end,
should make the claim one the record cannot bear out, said as a command left running is (backlog 0797): the
record does not say how that run ended, and it may not have run at all. Not "the record shows otherwise": the
call may have been refused before it ran. This changes what a report concludes of a claim, so it wants a dated
entry on ADR-122, and **the owner is asked first.**
