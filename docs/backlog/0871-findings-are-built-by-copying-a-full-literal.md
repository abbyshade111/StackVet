# Findings are built by copying a full literal

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 4). The owner's word
was to fix what the review found in its order; this one is filed, not built, because it touches most files of the
check engine and wants a pull request of its own.

**What happens.** There are 59 full `Finding { … }` literals, six private `fn finding` helpers, and 414 places that
push a pair of strings onto `not_assessed`. A new field on a finding means editing all of them, and each copy can word
the same thing differently.

**What to do.** `Finding::new(&Rule, Location)` with the rule's own title, severity, and citations, and one
`out.skip(ids, reason, why)` for what was not assessed. Move the call sites a file at a time; the report's JSON must
not change, which the existing snapshot tests hold.
