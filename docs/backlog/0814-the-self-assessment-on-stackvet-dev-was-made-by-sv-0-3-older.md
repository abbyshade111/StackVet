# The self-assessment on stackvet.dev was made by sv 0.3, older than the workspace's 0.4.0

**Status:** claimed by bold-roentgen, 14 December 2026

Filed 14 December 2026 from GitHub issue #2776, the weekly freshness check of stackvet.dev (`.github/workflows/site-weekly.yml`), at the owner's word ("there's an issue logged on GitHub to refresh the self assessment with the updated sv version").

**What the check found.** `docs/website/self-assessment/summary.md` says it was produced by `sv` 0.3.0 on 22 November 2026, and the workspace is at 0.4.0. Nothing was deployed.

**What doing it means,** as `docs/website/self-assessment/README.md` says: `sv report . --out <a folder outside the repository>` from the repository's own folder, on today's `main`, with the outside tools that are installed, without `--run`; first moving out what git ignores but `sv` would read; and with the owner's set-asides signed in that folder. Then `summary.md`, `sbom.cdx.json`, and the README's paragraph on how it was made are made again from the new report, as backlog 0723 did for 0.3.0.

**The owner's word, 14 December 2026, for the run:** the main folder's `main` is fast-forwarded to today's; `.claude/worktrees/` and the untracked `AGENTS.md` are moved out of it for the run and put back right after. Deploying the site is a separate step, the owner's to approve after reading the new summary. A finding that is new since 0.3.0 is the owner's to go through in `sv review`, at their own terminal.
