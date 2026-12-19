# Nothing tells a new app to write docs/ai-tools.md before the rule that needs it stops the tool

**Status:** open

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The rule `ai-tools-are-named-first` (`data/coding-rules.json`) says that if `docs/ai-tools.md` is
missing the tool stops and asks the owner first, but `stackvet_status`, `stackvet_spec`, `stackvet_plan`, and `sv
doctor` never mention the file, so the tool first learns of it partway through a build. Nothing in `crates/` names it.

**What to do.** `sv doctor` and `stackvet_status` say "not ready" when the rule is in the app's rules and the file is
missing, as they do for `AGENTS.md`, and the setup prompt asks for it at the start.
