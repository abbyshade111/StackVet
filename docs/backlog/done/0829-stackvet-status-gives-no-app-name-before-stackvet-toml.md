# stackvet_status gives no app name before stackvet.toml exists

**Status:** done, 21 December 2026

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The owner asked the tool to check that `stackvet_status` names watch-later; before `stackvet.toml`
was written its `appName` was null. That is as designed: the name is read from `stackvet.toml`
(`crates/sv-cli/src/mcp/tools.rs`), and the text says the folder has no `stackvet.toml` yet (backlog 0541). But a
person reading the field sees nothing.

**What to do.** Either give the folder's name in a separate field, such as `folderName`, marked as the folder's and not
the app's, or say in the text that the name comes from `stackvet.toml` once it is written. Leave `appName` as the name
the app gives itself, so nothing reads a folder's name as one.

**Built, 21 December 2026.** `stackvet_status` gives `folderName`, the folder's own name, in its structured result
beside `appName`, which stays the name stackvet.toml gives the app; and its opening line, for a folder with no
stackvet.toml, says the app has no name until one is written there and that `folderName` is the folder's, not the
app's (`crates/sv-cli/src/mcp/tools.rs`, schema in `catalog.rs`). Tests:
`crates/sv-cli/src/mcp/status_folder_name_tests.rs`.
