# INSTALL.md says the hook runs before each command since 10 December, but sv 0.4.0 was cut before that work merged

**Status:** done, 18 December 2026

Found 18 December 2026, at the owner's word, while wiring a new app (`/Users/abigail/watch-later`) for the first real
trial of ConfigVet and AgentVet, after `brew upgrade sv av` to 0.4.0.

**What happens.** `docs/INSTALL.md`, in "AgentVet (`av`), StackVet's companion that vets the AI coding tool", says
"since 10 December 2026 the hook is also run before each command and each file write", and tells the reader to print
the hook again to get it. Homebrew's `sv` 0.4.0 (commit `f5cbf90`, merged 11 December 2026, 03:29 UTC) prints a hook
for `MessageDisplay`, `PermissionRequest`, `PostToolUse`, `PostToolUseFailure` and `Stop`, and no `PreToolUse`.
Backlog 0799, which added it, merged in pull request #2689 at 04:44 UTC the same night, 75 minutes after the
release was cut (`git merge-base --is-ancestor 62577cf31 f5cbf90` is false). So a reader who follows the page with
the newest release gets no line before a call, and a report on their record says the record holds no such line, as
the page says it will for an old hook, though they did just what the page asked.

The same is likely true of the other "since 10 December" and "since 11 December" paragraphs in that section (the
helper's id on a line, the three more claims), which were not checked against 0.4.0.

**What to do.** In `docs/INSTALL.md`, name the release each of these first comes in, not only the date it merged,
and until that release is out, say that a copy built from `main` has it and the newest release does not. A test that
fails when the page names a hook event that the released `sv connect claude --hook` does not print would keep the
two together. Cutting a release that holds 0799 also closes it.

**Done, 18 December 2026.** Each dated change in the hook's paragraphs of `docs/INSTALL.md` now names the release that
first has it, read from git, not guessed: the 9 December change, and the first two of 10 December (the commit's name,
the command left running), are in `v0.4.0`; the line before a call (0799), the run kept until the asked call (0801),
the three more claims (0780, with 0806's paragraph under it), and the helper's id (0785) came after it, and are marked
"after sv 0.4.0: in a copy built from `main`, in no release yet". A sentence before them says what that means and that
printing the hook again with 0.4.0 does not bring them. Confirmed on the tag: `v0.4.0`'s `hook_block` prints no
`PreToolUse`. `crates/sv-cli/tests/install_releases.rs` fails when a dated change names no release, names one past the
version in `Cargo.toml`, or says "after sv X" once `Cargo.toml`'s version has moved past X, which a release must do
(ADR-108); so cutting the next release turns it red until the page names that release. Tried by taking a marker out:
the test named that paragraph. The item's suggested test, on hook event names, does not fit: the page names no events,
so the test reads the releases the page names instead. The AgentVet page has the same fault, filed as backlog 0830.
