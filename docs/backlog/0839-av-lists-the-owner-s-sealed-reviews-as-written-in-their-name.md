# av lists the owner's sealed reviews as written in their name, though it trusts the key that sealed them

**Status:** open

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
