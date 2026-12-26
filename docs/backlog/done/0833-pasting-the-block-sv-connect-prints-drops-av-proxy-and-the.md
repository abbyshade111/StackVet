# Pasting the block sv connect prints drops av proxy and the other parts of a server entry already there

**Status:** done, 26 December 2026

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

**Done, 26 December 2026.** Both versions of prompt 3 on `docs/prompts/setup.md`, the two prompts that run `sv
connect`, now say it. Where the command is run, the tool reads what it prints on standard error too, and when that
says a `stackvet` entry is already there and what pasting the block over it would drop, it tells the owner and keeps
those. Where the entry is written, a file that already has a `stackvet` entry is not written over: the tool says what
the entry there has that the printed one does not (AgentVet's `av proxy` in front of the command, a mount, an
environment variable), keeps those, and changes only what needs changing. **What the prompt cannot lean on:** the
prompts run `sv connect` with no tool named, since they name no app (backlog 0396), and `sv connect` reads a settings
file only for a tool it is named (`what_pasting_drops`), so from these prompts it says nothing of an entry already
there. That is why the prompt has the tool compare the two entries itself. Held by `crates/sv-cli/tests/setup_prompt_asks_first.rs`.
**Not verified:** no setup was run from
the changed prompts, in any AI tool.
