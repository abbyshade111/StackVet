# Nothing tells a new app to write docs/ai-tools.md before the rule that needs it stops the tool

**Status:** done, 26 December 2026

Found 18 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`, a Flask and SQLite app behind Tailscale Serve; identity comes from the `Tailscale-User-Login` header, with no passwords or sessions, and an iOS Shortcut posts with a bearer token), the first real build with ConfigVet and AgentVet (backlogs 0818 and 0819), using Homebrew's `sv`, `av` and `cv` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Its evidence is in that app's folder (`stackvet.toml`, `cv-report/`, `.stackvet/build-loop.jsonl`). Checked against `main` at `80ec188b8` before filing; the line numbers are from that commit.

**What happens.** The rule `ai-tools-are-named-first` (`data/coding-rules.json`) says that if `docs/ai-tools.md` is
missing the tool stops and asks the owner first, but `stackvet_status`, `stackvet_spec`, `stackvet_plan`, and `sv
doctor` never mention the file, so the tool first learns of it partway through a build. Nothing in `crates/` names it.

**What to do.** `sv doctor` and `stackvet_status` say "not ready" when the rule is in the app's rules and the file is
missing, as they do for `AGENTS.md`, and the setup prompt asks for it at the start.

**Built in part, 21 December 2026.** `sv doctor`, and so `stackvet_status`, which gives the same answers, has a line
"list of AI tools": not ready when the StackVet section of AGENTS.md names `docs/ai-tools.md` and the file is missing,
saying what to write in it; ready when it is there; and no line when the app's rules do not name it
(`ai_tools_list`, `crates/sv-cli/src/doctor.rs`). Tested by `crates/sv-cli/tests/doctor_ai_tools_list.rs`. The setup
prompt asking for the file at the start is what remains: `docs/prompts/` is code-owned, and a cloud session does not
open a pull request that changes it (CLAUDE.md).

**Done, 26 December 2026.** The build prompt (prompt 5 on `docs/prompts/setup.md`, and the guide's step 4, word for
word) has a new step 3, before any code is written: look for `docs/ai-tools.md`; say that StackVet's rules have the
tool use only the AI tools that file names, and stop and ask when it is missing; and, when it is missing, ask the
owner which AI tools may be used on the app and what kinds of data each may be given, and write the file from those
answers. The words are `sv doctor`'s. The steps after it move down by one, and the page's "What happens next" list
says the tool will ask. The step took the guide past its 4,500-word budget, and the owner, asked, raised it to 4,600
(ADR-120, Later, 26 December 2026). Held by `crates/sv-cli/tests/setup_prompt_asks_first.rs`.
**Not verified:** no build was started from the changed prompt, in any AI tool.
