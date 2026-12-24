# Comments recite the history of a line instead of its reason

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 12). The owner's word
was to fix what the review found in its order; this one is filed, not built, because it is a slow tidy across the
whole tree, best done a file at a time as each is touched.

**What happens.** About 2,400 comment lines cite a backlog item, a decision record, or a date. Many say what the code
used to do and when it changed, which the records and git already hold, and a reader must get past that to find why
the line is as it is.

**What to do.** Keep the reason and one pointer to the record; drop the narrative. No sweep: do it in each file a pull
request already changes.
