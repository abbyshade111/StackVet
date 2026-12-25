# The record does not say why av has no MCP server

**Status:** done, 2026-12-25

**The owner's word, 25 December 2026: `av` stays off MCP.** Asked whether a tool server for `av` was worth
considering, this session recommended against it, for the reason this item gives, and the owner answered "I agree
with all your recommendations from earlier as well, please proceed when ready". The entry on ADR-159 goes in the pull
request that closes this.

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 9). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is the owner's decision
to record.

**What happens.** `sv` has an MCP server and `cv` may get one (backlog 0898). A tool the agent can
call would let the watched tool read its own report, and ask what `av` can see before it acts.

**What to do.** A dated entry on ADR-159 saying `av` stays off MCP and why, once the owner agrees.

**Done, 25 December 2026.** ADR-159 has the entry, "Later, 25 December 2026: `av` has no tool server, and why".
