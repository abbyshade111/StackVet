# stackvet_status does not say when the MCP server is a different build from the sv on the computer

**Status:** open

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The MCP container said "sv 0.4.0 (commit 92b9d73…)" while Homebrew's `sv`, `av`, and `cv` 0.4.0
said `f5cbf90`. The image is published from each push to `main` and takes that push's commit
(`SV_GIT_COMMIT=${{ github.sha }}`, `.github/workflows/rust.yml`), so the same version number names two builds.
`stackvet_status` shows only the server's own version line (`crates/sv-cli/src/mcp/tools.rs`), and `sv connect
--docker` names the image with no tag, which was the owner's choice of 22 November 2026 (backlog 0721, part 5), and
warns beside it.

**What to do.** Say plainly, in `stackvet_status`, that the server's version line is the container's and may not be the
release of the same number. Consider whether a version number on an image built from `main` should carry the commit,
or a `-dev` mark, so two builds never share one name. The untagged image stays the owner's decision unless they
revisit it.
