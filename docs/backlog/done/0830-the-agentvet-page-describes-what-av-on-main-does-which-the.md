# The AgentVet page describes what av on main does, which the newest release does not

**Status:** done, 22 December 2026

Found 18 December 2026 while building backlog 0819, which is about the same fault in `docs/INSTALL.md`.

**What happens.** `docs/website/agentvet-page.md` says "Since 11 December 2026 five more things are set beside an
asking that did not run" (backlog 0782). That came in commit `20aff5846`, after `v0.4.0` was tagged, so a reader with
the newest release does not get it. The page is likely to describe other work from after 0.4.0 too.

**What to do.** As 0819 does for the guide: name the release each thing first comes in, or say it is in a copy built
from `main` and in no release yet, and extend 0819's test, which fails when the version in `Cargo.toml` moves past a
release the text calls the newest, to this page.

**Done, 22 December 2026.** The AgentVet page's "Trying it" now says plainly that the page describes `av` as built
from `main`, and lists what came in after `av` 0.4.0, the newest release, which does not have it; and each "since
<date>" on the page names its release, as 0819 does for the guide. The test 0819 added is shared
(`crates/sv-cli/tests/releases/mod.rs`) and holds this page too: `crates/sv-cli/tests/agentvet_page_releases.rs` fails
when the version in `Cargo.toml` moves past 0.4.0 until the page says which release has them. The list was taken by
setting the page's published words at `v0.4.0` beside today's, and each feature's commits beside the tag.
