# The hook sv connect prints names sv's versioned Homebrew folder, which the next brew upgrade deletes

**Status:** claimed by kind-mestorf-5f908a, 18 December 2026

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
