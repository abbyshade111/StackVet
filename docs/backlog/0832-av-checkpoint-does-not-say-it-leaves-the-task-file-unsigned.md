# av checkpoint does not say it leaves the task file unsigned, and its --task-file is not in the newest release

**Status:** open

Found 19 December 2026, at the owner's word, by the session building Watch Later (`/Users/abigail/watch-later`; see backlogs 0820 to 0829), using Homebrew's `sv` and `av` 0.4.0 (`f5cbf90`) and `sv`'s MCP container. Checked against `main` at `f5fe520bb` before filing.

**What happens.** The owner edited Watch Later's `agentvet.toml` (adding `SECURITY.md` to `[may] write`) and ran `av
checkpoint /Users/abigail/watch-later`. The output named the build-loop record, the hook record, and the pass-through's
record, then the key, and said nothing about the task file. `av --help` in 0.4.0 shows only `av checkpoint <folder>`.

**Why.** `av checkpoint <folder> --task-file`, which records the owner's word for the task file (backlog 0791), is on
`main` (`crates/av-cli/src/checkpoint.rs`, `run_task_file`). But both its commits (`6ea9d6d27`, `fd756641c`) came after
`v0.4.0` was tagged, so the newest release has no way to sign the task file. On `main`, a plain `av checkpoint` still
signs the records alone and never mentions the task file. An owner who edits the file mid-run is not told that their
edit stays unsigned, so a report cannot tell their edit from the tool's.

**What to do.** A plain `av checkpoint` says, when the folder has a task file, whether it is signed as it stands now.
If it is not, it says `--task-file` signs it. Check what `av report` says of an `agentvet.toml` changed after the last
word for it, and that the change reads as the owner's or the tool's only when a signature shows which. As 0819 did for
the guide, the AgentVet documents name the release in which `--task-file` first comes (backlog 0830).
