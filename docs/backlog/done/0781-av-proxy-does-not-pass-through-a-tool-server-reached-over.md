# av proxy does not pass through a tool server reached over HTTP

**Status:** done, 13 December 2026

Filed by the stock-take of 10 December 2026, at the owner's word ("go ahead with stock-take first"): each note in ADR-159 and in the design entry (`docs/design/0397-agentvet-a-companion-that-vets-the-agent-what-it-did-what-it.md`) that names something not built was checked against `main`, and what is still true is an item of its own.

**Where the note is.** ADR-159, part 6 (21 November 2026): "Not built here: a tool server reached over HTTP is not
passed through, only one started as a command".

**What was checked.** `crates/av-cli/src/proxy.rs` starts a command and relays its input and output; nothing in it
speaks HTTP. A tool server set up by address is therefore never seen by `av`, and the report says of such tools
only that a tool called some other way than through `av proxy` is not seen.

**A first step.** Decide the shape before any code: a pass-through for HTTP has to open a connection of its own to
the server the tool names, which decision 10 and "The fence" in `docs/ARCHITECTURE.md` do not allow today. So the
claim carries a proposal, and **the owner is asked first.** Read how each AI coding tool is pointed at an HTTP tool
server, and whether it can be pointed at a local address instead, before proposing.

**The owner's word, 10 December 2026** (asked in the backlog review of that day, with a recommendation): yes, to local addresses only (localhost) for now: a session reads how each AI coding tool is pointed at an HTTP tool server and whether it can be pointed at a local one, and brings back the proposal, with the change to "The fence", before any code (ADR-159, Later, 10 December 2026).

**The proposal, 11 December 2026.** Read and written, and waiting for the owner: ADR-159, "Later, 11 December
2026, proposed: a pass-through for a tool server reached over HTTP on this computer". It has five choices that are
the owner's. No code is written until the owner has read it.

**The owner's answers, 11 December 2026.** The owner read the proposal and made its five choices, each the one
recommended: Rust's standard library and no new dependency; the `Host` header set to the server's and a request
with a wrong `Host` or `Origin` refused; the person starts it at a terminal and `av` edits no settings; a browser
sign-in left out and said so; the oldest way of speaking relayed and not matched. The questions and answers are in
ADR-159, "Later, 11 December 2026: the owner's answers to the pass-through proposal". The build comes after 0803,
0805, and 0808, at the owner's word, in a pull request of its own; the claim stays with this session for it.

**Built, 11 December 2026.** `av proxy --to <address> --port <port>`, as the proposal and the owner's five choices
say: ADR-159, "Later, 11 December 2026: as built, the pass-through for a tool server reached over HTTP". Held by
its own tests against a stand-in tool server. **What is left:** the trial the proposal names, a real tool server over
HTTP on the practice computer with Claude Code pointed at the pass-through in a real session, which needs the
owner's go-ahead. The item is done when that trial has been run and its findings written down.

**Taken off hold for the trial, 13 December 2026, at the owner's word** ("I'm ready to do the trial for 0781
whenever", and "I'm okay with the download as well"). The set-up the owner agreed to: one Claude Code session made
for the trial, never one of the owner's, on a small model; the MCP project's example server,
`@modelcontextprotocol/server-everything` 2.4.1, run inside Docker's `node` image so nothing is installed on the
Mac; a throwaway practice folder; and the owner at the keyboard once, to allow the new tool server. What is tried
and what is found go into ADR-159 apart, and the item is done when they are written down.

**Done, 13 December 2026: the trial.** Claude Code in the desktop app took the local address and its calls passed
through and were written down, with no header in the record; both protocol revisions passed through by hand. What
was tried and what was found are in ADR-159, "Later, 13 December 2026: the pass-through over HTTP tried in a real
session". One fault found is backlog 0812.
