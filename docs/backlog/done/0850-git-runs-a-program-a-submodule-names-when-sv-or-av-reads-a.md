# Git runs a program a submodule names when sv or av reads a commit that moves it

**Status:** done, 23 December 2026

Found 23 December 2026 by the deep review of StackVet, ConfigVet, and AgentVet at the owner's word, checked against `main` at `a2d694c` and reproduced that day; the owner asked for the review's findings to be fixed in its order of priority. Written with its fix, not before: the repository is public, and `SECURITY.md` asks that a fault of this kind not be described in the open while it stands.

**What happens.** `sv report` and `av report` read the app's last commits with `git show`. Every setting of the app's own repository that can start a program is switched off for that command (ADR-032), but `diff.submodule` is not one of them: set to `diff`, it has git start a second git inside the submodule to show what the move changed, and that second git reads the submodule's own settings and its own `info/attributes`, where a `textconv` program runs. The overrides are handed down to it, and they switch off `diff.external`, not a `textconv` named for a diff driver of the submodule's choosing. So a repository somebody else prepared, with a submodule and one commit that moves it, runs a program of theirs on the computer of whoever asks for a report on it. The outside tools' environment had the same gap.

**What to do.** Fix `diff.submodule` to `short` wherever the overrides are given, and on the command line of the one `git show` that reads commits.

**Built, 23 December 2026.** `OVERRIDES` and `ENV_OVERRIDES` in `crates/sv-check/src/git.rs` each gain `diff.submodule=short`, and `git_changes::read` passes `--submodule=short` too (ADR-032, Later, 23 December 2026). Tests: `crates/sv-check/src/git_submodule_diff_tests.rs`, which first shows plain git running the planted program, so a git that stops doing so fails the test rather than passing it. With the two overrides removed, both tests fail.
