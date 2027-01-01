# A requirement's id is written down in four places

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 2). The owner's word
was to fix what the review found in its order; this one is filed, not built, because `tools/coverage.py` is one of the
four and is a code-owned file, which a cloud session does not change by pull request.

**What happens.** Which check speaks to which requirement is in Rust constants, in comma-joined strings, in tables
kept by hand in `tools/coverage.py` (about 2,000 lines), and in `data/prompts.json`. Adding one running-app check
touches about ten files, and the four can disagree without anything failing.

**What to do.** Declare each check once, in Rust, with the requirements it cites and at what strength. Have `sv` print
that list as JSON and `tools/coverage.py` read it, so the generated documents come from the one place. Needs a session
on the owner's Mac, or the owner, for the code-owned script.

**A smaller step taken first, 25 December 2026.** A new check written in Rust is now cited in
`tools/coverage_new_checks.json`, which `tools/coverage.py` adds to its tables and which only adds (ADR-051, Later,
25 December 2026). That lets a cloud session land a new check; it does not do what this item asks, and is one more
place an id is written down until this item is built.

**One more use for it, 31 December 2026.** `sv export --weaknesses` (ADR-193) says how much of the OWASP Top 10 and the CWE Top 25 `sv` looks for, and can count only the rules kept as data. A list that names each Rust check's CWE
numbers beside its requirements would let it count them all.
