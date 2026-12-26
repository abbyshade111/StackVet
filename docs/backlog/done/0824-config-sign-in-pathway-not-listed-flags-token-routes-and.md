# config.sign-in-pathway-not-listed flags token routes, and gives every route in a file one fingerprint

**Status:** done, 2026-12-26

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The rule flagged `POST /setup/token` and `POST /setup/token/revoke`, the routes that make and
revoke the iOS Shortcut's token, as ways to sign in missing from the list. The first hands out a credential and arguably
belongs in the list; revoking one is not a way in. The rule matches a route's path segment against a list that holds
`token` (`SIGN_IN_PATH`, `crates/sv-check/src/sign_in_paths.rs`, about lines 29 to 34).

Both findings had one fingerprint, `dc78a23c6d544890`. A rule whose id starts with `config.` is not counted as reading
code (`crates/sv-check/src/finding.rs`, about lines 328 to 341), so its fingerprint is made from the rule, the file,
and the title alone (`crates/sv-check/src/review.rs`), and the title is the same for every route. One `sv review`
verdict on one route therefore sets aside every route the rule flags in that file, including one added later.

**What to do.** Put the route in this rule's fingerprint (and look for other `config.` rules that flag several things
in one file). Leave out a route that only takes away a credential, such as one ending in `revoke`, or say why it is
kept.

**Built,** 26 December 2026 (ADR-123, Later, of that day).

- **The way in is in the finding's title,** so each has a fingerprint of its own. With the one title they had, the
  same findings have one fingerprint: the test shows both.
- **A route that only takes a credential away is left out:** a path ending in `revoke`, `revoked`, `revocation`,
  `logout`, `signout`, `signoff`, or `invalidate`, or a route whose only method is `DELETE`. `POST /setup/token`
  stays, as the item says it arguably should.
- **A verdict already given on this rule stops matching,** and the finding comes back once under its own title.
- **The other `config.` rules were looked at,** by reading: twelve have the same fault and are backlog 0933.
- **Not verified:** the app this was found on, which is on the owner's Mac.
