# sv has no way to say an app takes its identity from a trusted proxy's header

**Status:** open

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** Watch Later has no passwords and no sessions: Tailscale Serve signs people in and hands the app a
`Tailscale-User-Login` header. With `auth = true` the plan still applies the password requirements (V6.2) and the
session requirements (V7) to it, and `[stack.run.users]` can only drive a sign-in form, so `sv report --run` marks every
signed-in check not assessed. `Capabilities` and `AuthSection` in `crates/sv-manifest/src/lib.rs` have nothing for a
proxy or a header. The same holds for oauth2-proxy, Cloudflare Access, and Google's IAP.

**What to do.** A manifest form such as `auth = { via = "proxy-header", header = "Tailscale-User-Login" }`, after
reading ASVS's text for each requirement it touches, so that `sv` (a) marks the password and session requirements not
applicable and says why, (b) adds the requirement that only the proxy can reach the app, since a header anyone can send
is no identity, and (c) lets `--run` sign in as users A and B by sending the header. A decision (what counts as
evidence), so it wants an ADR.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: yes, build it, since it comes from the owner's own app, where every
signed-in check reads "not assessed" today. It still wants its decision record (what counts as evidence), written
as proposed in the claim and accepted in the pull request that builds it.
