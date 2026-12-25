# An AI coding tool cannot ask cv anything

**Status:** done, 2026-12-25

**The owner's word, 25 December 2026: build it.** Asked whether a tool server for `cv` was worth considering, this
session answered yes, as this item has it (`cv check` only, files only, never `cv live`, fenced as `sv`'s is), and the
owner answered "let's add the cv MCP server to the list as well, please". Its decision record goes in the pull
request that builds it.

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 1). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is a new way in to `cv`
and needs a decision record.

**What happens.** The person `cv` is for never types `cv`. The tool that wrote the compose file should hear what is
wrong with it, as it hears `sv`'s findings through MCP.

**What to do.** An MCP server for `cv check`, files only and never `cv live`, fenced as `sv`'s is. Medium.

**Done, 25 December 2026.** `cv mcp` offers one tool, `configvet_check`, which runs `cv check`'s own rules over a
folder inside the folder the server was started for. It writes nothing, runs no outside tool, and cannot run
`cv live`. ADR-166 is its record, and lists what it does not do: no record of its calls, no time limit, 40 findings
to an answer, nothing that writes an AI coding tool's settings, and it has not been tried in a real AI coding tool.
