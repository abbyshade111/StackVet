# av report reads an HTTP 400 that carries the protocol's own error as refused before the protocol answered

**Status:** done, 13 December 2026

Found in the trial of backlog 0781, 13 December 2026 (ADR-159, Later, 13 December 2026, "the pass-through over HTTP
tried in a real session"). Severity: low. It changes how one line of a report reads, and no call is missed.

**What was seen.** A `tools/call` sent by hand through `av proxy --to` in the 2026-07-28 protocol, missing the
`Mcp-Method` header that revision requires, was answered by the MCP project's example server (2.4.1) with HTTP 400
and a JSON-RPC error in the body (code -32020, "the request headers and body disagree"). `av proxy` wrote it down as
`refused-http` with status 400, and `av report --proxy-record` said it was "refused by that address before the tool
server's protocol answered (an HTTP status such as 401 or 403, as when the tool's settings hold no sign-in the server
takes)". The protocol did answer: the server, speaking that revision, answered with an HTTP error status that
carried the protocol's own error. Whether the revision's text asks for that was not read.

**Where.** `crates/av-cli/src/proxy_http.rs`, the end of the relay: any status outside 200 to 299 is written down as
`Answer::RefusedHttp { status }` without reading the body. The words are in `crates/av-cli/src/main.rs`
(`proxy_lines`), and the counts in `crates/av-record/src/proxy_seen.rs`.

**What to do.** Read the body of an answer outside 200 to 299 as the body of one inside it is read: when it is a
JSON-RPC error answering the call's id, write the call down as the protocol's error (turned down by the server),
keeping the status beside it; when it is not, keep `refused-http`. Say in the report which it was. The stand-in
server in `crates/av-cli/tests/proxy_http.rs` answers its 401 and 403 with no JSON-RPC body, so it needs a case that
answers 400 with one. ADR-159 gets a dated entry, since it changes how an answer is counted.

**Done when** a call answered with an HTTP error status and a JSON-RPC error body is counted as turned down by the
server, one with no such body is still said to be refused before the protocol answered, and a test holds each.

**Seen since, 13 December 2026:** `av report --timeline` does not know the `refused-http` answer at all.
`of_proxy_line` in `crates/av-record/src/timeline.rs` has no arm for it, so such a call reads "answered in a way
this reader does not know (refused-http)". Whichever way this item reads a status outside 200 to 299, the timeline
should say it in the same words as the report.

**Claimed 13 December 2026, at the owner's word ("After that go ahead with 0812"). Proposed, to be accepted in the
pull request that builds it, as a dated entry on ADR-159:**

- **Read the body of an answer outside 200 to 299** the way one inside it is read, with the same limits on size
  and form. When it holds a JSON-RPC error answering the call's id, the call is written down as `refused`, with
  the server's own code, and the HTTP status kept beside it (`"status"` on the line). When it holds no such error,
  or is not JSON, or cannot be read, the call stays `refused-http`, as now.
- **The report says which.** A `refused` line with a status reads as turned down by the tool server, naming its
  code and the status it came with, and is counted with the other calls the server turned down, which is how a
  call refused and then made again is found. `refused-http` keeps its words: refused by the address before the
  protocol answered.
- **The timeline says the same,** in the report's words, for both, and a line written before this (`refused` with
  no status, `refused-http`) reads as it did.
- **Tests:** the stand-in server in `crates/av-cli/tests/proxy_http.rs` gains a 400 answered with a JSON-RPC error
  body, beside its 401 and 403 with none; the record's reader and the timeline each get a case; and each guard is
  broken on purpose to see what catches it.

**Built 13 December 2026,** as proposed: ADR-159, "Later, 13 December 2026: an HTTP error status that carries the
protocol's own error is a call turned down". The timeline also had no words for `answered-elsewhere`, and now has
them.
