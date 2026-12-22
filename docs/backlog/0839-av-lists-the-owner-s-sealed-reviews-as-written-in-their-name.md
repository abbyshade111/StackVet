# av lists the owner's sealed reviews as written in their name, though it trusts the key that sealed them

**Status:** partly done: a file the tool's commit added or changed that the hook record, when read, shows no write of (such as .mcp.json and agentvet.toml): saying the commit is the tool's but the write is not in the record; and the seals in the notes files, which av still reads as written

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0833), reading the owner's `av report` with the hook record, the pass-through's record and the
transcript, using Homebrew's `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP image `904046d`. Checked against `main` at
`2585a83e8` before filing.

**What happens.** Under "Written in your name" the report listed 22 lines: for each of the 11 entries the owner
sealed with `sv review` at their own terminal, "an entry was given as yours (`by = "owner"`)" and "a seal was
written, which only `sv review` at your own terminal makes". The tool did commit them, with its `Co-Authored-By`
trailer. But the seals are the owner's. The same report trusts that owner's key
(`SHA256:mj7vAEAPQtO+BEaJI1W+Yc08wrp3gnHpnLzvSplvf0I`, from the computer's list of trusted keys) for their checkpoints.
Likewise, `.mcp.json` and `agentvet.toml` are "added" and "changed" by the tool, from the commit alone. The owner wrote
both. The hook record read in the same run shows no write of either by the tool.

**Why.** av reads authorship from the commit's trailer. It says outright that it does not check seals ("`sv report`
does"), and it does not set a commit's files against the hook record's writes.

**What to do.** Check each seal against the trusted list av already reads for checkpoints, and leave out the entries
whose seal is good, or list them once as "sealed by you; committed by the tool". When the hook record was read and
shows no write of a file the tool's commit added or changed, say that the commit is the tool's but the write is not
shown in the record. Keep the line when the record shows the tool wrote it.

**Built in part, 22 December 2026.** Each seal a tool's commit added to `stackvet.toml` is now checked over its entry's
fields against the owner's review key and list of trusted keys, as `sv report` checks it, for the file as that commit
left it (`sv_check::owner_seals::every`, `sv_check::git::file_at`, `crates/av-record/src/owner_sealed.rs`). A seal
that holds and was not in the file before that commit is the owner's: its line, and the `by = "owner"` lines when every
entry the commit added or changed in the owner's name carries such a seal, are listed once per file as "lines in your
name, on entries you sealed through `sv review`", never as written in the owner's name. A seal copied from an older
entry, or a line cut short that more lines share than holding seals do, is listed as before. Tests:
`crates/av-cli/tests/owner_sealed_report.rs`. What remains: the files the commit added or changed that the hook record
shows no write of, and the seals in the notes files.
