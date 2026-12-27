# cv has nothing it can read for Tailscale Serve, which decides whether an identity header can be forged

**Status:** claimed by cloud session funny-thompson, 2026-12-27

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** Tailscale Serve's setup is the state of its command (`tailscale serve --bg --https=8443
http://127.0.0.1:8770`), not a file, so the one setting that decides whether the trusted `Tailscale-User-*` header can
be forged is outside `cv`, and nothing says so. "tailscale" appears nowhere in `crates/` or `docs/`.

**What to do.** Either read a saved `tailscale serve status --json` the person puts in the folder, or list Serve under
not examined whenever the compose file binds to `127.0.0.1` and the app reads a `Tailscale-User-*` header. The same
question stands for other identity-giving proxies (backlog item on proxy-header identity, filed with this one).
