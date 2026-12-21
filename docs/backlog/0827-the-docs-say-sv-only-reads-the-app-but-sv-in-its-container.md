# The docs say sv only reads the app, but sv in its container is given the app's folder to write

**Status:** partly done: narrowing the mount (the folder read-only, the report folder and security-notes.md writable): not tried

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The `.mcp.json` `sv connect claude --docker` prints mounts the app's folder with no `:ro`
(`crates/sv-cli/src/connect.rs`, about lines 156 and 157), while the trusted-keys file is `:ro`. The documents and
guidance describe `sv` as only reading the app, so the Watch Later session took the writable mount for a mistake.

It is not one: `sv` writes its report into `stackvet-report/` in the app's folder (with its marker, lock, and holder
files), and the MCP tools write answers into `security-notes.md` (`crates/sv-check/src/notes.rs`, `Answers::set`). A
read-only mount would break both.

**What to do.** Make the words true: say what `sv` writes into the app's folder (its report folder, and answers in
`security-notes.md` when the tool asks), and that it changes nothing of the app's own code. Then consider whether the
mount can be narrowed, for example the folder read-only with only the report folder and the notes file writable.

**Built in part, 21 December 2026.** `sv connect --docker` now says beside the settings it prints that the container
may write into the app's folder on purpose, and what it writes there (its report folder and the answers in
`security-notes.md`), and that it never changes the app's own code (`WRITES_IN_THE_FOLDER`,
`crates/sv-cli/src/connect.rs`, with a comment at the mount). The guide was not given the same paragraph: it stands at
4,498 words of its 4,500-word budget (ADR-120). Tested by `crates/sv-cli/tests/connect_writes_in_folder.rs`, which
also holds that the mount is not `:ro`. What remains is narrowing the mount, which was not tried: a read-only folder
with the report folder and `security-notes.md` mounted writable over it, and what that does to a report folder that
does not exist yet.
