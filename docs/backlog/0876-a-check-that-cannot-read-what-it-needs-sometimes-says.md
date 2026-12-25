# A check that cannot read what it needs sometimes says nothing

**Status:** claimed by cloud session funny-thompson, 2026-12-25

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 11). The owner's word
was to fix what the review found in its order; this one is filed, not built, because only the clearest case was fixed
(backlog 0914); the rest wants a sweep that reads each one.

**What happens.** Where a check reads a file with `.ok()?` and the read fails, the check ends with no finding and no
line saying it was not assessed. The email sign-in check did this for a manifest under its older name until backlog
0868. Something not assessed must never look like a pass.

**What to do.** Go through each `.ok()?` and `unwrap_or_default()` on a read in `crates/sv-check/src/`, and for each
decide: a file that may rightly be absent stays quiet, and one that is there and cannot be read adds a not-assessed
line with why.
