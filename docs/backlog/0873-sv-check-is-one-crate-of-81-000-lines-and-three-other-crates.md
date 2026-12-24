# sv-check is one crate of 81,000 lines, and three other crates compile all of it for a few helpers

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 8). The owner's word
was to fix what the review found in its order; this one is filed, not built, because splitting a crate moves hundreds
of files and wants a quiet day with no other pull request open.

**What happens.** `sv-run`, `av-record`, and `cv-cli` depend on `sv-check` for the seal, the secret rules, and a few
evidence types, and so compile its fifteen language grammars. A change to one check rebuilds everything, and the build
folder is several gigabytes larger than it needs to be.

**What to do.** Three crates: the evidence types and the seal (small, no grammars), the checks over files, and the
checks over a running app. `av-record` and `cv-cli` then depend on the first alone.
