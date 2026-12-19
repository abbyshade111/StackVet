# The hook sv connect prints names sv's versioned Homebrew folder, which the next brew upgrade deletes

**Status:** done, 18 December 2026

Found 18 December 2026, at the owner's word, while wiring a new app (`/Users/abigail/watch-later`) for the first real
trial of ConfigVet and AgentVet, with `sv` installed by Homebrew.

**What happens.** `sv connect claude --hook`, run with Homebrew's `sv` 0.3.1, printed hook commands naming
`/opt/homebrew/Cellar/sv/0.3.1/libexec/sv`. `brew upgrade sv av` then built 0.4.0, and its cleanup step removed
`/opt/homebrew/Cellar/sv/0.3.1/`, so a hook pasted as printed would now run a program that is not there. Claude Code
reports a failing hook and carries on, so the hook record, and every `av report --hook-record` that reads it, would
quietly stop growing at the upgrade: the record would look like a session that did nothing. `sv` 0.4.0 prints
`/opt/homebrew/Cellar/sv/0.4.0/libexec/sv`, so the same happens again at the next upgrade. The hook the owner's other
app has used since 22 November names `/opt/homebrew/bin/sv`, Homebrew's link, and has survived the same upgrade.

**Where.** `crates/sv-cli/src/connect.rs`, `hook_for`: `std::env::current_exe().and_then(|p| p.canonical())`.
Resolving the link is what turns `/opt/homebrew/bin/sv` into the Cellar path. `sv connect` with no `--hook`, for an
installed `sv`, takes its program the same way (`Runner::Installed`), so the MCP block it prints likely has the same
fault; not tried.

**What to do.** Print a path that survives an upgrade: the path `sv` was started by when that is a link on the
`PATH` (Homebrew's `bin/`, Scoop's shim), and the resolved path only when there is no such link. Say in the line on
standard error which was printed and why. Then a check, in `av report --hook-record` or `sv doctor`, that the program
a hook names exists, since a hook that stopped running and an agent that stopped working look the same in the
record. Check Scoop's install for the same fault: its versioned folder (`apps/sv/<version>/`) is removed by
`scoop cleanup`.

**Done, 18 December 2026.** `sv connect`, the hook and the MCP block alike, now names `sv` by the copy the `PATH` finds
when that is this very program (Homebrew's `bin/sv`), else by the package manager's lasting link (Homebrew's `opt/sv`,
Scoop's `apps/sv/current`), and by the real place only when nothing that lasts longer leads to it; the line on standard
error says which and why (`crates/sv-cli/src/connect/lasting.rs`). Scoop had the same fault, by its shape: its shim is a
program of its own, not a link, so the `current` link is what is named there. `sv doctor` now has a "hook" line that says
"not ready" when the program the hook in `.claude/settings.local.json` or `.claude/settings.json` names is gone
(`crates/sv-cli/src/doctor/hook.rs`). Tested on folders laid out as Homebrew and Scoop lay them out, made of real links,
including an upgrade that removes the old version's folder, and end to end with the real `sv` reached through a link on
the `PATH`; `sv doctor` read the Watch Later app's real hook as ready (it names `/opt/homebrew/bin/sv`). Not tried
through a real Homebrew or Scoop install, which needs a release that holds this, nor on Windows. The commands the MCP
server hands back to type at once still name the real place (ADR-101, Later, 18 December 2026).
