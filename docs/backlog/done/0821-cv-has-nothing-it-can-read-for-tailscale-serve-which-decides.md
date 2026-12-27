# cv has nothing it can read for Tailscale Serve, which decides whether an identity header can be forged

**Status:** done, 2026-12-27

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** Tailscale Serve's setup is the state of its command (`tailscale serve --bg --https=8443
http://127.0.0.1:8770`), not a file, so the one setting that decides whether the trusted `Tailscale-User-*` header can
be forged is outside `cv`, and nothing says so. "tailscale" appears nowhere in `crates/` or `docs/`.

**What to do.** Either read a saved `tailscale serve status --json` the person puts in the folder, or list Serve under
not examined whenever the compose file binds to `127.0.0.1` and the app reads a `Tailscale-User-*` header. The same
question stands for other identity-giving proxies (backlog item on proxy-header identity, filed with this one).

**Done, 27 December 2026.** The second of the two ways above, made general: where stackvet.toml says a proxy names
who is signed in (ADR-171), `cv check` reads the compose service built from the folder for a port open to more than
the host itself (`cv.identity-header-open-port`, a finding against V4.1.3), never credits a port on the host alone,
and always lists the proxy itself as not examined, saying where Tailscale Serve's setup can be seen (ADR-157, Later,
27 December 2026). A saved `tailscale serve status --json` is not read, and that entry says why. Not verified: the
app this was found on, and any real proxy. A rule for an nginx or Caddy file is backlog 0965.
