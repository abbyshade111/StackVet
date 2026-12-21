# cv check --help says cv check does not know --help

**Status:** done, 21 December 2026

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** `cv check --help` prints "cv check does not know --help", then the general usage, and exits as
failed. `parse` turns every unknown `--` word into that error (`crates/cv-cli/src/main.rs`, about lines 83 to 114).
Only `cv --help` and `cv live --help` are handled; `cv export --help` and `cv verify --help` fall into their usage
errors the same way.

**What to do.** `--help` and `-h` after any subcommand print that subcommand's own usage and exit without an error.
A test runs each subcommand with `--help`.

**Built, 21 December 2026.** `--help` or `-h` anywhere after `check`, `live`, `verify`, or `export` prints that
subcommand's own usage and exits 0 (`asks_for_help` and the `*_USAGE` texts, `crates/cv-cli/src/main.rs`). Any other
unknown word is still refused as before. Tested by `crates/cv-cli/tests/subcommand_help.rs`.
