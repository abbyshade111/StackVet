# The permission mode a session ran in is not recorded

**Status:** claimed by the cloud session of the 23 December review (claude/funny-thompson-4fr82v), 24 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 4). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it adds a field to the
hook's record and needs a decision record.

**What happens.** The hook is handed the mode (ask every time, accept edits, skip all asking). A report that says "no
asking on record" cannot say whether that was because nothing needed asking or because asking was off.

**What to do.** Record the mode with each session and say it in the report beside the askings. Small.
