# Pasting the block sv connect prints drops av proxy and the other parts of a server entry already there

**Status:** partly done: the setup prompts that run `sv connect` saying the same (docs/prompts is code-owned)

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see
backlogs 0820 to 0832).

**What happens.** To give the container the owner's trusted keys (backlog 0831), `sv connect claude --docker ...
--keys ...` printed a fresh `stackvet` server entry. Watch Later's entry was already more than that: AgentVet's `av
proxy` wraps the command so the pass-through keeps its record, and the entry has the loop-notes mount and
`XDG_STATE_HOME`. Pasting the block as printed, as the line on standard error ("Put this in .mcp.json") invites, would
have dropped all three without a word, and the pass-through's record would simply have stopped. The session merged the
file by hand for the owner.

**Why.** `sv connect` prints and never writes (ADR-101), and it does not read the settings file it is printing for, so it
cannot see what is already there.

**What to do.** When the tool's settings file in the folder already has a `stackvet` entry, `sv connect` reads it, and
says on standard error what the printed block would drop: an `av proxy` wrapping, a mount, an environment variable. It
also says how to keep them, or prints the block with the `av proxy` wrapping kept. It still writes nothing. The setup
prompts that run `sv connect` say the same.

**Built in part, 21 December 2026.** When the named tool's settings file in the folder already has a `stackvet` entry,
`sv connect` reads it and says on standard error what pasting the printed block over it would drop: an `av proxy`
wrapping (so AgentVet's pass-through would stop keeping its record), another program the server is started with, a
mount, an environment variable, or another setting of the entry; and how to keep them. A file that is not plain JSON
is said to need a look. It still writes nothing (`what_pasting_drops`, `crates/sv-cli/src/connect.rs`). Tests:
`crates/sv-cli/tests/connect_existing_entry.rs`. What remains is the setup prompts that run `sv connect` saying the
same; they are code-owned.
